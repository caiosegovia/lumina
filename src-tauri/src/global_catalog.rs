//! Global source catalog and approved archive pipeline, isolated from legacy
//! libraries. Review, physical copying and cloud protection are distinct.
use crate::{process::CancellationToken, storage, volume};
use chrono::Utc;
use fs2::FileExt;
use rusqlite::{params, Connection, OpenFlags, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File, OpenOptions as FileOptions},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex, MutexGuard,
    },
    time::Duration,
};
use uuid::Uuid;

const VERSION: u32 = 1;
const SCHEMA_VERSION: u32 = 16;
const PAGE_SIZE: i64 = 50;
type Result<T> = std::result::Result<T, String>;
type ActiveWork = Option<(String, CancellationToken)>;
pub(crate) mod archive;
pub(crate) mod backup_service;
pub(crate) mod burst_evidence;
pub(crate) mod catalog_backup;
mod catalog_remote;
pub(crate) mod catalog_restore;
pub(crate) mod cleanup;
pub(crate) mod curation_queue;
pub(crate) mod drive_auth;
pub(crate) mod drive_recovery;
pub(crate) mod drive_setup;
pub(crate) mod drive_transfer;
pub(crate) mod geography;
pub(crate) mod groups;
pub(crate) mod integrity;
pub(crate) mod library_view;
mod media_access;
pub(crate) mod metadata_edits;
pub(crate) mod metadata_merge;
pub(crate) mod notices;
pub(crate) mod photo_evidence;
pub(crate) mod recovery_adoption;
pub(crate) mod retirements;
pub(crate) mod review;
pub(crate) mod source_discovery;
mod takeout;
pub(crate) mod version_organization;
pub(crate) mod version_proposals;
pub(crate) mod video_evidence;
pub(crate) mod work_settings;
pub use media_access::PreparedPreview;

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Config {
    version: u32,
    id: String,
    database: String,
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub id: String,
    pub path: String,
    pub sources: i64,
    pub contents: i64,
    pub occurrences: i64,
    pub duplicate_groups: i64,
    pub additional_copies: i64,
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Source {
    pub id: String,
    pub name: String,
    pub path: String,
    pub run: Option<Run>,
    pub area: String,
    pub takeout: Option<takeout::Summary>,
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Run {
    pub id: String,
    pub source_id: String,
    pub state: String,
    pub processed: i64,
    pub bytes: i64,
    pub excluded: i64,
    pub errors: i64,
    pub pending: i64,
    pub started_at: String,
    pub finished_at: Option<String>,
    pub last_error: Option<String>,
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Content {
    pub id: i64,
    pub sha256: String,
    pub bytes: i64,
    pub filename: String,
    pub copies: i64,
    pub family: Option<String>,
    pub media_state: Option<String>,
    pub preview_state: Option<String>,
    pub decision: String,
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Occurrence {
    pub id: i64,
    pub source_name: String,
    pub path: String,
    pub state: String,
    pub last_seen_at: String,
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Page<T> {
    pub items: Vec<T>,
    pub next: Option<i64>,
}

pub struct Workspace {
    root: PathBuf,
    initialized: AtomicBool,
    restore_on_start: bool,
    // An OS lock is retained for the application's lifetime, including reads.
    owner: Mutex<Option<File>>,
    active: Mutex<ActiveWork>,
    stopping: AtomicBool,
    media_gate: Mutex<()>,
    preview_gate: Mutex<()>,
    backup_gate: Mutex<()>,
    readers: Mutex<std::collections::VecDeque<(String, media_access::Reader)>>,
    drive_auth: Mutex<drive_auth::Runtime>,
    drive_token_gate: Mutex<()>,
}

impl Workspace {
    pub fn new(profile: &Path) -> Self {
        let root = profile.join("Lumina/global-catalog");
        let restore_on_start = root.join("pending-restore.json").exists();
        Self {
            root,
            initialized: AtomicBool::new(false),
            restore_on_start,
            owner: Mutex::new(None),
            active: Mutex::new(None),
            stopping: AtomicBool::new(false),
            media_gate: Mutex::new(()),
            preview_gate: Mutex::new(()),
            backup_gate: Mutex::new(()),
            readers: Mutex::new(std::collections::VecDeque::new()),
            drive_auth: Mutex::new(drive_auth::Runtime::default()),
            drive_token_gate: Mutex::new(()),
        }
    }

    fn work_slot(&self) -> Result<MutexGuard<'_, ActiveWork>> {
        let active = self.active.lock().map_err(err)?;
        if self.stopping.load(Ordering::Acquire) {
            return Err(
                "O Lumina está encerrando. Aguarde sair antes de iniciar outra tarefa.".into(),
            );
        }
        if self.root.join("pending-restore.json").exists() {
            return Err("Há uma restauração aprovada. Saia e reabra o Lumina para aplicá-la antes de iniciar outra tarefa.".into());
        }
        Ok(active)
    }
    pub fn has_work(&self) -> bool {
        self.active.try_lock().map(|a| a.is_some()).unwrap_or(true)
    }
    pub fn has_pending_login(&self) -> bool {
        self.drive_auth
            .try_lock()
            .map(|a| a.attempt.is_some())
            .unwrap_or(true)
    }
    pub fn request_stop(&self) {
        self.stopping.store(true, Ordering::Release);
        if let Ok(active) = self.active.lock() {
            if let Some((_, token)) = active.as_ref() {
                token.cancel();
            }
        }
        if let Ok(auth) = self.drive_auth.lock() {
            if let Some(attempt) = auth.attempt.as_ref() {
                attempt.cancel.cancel();
            }
        }
    }

    fn database(&self) -> PathBuf {
        let name = fs::read(self.root.join("catalog.json"))
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Config>(&bytes).ok())
            .map(|c| c.database)
            .filter(|s| catalog_restore::valid_database(s))
            .unwrap_or_else(|| "catalog.sqlite".into());
        self.root.join(name)
    }

    pub fn is_configured(&self) -> bool {
        self.root.join("catalog.json").exists()
            || self.database().exists()
            || self.root.join("pending-restore.json").exists()
    }

    fn acquire(&self, owner: &mut Option<File>) -> Result<()> {
        if owner.is_none() {
            fs::create_dir_all(&self.root).map_err(err)?;
            let file = FileOptions::new()
                .read(true)
                .write(true)
                .create(true)
                .truncate(false)
                .open(self.root.join("catalog.lock"))
                .map_err(err)?;
            FileExt::try_lock_exclusive(&file).map_err(|_| {
                "O catálogo global está aberto em outra instância do Lumina.".to_owned()
            })?;
            *owner = Some(file);
        }
        Ok(())
    }

    fn connect(&self) -> Result<Connection> {
        let conn = Connection::open_with_flags(self.database(), OpenFlags::SQLITE_OPEN_READ_WRITE)
            .map_err(err)?;
        conn.busy_timeout(Duration::from_secs(5)).map_err(err)?;
        conn.execute_batch("PRAGMA foreign_keys=ON;").map_err(err)?;
        Ok(conn)
    }

    fn open(&self) -> Result<Connection> {
        let mut owner = self.owner.lock().map_err(err)?;
        let first = !self.initialized.load(Ordering::Acquire);
        self.acquire(&mut owner)?;
        if first && self.restore_on_start {
            catalog_restore::apply_pending(self)?;
        }
        let config: Config =
            serde_json::from_slice(&fs::read(self.root.join("catalog.json")).map_err(err)?)
                .map_err(err)?;
        if config.version != VERSION || !catalog_restore::valid_database(&config.database) {
            return Err("Versão de configuração do catálogo não suportada.".into());
        }
        let mut conn = self.connect()?;
        let version: u32 = conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .map_err(err)?;
        let id: String = conn
            .query_row("SELECT id FROM catalog_identity", [], |r| r.get(0))
            .map_err(err)?;
        if !(1..=SCHEMA_VERSION).contains(&version) || id != config.id {
            return Err(
                "A identidade ou versão do catálogo não corresponde à configuração.".into(),
            );
        }
        Self::migrate_connection(&mut conn, version)?;
        if first {
            if let Ok(settings) = work_settings::load(self) {
                crate::resource::set_profile(&settings.resource_profile);
            }
            conn.execute_batch("BEGIN IMMEDIATE;
              UPDATE inventory_runs SET state='interrupted',last_error='O aplicativo encerrou durante a análise. Retome para conferir a fonte.' WHERE state='running';
              UPDATE inventory_tasks SET state='pending' WHERE state='processing';
              UPDATE archive_plans SET state='interrupted',last_error='O aplicativo encerrou durante a tarefa. Retome para conferir os arquivos.' WHERE state IN('building','running');
              UPDATE archive_plan_items SET state='pending' WHERE state='copying';
              UPDATE drive_runs SET state='interrupted',last_error='O aplicativo encerrou durante a tarefa. Retome para consultar a posição no Drive.' WHERE state IN('building','running');
              UPDATE recovery_runs SET state='interrupted',last_error='A recuperação foi interrompida. Retome para conferir os arquivos já recebidos.' WHERE state IN('building','running');
              UPDATE cleanup_runs SET state='interrupted',last_error='A conferência foi interrompida. Retome para conferir novamente a fonte e as cópias.' WHERE state='running';
              UPDATE discovery_runs SET state='interrupted' WHERE state='running';
              UPDATE adoption_runs SET state='interrupted' WHERE state='running';
              UPDATE integrity_runs SET state='interrupted' WHERE state='running';
              UPDATE video_jobs SET state='interrupted' WHERE state='running';
              UPDATE catalog_backup_runs SET state='interrupted' WHERE state='running';
              COMMIT;")
                .map_err(err)?;
        }
        self.initialized.store(true, Ordering::Release);
        Ok(conn)
    }

    pub(super) fn migrate_connection(conn: &mut Connection, version: u32) -> Result<()> {
        if version < SCHEMA_VERSION {
            let tx = conn.transaction().map_err(err)?;
            if version == 1 {
                tx.execute_batch(MEDIA_SCHEMA).map_err(err)?;
            }
            if version < 3 {
                tx.execute_batch(review::SCHEMA).map_err(err)?;
            }
            if version < 4 {
                tx.execute_batch(groups::SCHEMA).map_err(err)?;
            }
            if version < 5 {
                tx.execute_batch(archive::SCHEMA).map_err(err)?;
            }
            if version < 6 {
                tx.execute_batch(library_view::SCHEMA).map_err(err)?;
                library_view::migrate(&tx)?;
                if version < 4 {
                    groups::migrate(&tx)?;
                }
            }
            if version < 7 {
                tx.execute_batch(drive_transfer::SCHEMA).map_err(err)?;
            }
            if version < 8 {
                tx.execute_batch(drive_recovery::SCHEMA).map_err(err)?;
            }
            if version < 9 {
                tx.execute_batch(cleanup::SCHEMA).map_err(err)?;
            }
            if version < 10 {
                tx.execute_batch(source_discovery::SCHEMA).map_err(err)?;
                tx.execute_batch(takeout::SCHEMA).map_err(err)?;
            }
            if version < 11 {
                tx.execute_batch(metadata_edits::SCHEMA).map_err(err)?;
            }
            if version < 12 {
                tx.execute_batch(recovery_adoption::SCHEMA).map_err(err)?;
            }
            if version < 13 {
                tx.execute_batch(integrity::SCHEMA).map_err(err)?;
                tx.execute_batch(notices::SCHEMA).map_err(err)?;
            }
            if version < 14 {
                tx.execute_batch(retirements::SCHEMA).map_err(err)?;
                tx.execute_batch(photo_evidence::SCHEMA).map_err(err)?;
            }
            if version < 15 {
                tx.execute_batch(video_evidence::SCHEMA).map_err(err)?;
                tx.execute_batch(backup_service::SCHEMA).map_err(err)?;
            }
            if version < 16 {
                tx.execute_batch(version_organization::SCHEMA)
                    .map_err(err)?;
                tx.execute_batch(burst_evidence::SCHEMA).map_err(err)?;
            }
            if version < 13 {
                notices::collect(&tx, true)?;
            }
            tx.pragma_update(None, "user_version", SCHEMA_VERSION)
                .map_err(err)?;
            tx.commit().map_err(err)?;
        }
        Ok(())
    }

    pub fn create(&self) -> Result<Status> {
        let mut owner = self.owner.lock().map_err(err)?;
        self.acquire(&mut owner)?;
        if self.root.join("catalog.json").exists() || self.database().exists() {
            return Err(
                "Já existe um catálogo neste perfil. Nenhum arquivo foi substituído.".into(),
            );
        }
        // Reserve an entirely new file; do not accidentally initialize an old DB.
        FileOptions::new()
            .write(true)
            .create_new(true)
            .open(self.database())
            .map_err(err)?;
        let mut conn = self.connect()?;
        conn.execute_batch("PRAGMA journal_mode=WAL;")
            .map_err(err)?;
        let tx = conn.transaction().map_err(err)?;
        tx.execute_batch(SCHEMA).map_err(err)?;
        tx.execute_batch(MEDIA_SCHEMA).map_err(err)?;
        tx.execute_batch(review::SCHEMA).map_err(err)?;
        tx.execute_batch(groups::SCHEMA).map_err(err)?;
        tx.execute_batch(archive::SCHEMA).map_err(err)?;
        tx.execute_batch(library_view::SCHEMA).map_err(err)?;
        tx.execute_batch(drive_transfer::SCHEMA).map_err(err)?;
        tx.execute_batch(drive_recovery::SCHEMA).map_err(err)?;
        tx.execute_batch(cleanup::SCHEMA).map_err(err)?;
        tx.execute_batch(source_discovery::SCHEMA).map_err(err)?;
        tx.execute_batch(takeout::SCHEMA).map_err(err)?;
        tx.execute_batch(metadata_edits::SCHEMA).map_err(err)?;
        tx.execute_batch(recovery_adoption::SCHEMA).map_err(err)?;
        tx.execute_batch(integrity::SCHEMA).map_err(err)?;
        tx.execute_batch(notices::SCHEMA).map_err(err)?;
        tx.execute_batch(retirements::SCHEMA).map_err(err)?;
        tx.execute_batch(photo_evidence::SCHEMA).map_err(err)?;
        tx.execute_batch(video_evidence::SCHEMA).map_err(err)?;
        tx.execute_batch(backup_service::SCHEMA).map_err(err)?;
        tx.execute_batch(version_organization::SCHEMA)
            .map_err(err)?;
        tx.execute_batch(burst_evidence::SCHEMA).map_err(err)?;
        let id = Uuid::new_v4().to_string();
        tx.execute("INSERT INTO catalog_identity(id)VALUES(?1)", [&id])
            .map_err(err)?;
        tx.pragma_update(None, "user_version", SCHEMA_VERSION)
            .map_err(err)?;
        tx.commit().map_err(err)?;
        let config = Config {
            version: VERSION,
            id,
            database: "catalog.sqlite".into(),
        };
        storage::atomic_write(
            &self.root.join("catalog.json"),
            &serde_json::to_vec_pretty(&config).map_err(err)?,
        )?;
        drop(owner);
        if let Ok(settings) = work_settings::load(self) {
            crate::resource::set_profile(&settings.resource_profile);
        }
        self.status()?
            .ok_or_else(|| "Catálogo não encontrado após criação.".into())
    }

    pub fn status(&self) -> Result<Option<Status>> {
        if self.restore_on_start
            && self.root.join("pending-restore.json").exists()
            && !self.initialized.load(Ordering::Acquire)
        {
            self.open()?;
        }
        if !self.root.join("catalog.json").exists() {
            if self.database().exists() {
                return Err("Existe um banco sem configuração. Preserve os arquivos para recuperação; o Lumina não irá substituí-los.".into());
            }
            return Ok(None);
        }
        let conn = self.open()?;
        let id = conn
            .query_row("SELECT id FROM catalog_identity", [], |r| r.get(0))
            .map_err(err)?;
        let count = |sql| conn.query_row(sql, [], |r| r.get::<_, i64>(0)).map_err(err);
        Ok(Some(Status {
            id, path: self.database().to_string_lossy().into(),
            sources: count("SELECT COUNT(*) FROM source_roots")?,
            contents: count("SELECT COUNT(*) FROM contents")?,
            occurrences: count("SELECT COUNT(*) FROM source_files WHERE state='observed'")?,
            duplicate_groups: count("SELECT COUNT(*) FROM (SELECT content_id FROM source_files WHERE state='observed' GROUP BY content_id HAVING COUNT(*)>1)")?,
            additional_copies: count("SELECT COALESCE(SUM(n-1),0) FROM (SELECT COUNT(*) n FROM source_files WHERE state='observed' GROUP BY content_id HAVING COUNT(*)>1)")?,
        }))
    }

    pub fn register_source(&self, path: &str, name: &str) -> Result<String> {
        let root = canonical_root(Path::new(path))?;
        let local_root = fs::canonicalize(&self.root).map_err(err)?;
        if root.starts_with(&local_root) || local_root.starts_with(&root) {
            return Err("A fonte precisa ficar fora da pasta do catálogo local e não pode contê-la. Escolha as pastas de mídia.".into());
        }
        let identity = volume::identify(&root)?;
        let relative = volume::relative_path(&root)?;
        let mut conn = self.open()?;
        let tx = conn.transaction().map_err(err)?;
        let archive_overlap = {
            let mut stmt = tx
                .prepare("SELECT relative_path FROM archive_volumes WHERE volume_id=?1")
                .map_err(err)?;
            let paths = stmt
                .query_map([&identity.id], |r| r.get::<_, String>(0))
                .map_err(err)?
                .collect::<std::result::Result<Vec<_>, _>>()
                .map_err(err)?;
            paths
                .iter()
                .any(|path| relative.starts_with(path) || Path::new(path).starts_with(&relative))
        };
        if archive_overlap {
            return Err("A fonte não pode conter o acervo principal nem ficar dentro dele. Escolha as pastas de origem separadamente.".into());
        }
        let existing: Vec<(String, String)> = {
            let mut stmt = tx
                .prepare("SELECT id,relative_path FROM source_roots WHERE volume_id=?1")
                .map_err(err)?;
            let rows = stmt
                .query_map([&identity.id], |r| Ok((r.get(0)?, r.get(1)?)))
                .map_err(err)?;
            rows.collect::<std::result::Result<_, _>>().map_err(err)?
        };
        for (id, known) in existing {
            if relative == Path::new(&known) {
                tx.execute(
                    "UPDATE source_roots SET path=?2 WHERE id=?1",
                    params![id, root.to_string_lossy()],
                )
                .map_err(err)?;
                tx.commit().map_err(err)?;
                return Ok(id);
            }
            if relative.starts_with(&known) || Path::new(&known).starts_with(&relative) {
                return Err("Esta pasta contém ou está dentro de uma fonte já cadastrada. Use a fonte existente para não contar os mesmos locais duas vezes.".into());
            }
        }
        let id = Uuid::new_v4().to_string();
        let name = if name.trim().is_empty() {
            root.file_name()
                .unwrap_or(root.as_os_str())
                .to_string_lossy()
                .into_owned()
        } else {
            name.trim().to_owned()
        };
        tx.execute("INSERT INTO source_roots(id,name,path,volume_id,relative_path,created_at)VALUES(?1,?2,?3,?4,?5,?6)", params![id,name,root.to_string_lossy(),identity.id,relative.to_string_lossy(),now()]).map_err(err)?;
        tx.commit().map_err(err)?;
        Ok(id)
    }

    pub fn sources(&self) -> Result<Vec<Source>> {
        let conn = self.open()?;
        let mut stmt = conn
            .prepare("SELECT id,name,path,area FROM source_roots ORDER BY created_at,id LIMIT 200")
            .map_err(err)?;
        let rows = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                ))
            })
            .map_err(err)?;
        rows.map(|row| {
            let (id, name, path, area) = row.map_err(err)?;
            let run_id: Option<String> = conn
                .query_row(
                    "SELECT id FROM inventory_runs WHERE source_id=?1 ORDER BY rowid DESC LIMIT 1",
                    [&id],
                    |r| r.get(0),
                )
                .optional()
                .map_err(err)?;
            Ok(Source {
                takeout: run_id
                    .as_deref()
                    .map(|run| takeout::summary(&conn, run))
                    .transpose()?
                    .flatten(),
                id,
                name,
                path,
                run: run_id.map(|id| read_run(&conn, &id)).transpose()?,
                area,
            })
        })
        .collect()
    }

    /// Reserve the worker before starting the thread. Only explicit user actions
    /// create/resume runs. A reconnect or status query never schedules inventory.
    pub fn prepare_run(&self, source_id: &str, resume_id: Option<&str>) -> Result<String> {
        let mut active = self.work_slot()?;
        if active.is_some() {
            return Err("Aguarde ou pause a análise em andamento.".into());
        }
        let mut conn = self.open()?;
        let (root, volume_id): (String, String) = conn
            .query_row(
                "SELECT path,volume_id FROM source_roots WHERE id=?1",
                [source_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(err)?;
        let path = canonical_root(Path::new(&root))?;
        if volume::identify(&path)?.id != volume_id {
            return Err("A unidade conectada não corresponde à fonte cadastrada. Nenhuma análise foi iniciada.".into());
        }
        let tx = conn.transaction().map_err(err)?;
        let attempt = Uuid::new_v4().to_string();
        let id = if let Some(id) = resume_id {
            let run = read_run(&tx, id)?;
            if run.source_id != source_id
                || !matches!(run.state.as_str(), "paused" | "interrupted" | "incomplete")
            {
                return Err("Esta análise não pode ser retomada.".into());
            }
            let latest: String = tx
                .query_row(
                    "SELECT id FROM inventory_runs WHERE source_id=?1 ORDER BY rowid DESC LIMIT 1",
                    [source_id],
                    |r| r.get(0),
                )
                .map_err(err)?;
            if latest != id {
                return Err(
                    "Há uma análise mais recente para esta fonte. Atualize a análise.".into(),
                );
            }
            // Re-enumerate and re-hash on resume: the source may have changed
            // while disconnected. Historical observations remain in the DB.
            tx.execute("DELETE FROM inventory_tasks WHERE run_id=?1", [id])
                .map_err(err)?;
            tx.execute("UPDATE inventory_runs SET state='running',attempt_id=?2,processed=0,bytes=0,excluded=0,errors=0,last_error=NULL,finished_at=NULL WHERE id=?1", params![id,attempt]).map_err(err)?;
            id.to_owned()
        } else {
            let id = Uuid::new_v4().to_string();
            tx.execute("INSERT INTO inventory_runs(id,source_id,state,started_at,attempt_id)VALUES(?1,?2,'running',?3,?4)", params![id,source_id,now(),attempt]).map_err(err)?;
            id
        };
        tx.execute("INSERT INTO inventory_tasks(run_id,path,kind,state)VALUES(?1,?2,'directory','pending')", params![id,root]).map_err(err)?;
        tx.commit().map_err(err)?;
        *active = Some((id.clone(), CancellationToken::default()));
        Ok(id)
    }

    pub fn pause(&self, id: &str) -> Result<()> {
        let active = self.active.lock().map_err(err)?;
        match active.as_ref() {
            Some((run, token)) if run == id => {
                token.cancel();
                Ok(())
            }
            _ => Err("Esta tarefa não está em execução.".into()),
        }
    }

    pub fn execute(&self, id: &str) {
        let token = self.active.lock().ok().and_then(|v| {
            v.as_ref()
                .filter(|(run, _)| run == id)
                .map(|(_, t)| t.clone())
        });
        let Some(token) = token else {
            return;
        };
        let result =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.inventory(id, &token)));
        if let Err(error) = result.unwrap_or_else(|_| {
            Err("Falha interna na análise; os resultados já registrados foram preservados.".into())
        }) {
            if let Ok(conn) = self.open() {
                let _ = conn.execute(
                    "UPDATE inventory_runs SET state='interrupted',last_error=?2 WHERE id=?1",
                    params![id, error],
                );
                let _ = conn.execute("UPDATE inventory_tasks SET state='pending' WHERE run_id=?1 AND state='processing'", [id]);
            }
        }
        if let Ok(mut active) = self.active.lock() {
            if active.as_ref().is_some_and(|(run, _)| run == id) {
                *active = None;
            }
        }
    }

    fn inventory(&self, id: &str, token: &CancellationToken) -> Result<()> {
        let mut conn = self.open()?;
        let (source_id, root, expected_volume, attempt): (String,String,String,String) = conn.query_row("SELECT s.id,s.path,s.volume_id,r.attempt_id FROM source_roots s JOIN inventory_runs r ON r.source_id=s.id WHERE r.id=?1", [id], |r| Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?))).map_err(err)?;
        loop {
            let _ = crate::resource::background_checkpoint(token);
            if token.is_cancelled() {
                conn.execute("UPDATE inventory_runs SET state='paused' WHERE id=?1", [id])
                    .map_err(err)?;
                return Ok(());
            }
            // Refuse a replacement device at the same drive letter.
            if volume::identify(Path::new(&root))?.id != expected_volume {
                return Err(
                    "A fonte mudou de unidade. Os resultados anteriores foram preservados.".into(),
                );
            }
            let task: Option<(i64,String,String)> = conn.query_row("SELECT id,path,kind FROM inventory_tasks WHERE run_id=?1 AND state='pending' ORDER BY kind DESC,id LIMIT 1", [id], |r| Ok((r.get(0)?,r.get(1)?,r.get(2)?))).optional().map_err(err)?;
            let Some((task_id, path, kind)) = task else {
                break;
            };
            conn.execute(
                "UPDATE inventory_tasks SET state='processing' WHERE id=?1",
                [task_id],
            )
            .map_err(err)?;
            let result = if kind == "directory" {
                enumerate(&mut conn, id, Path::new(&path), token)
            } else {
                observe(
                    &mut conn,
                    id,
                    &attempt,
                    &source_id,
                    Path::new(&root),
                    Path::new(&path),
                    token,
                )
                .and_then(|content| self.inspect_content(content, token).map(|_| ()))
            };
            if token.is_cancelled() {
                conn.execute(
                    "UPDATE inventory_tasks SET state='pending' WHERE id=?1",
                    [task_id],
                )
                .map_err(err)?;
                continue;
            }
            let mut task_error = None;
            let state = match result {
                Ok(()) => "done",
                Err(error) => {
                    conn.execute(
                        "UPDATE inventory_runs SET errors=errors+1,last_error=?2 WHERE id=?1",
                        params![id, error],
                    )
                    .map_err(err)?;
                    task_error = Some(error);
                    if kind == "file" {
                        conn.execute("UPDATE source_files SET state='unconfirmed' WHERE source_id=?1 AND path=?2", params![source_id,path]).map_err(err)?;
                    }
                    "error"
                }
            };
            conn.execute(
                "UPDATE inventory_tasks SET state=?2,last_error=?3 WHERE id=?1",
                params![task_id, state, task_error],
            )
            .map_err(err)?;
        }
        let tx = conn.transaction().map_err(err)?;
        let run = read_run(&tx, id)?;
        // Only a fully successful traversal may mark unseen locations missing.
        if run.errors == 0 {
            tx.execute("UPDATE source_files SET state='missing' WHERE source_id=?1 AND (last_run_id<>?2 OR last_attempt_id<>?3)", params![source_id,id,attempt]).map_err(err)?;
        }
        tx.execute(
            "UPDATE inventory_runs SET state=?2,finished_at=?3 WHERE id=?1",
            params![
                id,
                if run.errors == 0 {
                    "completed"
                } else {
                    "incomplete"
                },
                now()
            ],
        )
        .map_err(err)?;
        tx.commit().map_err(err)?;
        Ok(())
    }

    pub fn contents(
        &self,
        source: Option<&str>,
        after: i64,
        duplicates_only: bool,
    ) -> Result<Page<Content>> {
        let conn = self.open()?;
        let mut stmt = conn.prepare("SELECT c.id,c.sha256,c.bytes,COALESCE(c.original_name,(SELECT filename FROM source_files WHERE content_id=c.id AND state='observed' ORDER BY id LIMIT 1)),COUNT(*),m.family,m.state,m.preview_state,COALESCE((SELECT value FROM preservation WHERE content_id=c.id),'pending') FROM contents c JOIN source_files f ON f.content_id=c.id AND f.state='observed' LEFT JOIN content_media m ON m.content_id=c.id WHERE c.id>?1 AND (?2 IS NULL OR EXISTS(SELECT 1 FROM source_files sf WHERE sf.content_id=c.id AND sf.source_id=?2 AND sf.state='observed')) GROUP BY c.id HAVING (?3=0 OR COUNT(*)>1) ORDER BY c.id LIMIT ?4").map_err(err)?;
        let mut items = stmt
            .query_map(
                params![after, source, duplicates_only, PAGE_SIZE + 1],
                |r| {
                    Ok(Content {
                        id: r.get(0)?,
                        sha256: r.get(1)?,
                        bytes: r.get(2)?,
                        filename: r.get(3)?,
                        copies: r.get(4)?,
                        family: r.get(5)?,
                        media_state: r.get(6)?,
                        preview_state: r.get(7)?,
                        decision: r.get(8)?,
                    })
                },
            )
            .map_err(err)?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(err)?;
        let next = if items.len() > PAGE_SIZE as usize {
            items.pop();
            items.last().map(|c| c.id)
        } else {
            None
        };
        Ok(Page { items, next })
    }

    pub fn occurrences(&self, content_id: i64, after: i64) -> Result<Page<Occurrence>> {
        let conn = self.open()?;
        let mut stmt = conn.prepare("SELECT f.id,s.name,f.path,f.state,f.last_seen_at FROM source_files f JOIN source_roots s ON s.id=f.source_id WHERE f.content_id=?1 AND f.id>?2 ORDER BY f.id LIMIT ?3").map_err(err)?;
        let mut items = stmt
            .query_map(params![content_id, after, PAGE_SIZE + 1], |r| {
                Ok(Occurrence {
                    id: r.get(0)?,
                    source_name: r.get(1)?,
                    path: r.get(2)?,
                    state: r.get(3)?,
                    last_seen_at: r.get(4)?,
                })
            })
            .map_err(err)?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(err)?;
        let next = if items.len() > PAGE_SIZE as usize {
            items.pop();
            items.last().map(|o| o.id)
        } else {
            None
        };
        Ok(Page { items, next })
    }
}

