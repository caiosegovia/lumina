//! Consistent, versioned SQLite snapshots and streaming readable organization.
//! A catalog snapshot is never evidence that media have a second copy.
use super::*;
use rusqlite::{
    backup::{Backup, StepResult},
    types::ValueRef,
};
use std::io::{BufWriter, Write};

const TABLES: &[&str] = &[
    "catalog_identity",
    "version_tags",
    "version_albums",
    "burst_signals",
    "burst_rejections",
    "video_profiles",
    "video_jobs",
    "video_job_items",
    "catalog_backup_settings",
    "catalog_backup_runs",
    "catalog_backup_files",
    "source_roots",
    "contents",
    "source_files",
    "file_observations",
    "content_media",
    "preservation",
    "version_retirements",
    "review_relations",
    "review_events",
    "review_event_members",
    "review_snapshots",
    "capture_groups",
    "capture_members",
    "burst_groups",
    "burst_members",
    "library_tags",
    "library_capture_tags",
    "library_favorites",
    "library_albums",
    "library_album_captures",
    "device_aliases",
    "archive_volumes",
    "archive_files",
    "drive_folders",
    "drive_files",
    "drive_runs",
    "drive_run_items",
    "recovery_runs",
    "recovery_items",
    "adoption_runs",
    "adoption_items",
    "maintenance_settings",
    "integrity_runs",
    "integrity_items",
    "integrity_receipts",
    "cleanup_runs",
    "cleanup_entries",
    "cleanup_proofs",
    "takeout_sidecars",
    "metadata_bases",
    "metadata_overrides",
    "metadata_history",
    "discovery_runs",
    "discovery_tasks",
];
const FILES: &[&str] = &[
    "catalog.sqlite",
    "catalog.json",
    "organization.ndjson",
    "LEIA-ME.txt",
];

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Manifest {
    format: u32,
    pub(super) id: String,
    pub(super) catalog_id: String,
    pub(super) schema: u32,
    pub(super) created_at: String,
    pub(super) files: Vec<Fingerprint>,
}
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Fingerprint {
    pub(super) name: String,
    pub(super) sha256: String,
    pub(super) bytes: u64,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub id: String,
    pub created_at: String,
    pub bytes: u64,
    pub path: String,
}
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Verification {
    pub catalog_id: String,
    pub contents: i64,
    pub captures: i64,
    pub decisions: i64,
    pub schema: u32,
}