fn err(error: impl std::fmt::Display) -> String {
    error.to_string()
}
fn now() -> String {
    Utc::now().to_rfc3339()
}

fn canonical_root(path: &Path) -> Result<PathBuf> {
    let root =
        fs::canonicalize(path).map_err(|e| format!("Não foi possível acessar a fonte: {e}"))?;
    if !root.is_dir() {
        return Err("Escolha uma pasta como fonte.".into());
    }
    // Reject links/junctions in the selected path as well as during traversal.
    for component in path.ancestors() {
        if component.as_os_str().is_empty() {
            continue;
        }
        let meta = fs::symlink_metadata(component).map_err(err)?;
        if is_link(&meta) {
            return Err("Selecione a pasta original; links e junções não são analisados.".into());
        }
    }
    Ok(root)
}

fn is_link(meta: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        meta.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    {
        meta.file_type().is_symlink()
    }
}

fn read_run(conn: &Connection, id: &str) -> Result<Run> {
    conn.query_row("SELECT id,source_id,state,processed,bytes,excluded,errors,(SELECT COUNT(*) FROM inventory_tasks WHERE run_id=r.id AND state IN('pending','processing')),started_at,finished_at,last_error FROM inventory_runs r WHERE id=?1", [id], |r| Ok(Run {id:r.get(0)?,source_id:r.get(1)?,state:r.get(2)?,processed:r.get(3)?,bytes:r.get(4)?,excluded:r.get(5)?,errors:r.get(6)?,pending:r.get(7)?,started_at:r.get(8)?,finished_at:r.get(9)?,last_error:r.get(10)?})).map_err(err)
}

fn enumerate(
    conn: &mut Connection,
    run: &str,
    path: &Path,
    token: &CancellationToken,
) -> Result<()> {
    if is_link(&fs::symlink_metadata(path).map_err(err)?) {
        return Err("Link/junção não percorrido; cobertura incompleta.".into());
    }
    // At most one entry is held in memory; the durable queue holds the tree.
    let mut tx = conn.transaction().map_err(err)?;
    let mut batch = 0;
    for entry in fs::read_dir(path).map_err(err)? {
        if token.is_cancelled() {
            return Ok(());
        }
        let entry = entry.map_err(err)?;
        let meta = fs::symlink_metadata(entry.path()).map_err(err)?;
        if is_link(&meta) {
            return Err(format!(
                "Link/junção não percorrido: {}. Cobertura incompleta.",
                entry.path().display()
            ));
        }
        let extension = entry
            .path()
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let kind = if meta.is_dir() {
            "directory"
        } else if meta.is_file() && crate::pipeline::MEDIA.contains(&extension.as_str()) {
            "file"
        } else {
            "excluded"
        };
        if kind == "excluded" && extension == "json" {
            takeout::index(&tx, run, &entry.path())?;
        }
        let inserted = tx
            .execute(
                "INSERT OR IGNORE INTO inventory_tasks(run_id,path,kind,state)VALUES(?1,?2,?3,?4)",
                params![
                    run,
                    entry.path().to_string_lossy(),
                    kind,
                    if kind == "excluded" {
                        "done"
                    } else {
                        "pending"
                    }
                ],
            )
            .map_err(err)?;
        if kind == "excluded" && inserted > 0 {
            tx.execute(
                "UPDATE inventory_runs SET excluded=excluded+1 WHERE id=?1",
                [run],
            )
            .map_err(err)?;
        }
        batch += 1;
        if batch == 64 {
            tx.commit().map_err(err)?;
            tx = conn.transaction().map_err(err)?;
            batch = 0;
        }
    }
    tx.commit().map_err(err)?;
    Ok(())
}