pub(super) fn fingerprint(
    path: &Path,
    name: &str,
    cancel: &CancellationToken,
) -> Result<Fingerprint> {
    let meta = fs::symlink_metadata(path).map_err(err)?;
    if is_link(&meta) || !meta.is_file() {
        return Err("O pacote contém um link ou arquivo inválido.".into());
    }
    let mut file = package_file(path)?;
    Ok(Fingerprint {
        name: name.into(),
        sha256: storage::sha256_handle(&mut file, Some(cancel))?,
        bytes: meta.len(),
    })
}
fn package_file(path: &Path) -> Result<File> {
    let mut options = FileOptions::new();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        options.share_mode(windows_sys::Win32::Storage::FileSystem::FILE_SHARE_READ);
    }
    let file = options.open(path).map_err(err)?;
    let meta = fs::symlink_metadata(path).map_err(err)?;
    if is_link(&meta) || !meta.is_file() {
        return Err("O pacote contém um link ou arquivo inválido.".into());
    }
    Ok(file)
}
pub(super) fn inspect_database(path: &Path, id: &str, schema: u32) -> Result<Verification> {
    let conn = readonly_snapshot(path)?;
    let check: String = conn
        .query_row("PRAGMA quick_check", [], |r| r.get(0))
        .map_err(err)?;
    let version: u32 = conn
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .map_err(err)?;
    let identity: String = conn
        .query_row("SELECT id FROM catalog_identity", [], |r| r.get(0))
        .map_err(err)?;
    if check != "ok"
        || identity != id
        || version != schema
        || !(1..=SCHEMA_VERSION).contains(&version)
    {
        return Err(
            "A integridade, identidade ou versão do backup não corresponde ao manifesto.".into(),
        );
    }
    if conn
        .prepare("PRAGMA foreign_key_check")
        .map_err(err)?
        .exists([])
        .map_err(err)?
    {
        return Err("O backup contém relações de catálogo inconsistentes.".into());
    }
    let count = |table: &str| {
        conn.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))
            .map_err(err)
    };
    Ok(Verification {
        catalog_id: identity,
        contents: count("contents")?,
        captures: if version < 4 {
            0
        } else {
            conn.query_row("SELECT COUNT(*) FROM capture_groups g WHERE EXISTS(SELECT 1 FROM capture_members m WHERE m.capture_id=g.id)", [], |r|r.get(0)).map_err(err)?
        },
        decisions: if version >= 3 {
            count("preservation")?
        } else {
            0
        },
        schema: version,
    })
}
fn export_readable(database: &Path, destination: &Path, cancel: &CancellationToken) -> Result<()> {
    let conn = readonly_snapshot(database)?;
    let file = FileOptions::new()
        .write(true)
        .create_new(true)
        .open(destination)
        .map_err(err)?;
    let mut output = BufWriter::new(file);
    for table in TABLES {
        // Identifiers are a static allowlist, never frontend input. Each record
        // is streamed, so a large source history is not materialized in RAM.
        let mut stmt = conn
            .prepare(&format!("SELECT * FROM {table}"))
            .map_err(err)?;
        let columns = stmt
            .column_names()
            .into_iter()
            .map(str::to_owned)
            .collect::<Vec<_>>();
        let mut rows = stmt.query([]).map_err(err)?;
        while let Some(row) = rows.next().map_err(err)? {
            checkpoint(cancel)?;
            let mut data = serde_json::Map::new();
            for (n, name) in columns.iter().enumerate() {
                let value = match row.get_ref(n).map_err(err)? {
                    ValueRef::Null => serde_json::Value::Null,
                    ValueRef::Integer(v) => v.into(),
                    ValueRef::Real(v) => serde_json::json!(v),
                    ValueRef::Text(v) => {
                        let text = std::str::from_utf8(v).map_err(err)?;
                        if name.ends_with("_json") {
                            serde_json::from_str(text).unwrap_or_else(|_| text.into())
                        } else {
                            text.into()
                        }
                    }
                    ValueRef::Blob(_) => {
                        return Err("Formato binário inesperado na exportação legível.".into())
                    }
                };
                data.insert(name.clone(), value);
            }
            serde_json::to_writer(&mut output, &serde_json::json!({"table":table,"data":data}))
                .map_err(err)?;
            output.write_all(b"\n").map_err(err)?;
        }
    }
    output.flush().map_err(err)?;
    output.get_ref().sync_all().map_err(err)
}
fn readonly_snapshot(path: &Path) -> Result<Connection> {
    let path = fs::canonicalize(path).map_err(err)?;
    #[cfg(windows)]
    let path = {
        let text = path.to_string_lossy();
        PathBuf::from(if let Some(unc) = text.strip_prefix("\\\\?\\UNC\\") {
            format!("\\\\{unc}")
        } else {
            text.strip_prefix("\\\\?\\").unwrap_or(&text).to_owned()
        })
    };
    let mut uri =
        reqwest::Url::from_file_path(path).map_err(|_| "Caminho de snapshot inválido.")?;
    uri.set_query(Some("mode=ro&immutable=1"));
    // Packages are standalone immutable SQLite images, including historical
    // WAL-header images. Never consult or create unmanifested WAL/SHM files.
    Connection::open_with_flags(
        uri.as_str(),
        OpenFlags::SQLITE_OPEN_READ_ONLY
            | OpenFlags::SQLITE_OPEN_NO_MUTEX
            | OpenFlags::SQLITE_OPEN_URI,
    )
    .map_err(err)
}
pub(super) fn verify_package(root: &Path) -> Result<(Manifest, Verification)> {
    verify_package_cancellable(root, &CancellationToken::default())
}
pub(super) fn verify_package_cancellable(
    root: &Path,
    cancel: &CancellationToken,
) -> Result<(Manifest, Verification)> {
    checkpoint(cancel)?;
    let root = canonical_root(root)?;
    let _leases = FILES
        .iter()
        .copied()
        .chain(["manifest.json"])
        .map(|name| package_file(&root.join(name)))
        .collect::<Result<Vec<_>>>()?;
    let manifest_path = root.join("manifest.json");
    let meta = fs::symlink_metadata(&manifest_path).map_err(err)?;
    if is_link(&meta) || !meta.is_file() || meta.len() > 64 * 1024 {
        return Err("Manifesto de backup inválido.".into());
    }
    let manifest: Manifest = serde_json::from_slice(&fs::read(manifest_path).map_err(err)?)
        .map_err(|_| "Manifesto de backup inválido.")?;
    if manifest.format != 1
        || manifest.files.len() != FILES.len()
        || Uuid::parse_str(&manifest.id).is_err()
    {
        return Err("Formato de backup não suportado.".into());
    }
    for name in FILES {
        let matches = manifest
            .files
            .iter()
            .filter(|f| f.name == *name)
            .collect::<Vec<_>>();
        if matches.len() != 1 {
            return Err("O manifesto não descreve todos os arquivos esperados.".into());
        }
        let actual = fingerprint(&root.join(name), name, cancel)?;
        if actual.sha256 != matches[0].sha256 || actual.bytes != matches[0].bytes {
            return Err(format!(
                "O arquivo {name} não corresponde ao hash do backup."
            ));
        }
    }
    let config: Config =
        serde_json::from_slice(&fs::read(root.join("catalog.json")).map_err(err)?).map_err(err)?;
    if config.id != manifest.catalog_id
        || config.version != VERSION
        || config.database != "catalog.sqlite"
    {
        return Err("Configuração incompatível com o backup.".into());
    }
    let verification = inspect_database(
        &root.join("catalog.sqlite"),
        &manifest.catalog_id,
        manifest.schema,
    )?;
    Ok((manifest, verification))
}
fn checkpoint(cancel: &CancellationToken) -> Result<()> {
    if cancel.is_cancelled() {
        return Err("Backup do catálogo pausado.".into());
    }
    Ok(())
}
struct IncompletePackage {
    path: PathBuf,
    committed: bool,
}
impl Drop for IncompletePackage {
    fn drop(&mut self) {
        if self.committed
            || !fs::symlink_metadata(&self.path).is_ok_and(|m| !is_link(&m) && m.is_dir())
        {
            return;
        }
        for name in FILES.iter().copied().chain([
            "manifest.json",
            "catalog.sqlite-wal",
            "catalog.sqlite-shm",
            "catalog.sqlite-journal",
        ]) {
            let file = self.path.join(name);
            let temporary = file.with_extension(format!(
                "{}.lumina-replacement",
                file.extension().and_then(|s| s.to_str()).unwrap_or("tmp")
            ));
            for path in [file, temporary] {
                if fs::symlink_metadata(&path).is_ok_and(|m| m.is_file() && !is_link(&m)) {
                    let _ = fs::remove_file(path);
                }
            }
        }
        let _ = fs::remove_dir(&self.path);
    }
}
impl Workspace {
    pub fn create_catalog_backup(&self, destination: Option<&str>) -> Result<Entry> {
        self.create_catalog_backup_cancellable(destination, &CancellationToken::default())
    }
    pub(super) fn create_catalog_backup_cancellable(
        &self,
        destination: Option<&str>,
        cancel: &CancellationToken,
    ) -> Result<Entry> {
        let _guard = self.backup_gate.lock().map_err(err)?;
        checkpoint(cancel)?;
        let conn = self.open()?;
        let parent = if let Some(path) = destination {
            let root = canonical_root(Path::new(path))?;
            let local = canonical_root(&self.root)?;
            if root.starts_with(&local) || local.starts_with(&root) {
                return Err("Escolha uma pasta externa ao catálogo para exportar.".into());
            }
            let identity = volume::identify(&root)?;
            let relative = volume::relative_path(&root)?;
            let mut stmt = conn
                .prepare("SELECT relative_path FROM source_roots WHERE volume_id=?1")
                .map_err(err)?;
            let known = stmt
                .query_map([identity.id], |r| r.get::<_, String>(0))
                .map_err(err)?
                .collect::<std::result::Result<Vec<_>, _>>()
                .map_err(err)?;
            if known
                .iter()
                .any(|path| relative.starts_with(path) || Path::new(path).starts_with(&relative))
            {
                return Err("A exportação não pode escrever dentro de uma fonte nem em uma pasta que contenha fontes.".into());
            }
            root
        } else {
            let path = self.root.join("catalog-backups");
            if !path.exists() {
                fs::create_dir(&path).map_err(err)?;
            }
            canonical_root(&path)?
        };
        let id = Uuid::new_v4().to_string();
        let path = parent.join(format!("lumina-catalog-{id}"));
        fs::create_dir(&path).map_err(err)?;
        let mut incomplete = IncompletePackage {
            path: path.clone(),
            committed: false,
        };
        // Write the manifest last: interrupted folders are not complete backups.
        let database = path.join("catalog.sqlite");
        let mut target = Connection::open(&database).map_err(err)?;
        {
            let backup = Backup::new(&conn, &mut target).map_err(err)?;
            loop {
                checkpoint(cancel)?;
                match backup.step(128).map_err(err)? {
                    StepResult::Done => break,
                    _ => std::thread::sleep(Duration::from_millis(5)),
                }
            }
        }
        target
            .execute_batch("PRAGMA wal_checkpoint(TRUNCATE);PRAGMA journal_mode=DELETE;")
            .map_err(err)?;
        drop(target);
        let catalog_id: String = conn
            .query_row("SELECT id FROM catalog_identity", [], |r| r.get(0))
            .map_err(err)?;
        inspect_database(&database, &catalog_id, SCHEMA_VERSION)?;
        let config = Config {
            version: VERSION,
            id: catalog_id.clone(),
            database: "catalog.sqlite".into(),
        };
        storage::atomic_write(
            &path.join("catalog.json"),
            &serde_json::to_vec_pretty(&config).map_err(err)?,
        )?;
        export_readable(&database, &path.join("organization.ndjson"), cancel)?;
        storage::atomic_write(&path.join("LEIA-ME.txt"),"Lumina — cópia versionada do catálogo\n\ncatalog.sqlite + catalog.json: catálogo consistente, com organização e decisões.\norganization.ndjson: um registro JSON por linha, com tabela e dados; pode ser lido sem o Lumina.\nmanifest.json: identidade, versão e SHA-256 de cada arquivo.\n\nEste pacote não contém fotos, vídeos, miniaturas nem credenciais Google. Não comprova proteção das mídias nem libera arquivos das fontes para exclusão. Verificações registradas são históricas e precisam ser renovadas após uma recuperação.\nA conferência no aplicativo valida o pacote sem substituir o catálogo em uso. Para restaurar, prepare e aprove este pacote na tela de Proteção. A troca acontece ao reabrir o Lumina, preservando o banco anterior.\n".as_bytes())?;
        let files = FILES
            .iter()
            .map(|name| fingerprint(&path.join(name), name, cancel))
            .collect::<Result<Vec<_>>>()?;
        let manifest = Manifest {
            format: 1,
            id: id.clone(),
            catalog_id,
            schema: SCHEMA_VERSION,
            created_at: Utc::now().to_rfc3339(),
            files,
        };
        storage::atomic_write(
            &path.join("manifest.json"),
            &serde_json::to_vec_pretty(&manifest).map_err(err)?,
        )?;
        let (checked, _) = verify_package_cancellable(&path, cancel)?;
        incomplete.committed = true;
        Ok(Entry {
            id,
            created_at: checked.created_at,
            bytes: checked.files.iter().map(|f| f.bytes).sum(),
            path: path.to_string_lossy().into(),
        })
    }
    pub fn catalog_backups(&self) -> Result<Vec<Entry>> {
        self.open()?;
        let root = self.root.join("catalog-backups");
        if !root.exists() {
            return Ok(Vec::new());
        }
        canonical_root(&root)?;
        let mut entries = Vec::new();
        for entry in fs::read_dir(root).map_err(err)? {
            let entry = entry.map_err(err)?;
            let meta = fs::symlink_metadata(entry.path()).map_err(err)?;
            if is_link(&meta) || !meta.is_dir() {
                continue;
            }
            let path = entry.path().join("manifest.json");
            let Ok(meta) = fs::symlink_metadata(&path) else {
                continue;
            };
            if is_link(&meta) || !meta.is_file() || meta.len() > 64 * 1024 {
                continue;
            }
            let Ok(bytes) = fs::read(path) else { continue };
            let Ok(m) = serde_json::from_slice::<Manifest>(&bytes) else {
                continue;
            };
            if m.format != 1 || m.files.len() != FILES.len() {
                continue;
            }
            entries.push(Entry {
                id: m.id,
                created_at: m.created_at,
                bytes: m
                    .files
                    .iter()
                    .map(|f| f.bytes)
                    .fold(0u64, u64::saturating_add),
                path: entry.path().to_string_lossy().into(),
            });
        }
        entries.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        entries.truncate(50);
        Ok(entries)
    }
    pub fn verify_catalog_backup(&self, path: &str) -> Result<Verification> {
        self.open()?;
        verify_package(Path::new(path)).map(|(_, v)| v)
    }
}
#[tauri::command]
pub async fn create_global_catalog_backup(
    destination: Option<String>,
    state: tauri::State<'_, Shared>,
) -> Result<Entry> {
    let w = state.inner().clone();
    blocking(move || w.create_catalog_backup(destination.as_deref())).await
}
#[tauri::command]
pub async fn list_global_catalog_backups(state: tauri::State<'_, Shared>) -> Result<Vec<Entry>> {
    let w = state.inner().clone();
    blocking(move || w.catalog_backups()).await
}
#[tauri::command]
pub async fn verify_global_catalog_backup(
    path: String,
    state: tauri::State<'_, Shared>,
) -> Result<Verification> {
    let w = state.inner().clone();
    blocking(move || w.verify_catalog_backup(&path)).await
}