fn observe(
    conn: &mut Connection,
    run: &str,
    attempt: &str,
    source: &str,
    root: &Path,
    path: &Path,
    token: &CancellationToken,
) -> Result<i64> {
    if canonical_root(path.parent().ok_or("Arquivo sem pasta")?)?
        .strip_prefix(root)
        .is_err()
    {
        return Err("O arquivo deixou o escopo autorizado.".into());
    }
    let before = fs::symlink_metadata(path).map_err(err)?;
    if is_link(&before) || !before.is_file() {
        return Err("O caminho mudou ou é um link; conteúdo não confirmado.".into());
    }
    let sha = storage::sha256_cancel(path, Some(token))?;
    let after = fs::symlink_metadata(path).map_err(err)?;
    if is_link(&after)
        || before.len() != after.len()
        || before.modified().map_err(err)? != after.modified().map_err(err)?
    {
        return Err("O arquivo mudou durante a leitura. Atualize a análise.".into());
    }
    let bytes = i64::try_from(after.len()).map_err(err)?;
    let modified = chrono::DateTime::<Utc>::from(after.modified().map_err(err)?).to_rfc3339();
    let tx = conn.transaction().map_err(err)?;
    tx.execute(
        "INSERT OR IGNORE INTO contents(sha256,bytes,first_seen_at)VALUES(?1,?2,?3)",
        params![sha, bytes, now()],
    )
    .map_err(err)?;
    let (content, known_bytes): (i64, i64) = tx
        .query_row(
            "SELECT id,bytes FROM contents WHERE sha256=?1",
            [&sha],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map_err(err)?;
    if bytes != known_bytes {
        return Err("Conflito de tamanho para o mesmo hash; análise interrompida.".into());
    }
    let path_text = path.to_string_lossy();
    tx.execute("INSERT INTO file_observations(run_id,source_id,path,content_id,bytes,modified_at,observed_at)VALUES(?1,?2,?3,?4,?5,?6,?7)", params![run,source,path_text,content,bytes,modified,now()]).map_err(err)?;
    let relative = path.strip_prefix(root).map_err(err)?.to_string_lossy();
    tx.execute("INSERT INTO source_files(source_id,path,filename,content_id,state,last_run_id,last_seen_at,relative_path,last_attempt_id)VALUES(?1,?2,?3,?4,'observed',?5,?6,?7,?8)ON CONFLICT(source_id,relative_path)DO UPDATE SET path=excluded.path,content_id=excluded.content_id,state='observed',last_run_id=excluded.last_run_id,last_seen_at=excluded.last_seen_at,last_attempt_id=excluded.last_attempt_id", params![source,path_text,path.file_name().unwrap_or_default().to_string_lossy(),content,run,now(),relative,attempt]).map_err(err)?;
    tx.execute(
        "UPDATE inventory_runs SET processed=processed+1,bytes=bytes+?2 WHERE id=?1",
        params![run, bytes],
    )
    .map_err(err)?;
    tx.commit().map_err(err)?;
    Ok(content)
}

const MEDIA_SCHEMA: &str = "CREATE TABLE content_media(content_id INTEGER PRIMARY KEY REFERENCES contents(id),version INTEGER NOT NULL,family TEXT NOT NULL,state TEXT NOT NULL,preview_state TEXT NOT NULL,report_json TEXT NOT NULL,inspected_at TEXT NOT NULL);CREATE INDEX idx_content_media_state ON content_media(state,content_id);";

const SCHEMA: &str = "
CREATE TABLE catalog_identity(id TEXT PRIMARY KEY);
CREATE TABLE source_roots(id TEXT PRIMARY KEY,name TEXT NOT NULL,path TEXT NOT NULL,volume_id TEXT NOT NULL,relative_path TEXT NOT NULL,created_at TEXT NOT NULL,UNIQUE(volume_id,relative_path));
CREATE TABLE contents(id INTEGER PRIMARY KEY,sha256 TEXT NOT NULL UNIQUE,bytes INTEGER NOT NULL CHECK(bytes>=0),first_seen_at TEXT NOT NULL);
CREATE TABLE inventory_runs(id TEXT PRIMARY KEY,source_id TEXT NOT NULL REFERENCES source_roots(id),attempt_id TEXT NOT NULL,state TEXT NOT NULL CHECK(state IN('running','paused','interrupted','completed','incomplete')),started_at TEXT NOT NULL,finished_at TEXT,processed INTEGER NOT NULL DEFAULT 0,bytes INTEGER NOT NULL DEFAULT 0,excluded INTEGER NOT NULL DEFAULT 0,errors INTEGER NOT NULL DEFAULT 0,last_error TEXT);
CREATE INDEX idx_inventory_source ON inventory_runs(source_id);
CREATE TABLE inventory_tasks(id INTEGER PRIMARY KEY,run_id TEXT NOT NULL REFERENCES inventory_runs(id),path TEXT NOT NULL,kind TEXT NOT NULL,state TEXT NOT NULL,last_error TEXT,UNIQUE(run_id,path));
CREATE INDEX idx_inventory_work ON inventory_tasks(run_id,state,kind DESC,id);
CREATE TABLE source_files(id INTEGER PRIMARY KEY,source_id TEXT NOT NULL REFERENCES source_roots(id),path TEXT NOT NULL,relative_path TEXT NOT NULL,filename TEXT NOT NULL,content_id INTEGER NOT NULL REFERENCES contents(id),state TEXT NOT NULL CHECK(state IN('observed','missing','unconfirmed')),last_run_id TEXT NOT NULL REFERENCES inventory_runs(id),last_attempt_id TEXT NOT NULL,last_seen_at TEXT NOT NULL,UNIQUE(source_id,relative_path));
CREATE INDEX idx_files_content ON source_files(content_id,state,id);
CREATE INDEX idx_files_source_content ON source_files(source_id,state,content_id);
CREATE TABLE file_observations(id INTEGER PRIMARY KEY,run_id TEXT NOT NULL REFERENCES inventory_runs(id),source_id TEXT NOT NULL REFERENCES source_roots(id),path TEXT NOT NULL,content_id INTEGER NOT NULL REFERENCES contents(id),bytes INTEGER NOT NULL,modified_at TEXT NOT NULL,observed_at TEXT NOT NULL);
CREATE INDEX idx_observations_path ON file_observations(source_id,path,id);
";

#[cfg(test)]
mod tests;

// All catalog access (including reads) stays off the WebView thread.
type Shared = std::sync::Arc<Workspace>;
async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T> + Send + 'static,
) -> Result<T> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(err)?
}

#[tauri::command]
pub async fn global_catalog_status(state: tauri::State<'_, Shared>) -> Result<Option<Status>> {
    let workspace = state.inner().clone();
    blocking(move || workspace.status()).await
}
#[tauri::command]
pub async fn create_global_catalog(state: tauri::State<'_, Shared>) -> Result<Status> {
    let workspace = state.inner().clone();
    blocking(move || workspace.create()).await
}
#[tauri::command]
pub async fn register_global_source(
    path: String,
    name: String,
    state: tauri::State<'_, Shared>,
) -> Result<String> {
    let workspace = state.inner().clone();
    blocking(move || workspace.register_source(&path, &name)).await
}
#[tauri::command]
pub async fn list_global_sources(state: tauri::State<'_, Shared>) -> Result<Vec<Source>> {
    let workspace = state.inner().clone();
    blocking(move || workspace.sources()).await
}
#[tauri::command]
pub async fn start_global_inventory(
    source_id: String,
    resume_id: Option<String>,
    state: tauri::State<'_, Shared>,
) -> Result<String> {
    let workspace = state.inner().clone();
    blocking(move || {
        let id = workspace.prepare_run(&source_id, resume_id.as_deref())?;
        let worker_id = id.clone();
        tauri::async_runtime::spawn_blocking(move || workspace.execute(&worker_id));
        Ok(id)
    })
    .await
}
#[tauri::command]
pub fn pause_global_inventory(id: String, state: tauri::State<'_, Shared>) -> Result<()> {
    state.pause(&id)
}
#[tauri::command]
pub async fn list_global_contents(
    source_id: Option<String>,
    after: i64,
    duplicates_only: bool,
    state: tauri::State<'_, Shared>,
) -> Result<Page<Content>> {
    let workspace = state.inner().clone();
    blocking(move || workspace.contents(source_id.as_deref(), after, duplicates_only)).await
}
#[tauri::command]
pub async fn global_content_locations(
    content_id: i64,
    after: i64,
    state: tauri::State<'_, Shared>,
) -> Result<Page<Occurrence>> {
    let workspace = state.inner().clone();
    blocking(move || workspace.occurrences(content_id, after)).await
}

#[tauri::command]
pub async fn prepare_global_preview(
    content_id: i64,
    state: tauri::State<'_, Shared>,
) -> Result<PreparedPreview> {
    let workspace = state.inner().clone();
    blocking(move || workspace.prepare_preview(content_id)).await
}
#[tauri::command]
pub fn release_global_preview(ticket: String, state: tauri::State<'_, Shared>) -> Result<()> {
    state.release_preview(&ticket)
}
