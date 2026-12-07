//! Restore into a new generation; switch the small config on the next startup.
//! The previous database, its WAL and credentials are never replaced or removed.
use super::catalog_backup::{inspect_database, verify_package};
use super::*;
use std::io::{Read, Write};

pub(super) fn valid_database(name: &str) -> bool {
    name == "catalog.sqlite"
        || name
            .strip_prefix("restored-")
            .and_then(|s| s.strip_suffix(".sqlite"))
            .is_some_and(|s| Uuid::parse_str(s).is_ok())
}
#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Plan {
    id: String,
    database: String,
    sha256: String,
    catalog_id: String,
    previous_database: Option<String>,
    previous_id: Option<String>,
    previous_config_hash: Option<String>,
    warning: Option<String>,
    created_at: String,
    backup_date: String,
    contents: i64,
    captures: i64,
    decisions: i64,
    rollback: Option<String>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    pub id: String,
    pub created_at: String,
    pub backup_date: String,
    pub contents: i64,
    pub captures: i64,
    pub decisions: i64,
    pub pending_restart: bool,
    pub rollback: Option<String>,
    pub warning: Option<String>,
}
impl Plan {
    fn preview(&self, pending: bool) -> Preview {
        Preview {
            id: self.id.clone(),
            created_at: self.created_at.clone(),
            backup_date: self.backup_date.clone(),
            contents: self.contents,
            captures: self.captures,
            decisions: self.decisions,
            pending_restart: pending,
            rollback: self.rollback.clone(),
            warning: self.warning.clone(),
        }
    }
}
fn read_plan(path: &Path) -> Result<Plan> {
    let meta = fs::symlink_metadata(path).map_err(err)?;
    if is_link(&meta) || !meta.is_file() || meta.len() > 64 * 1024 {
        return Err("Registro de restauração inválido.".into());
    }
    let plan: Plan = serde_json::from_slice(&fs::read(path).map_err(err)?)
        .map_err(|_| "Registro de restauração inválido.")?;
    if Uuid::parse_str(&plan.id).is_err()
        || plan.database != format!("restored-{}.sqlite", plan.id)
        || !valid_database(&plan.database)
        || plan.sha256.len() != 64
        || !plan.sha256.bytes().all(|c| c.is_ascii_hexdigit())
    {
        return Err("Registro de restauração incompatível.".into());
    }
    Ok(plan)
}
fn current(w: &Workspace) -> Result<Option<Config>> {
    let path = w.root.join("catalog.json");
    if !path.exists() {
        return Ok(None);
    }
    let config: Config = serde_json::from_slice(&fs::read(path).map_err(err)?).map_err(err)?;
    if !valid_database(&config.database) || config.version != VERSION {
        return Err("Configuração do catálogo incompatível.".into());
    }
    Ok(Some(config))
}
fn config_hash(w: &Workspace) -> Result<Option<String>> {
    let path = w.root.join("catalog.json");
    if !path.exists() {
        return Ok(None);
    }
    let meta = fs::symlink_metadata(&path).map_err(err)?;
    if is_link(&meta) || meta.len() > 64 * 1024 {
        return Err("Configuração atual inválida para preservar automaticamente.".into());
    }
    let mut file = File::open(path).map_err(err)?;
    storage::sha256_handle(&mut file, None).map(Some)
}
fn check_copy(w: &Workspace, plan: &Plan) -> Result<()> {
    let path = w.root.join(&plan.database);
    let meta = fs::symlink_metadata(&path).map_err(err)?;
    if is_link(&meta) || !meta.is_file() {
        return Err("A cópia preparada para restauração não está disponível.".into());
    }
    let mut file = File::open(&path).map_err(err)?;
    if storage::sha256_handle(&mut file, None)? != plan.sha256 {
        return Err("A cópia preparada para restauração mudou. Prepare outro pacote.".into());
    }
    inspect_database(&path, &plan.catalog_id, SCHEMA_VERSION)?;
    Ok(())
}
fn persist(path: &Path, plan: &Plan) -> Result<()> {
    storage::atomic_write(path, &serde_json::to_vec_pretty(plan).map_err(err)?)
}
pub(super) fn apply_pending(w: &Workspace) -> Result<()> {
    let pending = w.root.join("pending-restore.json");
    if !pending.exists() {
        return Ok(());
    }
    let plan = read_plan(&pending)?;
    let config = current(w).ok().flatten();
    let already = config
        .as_ref()
        .is_some_and(|c| c.id == plan.catalog_id && c.database == plan.database);
    if !already {
        if config_hash(w)? != plan.previous_config_hash {
            return Err(
                "O catálogo mudou desde a aprovação da restauração. Os bancos foram preservados."
                    .into(),
            );
        }
        check_copy(w, &plan)?;
        let previous = w.root.join(format!("previous-config-{}.json", plan.id));
        if w.root.join("catalog.json").exists() && !previous.exists() {
            let bytes = fs::read(w.root.join("catalog.json")).map_err(err)?;
            let mut file = FileOptions::new()
                .write(true)
                .create_new(true)
                .open(previous)
                .map_err(err)?;
            file.write_all(&bytes).map_err(err)?;
            file.sync_all().map_err(err)?;
        }
        // The only active pointer changes atomically. A crash before this write
        // leaves the previous catalog active; after it, the new generation is active.
        storage::atomic_write(
            &w.root.join("catalog.json"),
            &serde_json::to_vec_pretty(&Config {
                version: VERSION,
                id: plan.catalog_id.clone(),
                database: plan.database.clone(),
            })
            .map_err(err)?,
        )?;
    }
    let applied = w.root.join(format!("applied-restore-{}.json", plan.id));
    fs::rename(pending, applied).map_err(err)?;
    Ok(())
}
impl Workspace {
    pub fn prepare_catalog_restore(&self, path: &str) -> Result<Preview> {
        let mut active = self.work_slot()?;
        if active.is_some() || self.has_pending_login() {
            return Err("Pause as tarefas e conclua a conexão com o Google antes de preparar a restauração.".into());
        }
        if self.root.join("pending-restore.json").exists() {
            return Err("Já existe uma restauração aprovada para a próxima abertura.".into());
        }
        let mut owner = self.owner.lock().map_err(err)?;
        self.acquire(&mut owner)?;
        drop(owner);
        let cancel = CancellationToken::default();
        let task = Uuid::new_v4().to_string();
        *active = Some((task.clone(), cancel.clone()));
        drop(active);
        let result = (|| {
            let root = canonical_root(Path::new(path))?;
            let (manifest, verification) = verify_package(&root)?;
            let previous_config_hash = config_hash(self)?;
            let config = current(self).ok().flatten();
            let warning = if previous_config_hash.is_some() && self.open().is_err() {
                Some("O catálogo atual não pôde ser conferido. Seus arquivos serão preservados, mas não há garantia de que possam ser reabertos.".to_owned())
            } else {
                None
            };
            let id = Uuid::new_v4().to_string();
            let name = format!("restored-{id}.sqlite");
            let database = self.root.join(&name);
            let mut input = File::open(root.join("catalog.sqlite")).map_err(err)?;
            let mut output = FileOptions::new()
                .write(true)
                .create_new(true)
                .open(&database)
                .map_err(err)?;
            let mut buffer = vec![0u8; 1024 * 1024];
            loop {
                if cancel.is_cancelled() {
                    return Err("Preparação da restauração interrompida.".into());
                }
                let n = input.read(&mut buffer).map_err(err)?;
                if n == 0 {
                    break;
                }
                output.write_all(&buffer[..n]).map_err(err)?;
            }
            output.sync_all().map_err(err)?;
            drop(output);
            let mut copy = File::open(&database).map_err(err)?;
            let expected = &manifest
                .files
                .iter()
                .find(|f| f.name == "catalog.sqlite")
                .ok_or("Backup sem banco.")?
                .sha256;
            if storage::sha256_handle(&mut copy, Some(&cancel))? != *expected {
                return Err("O banco mudou durante a preparação da restauração.".into());
            }
            drop(copy);
            let mut conn = Connection::open(&database).map_err(err)?;
            conn.execute_batch("PRAGMA foreign_keys=ON;").map_err(err)?;
            Self::migrate_connection(&mut conn, manifest.schema)?;
            let tx = conn.transaction().map_err(err)?;
            tx.execute_batch("UPDATE review_clock SET revision=revision+1;UPDATE archive_generation SET revision=revision+1;
            UPDATE archive_plans SET state='stale',approved_at=NULL,last_error='Catálogo restaurado. Prepare um novo plano.' WHERE state<>'completed';
            UPDATE drive_runs SET state='stale',approved_at=NULL,last_error='Catálogo restaurado. Prepare uma nova seleção.' WHERE state<>'completed';
            UPDATE recovery_runs SET state='stale',approved_at=NULL,last_error='Catálogo restaurado. Prepare outra recuperação.' WHERE state<>'completed';
            UPDATE cleanup_runs SET state='stale',last_error='Catálogo restaurado. Faça uma nova conferência.';
            UPDATE inventory_runs SET state='interrupted' WHERE state='running';
            UPDATE inventory_tasks SET state='pending' WHERE state='processing';
            UPDATE adoption_runs SET state='stale',approved_at=NULL WHERE state<>'completed';
            UPDATE integrity_runs SET state='stale',last_error='Catálogo restaurado. Prepare outra conferência.' WHERE state<>'completed';
            DELETE FROM integrity_receipts;
            UPDATE video_jobs SET state='interrupted' WHERE state='running';
            UPDATE catalog_backup_runs SET state='stale' WHERE state IN('running','paused','interrupted','incomplete');
            UPDATE catalog_backup_settings SET enabled=0,remote=0,account_id=NULL,next_attempt=NULL;
            UPDATE maintenance_settings SET next_attempt=strftime('%Y-%m-%dT%H:%M:%fZ','now','+1 day');
            UPDATE task_notices SET read_at=COALESCE(read_at,strftime('%Y-%m-%dT%H:%M:%fZ','now')),windows_at=COALESCE(windows_at,strftime('%Y-%m-%dT%H:%M:%fZ','now'));
            ").map_err(err)?;
            super::notices::collect(&tx, true)?;
            tx.commit().map_err(err)?;
            conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);PRAGMA journal_mode=DELETE;")
                .map_err(err)?;
            drop(conn);
            FileOptions::new()
                .write(true)
                .open(&database)
                .map_err(err)?
                .sync_all()
                .map_err(err)?;
            let mut file = File::open(&database).map_err(err)?;
            let plan = Plan {
                id: id.clone(),
                database: name,
                sha256: storage::sha256_handle(&mut file, Some(&cancel))?,
                catalog_id: manifest.catalog_id,
                previous_database: config.as_ref().map(|c| c.database.clone()),
                previous_id: config.map(|c| c.id),
                previous_config_hash,
                warning,
                created_at: now(),
                backup_date: manifest.created_at,
                contents: verification.contents,
                captures: verification.captures,
                decisions: verification.decisions,
                rollback: None,
            };
            check_copy(self, &plan)?;
            persist(&self.root.join(format!("restore-{id}.json")), &plan)?;
            Ok(plan.preview(false))
        })();
        if let Ok(mut slot) = self.active.lock() {
            if slot.as_ref().is_some_and(|(id, _)| id == &task) {
                *slot = None;
            }
        }
        result
    }
    pub fn approve_catalog_restore(&self, id: &str) -> Result<Preview> {
        if Uuid::parse_str(id).is_err() {
            return Err("Restauração desconhecida.".into());
        }
        let active = self.work_slot()?;
        if active.is_some() || self.has_pending_login() {
            return Err("Pause as tarefas antes de aprovar a restauração.".into());
        }
        if self.root.join("pending-restore.json").exists() {
            return Err("Já existe uma restauração aguardando reabertura.".into());
        }
        let mut plan = read_plan(&self.root.join(format!("restore-{id}.json")))?;
        let config = current(self).ok().flatten();
        if config_hash(self)? != plan.previous_config_hash {
            return Err("O catálogo mudou. Prepare novamente a restauração.".into());
        }
        check_copy(self, &plan)?;
        // Keep a complete versioned package as well as the previous generation.
        if config.is_some() && plan.warning.is_none() {
            plan.rollback = Some(self.create_catalog_backup(None)?.path);
        }
        persist(&self.root.join("pending-restore.json"), &plan)?;
        Ok(plan.preview(true))
    }
    pub fn pending_catalog_restore(&self) -> Result<Option<Preview>> {
        let path = self.root.join("pending-restore.json");
        if path.exists() {
            Ok(Some(read_plan(&path)?.preview(true)))
        } else {
            Ok(None)
        }
    }
    pub fn cancel_catalog_restore(&self) -> Result<()> {
        let active = self.active.lock().map_err(err)?;
        if active.is_some() {
            return Err("Pause a tarefa antes de cancelar a restauração.".into());
        }
        let pending = self.root.join("pending-restore.json");
        if !pending.exists() {
            return Ok(());
        }
        if let Ok(plan) = read_plan(&pending) {
            if current(self)
                .ok()
                .flatten()
                .is_some_and(|c| c.database == plan.database && c.id == plan.catalog_id)
            {
                return Err(
                    "A versão já foi ativada. Reabra o Lumina para concluir a restauração.".into(),
                );
            }
        }
        fs::rename(
            pending,
            self.root
                .join(format!("cancelled-restore-{}.json", Uuid::new_v4())),
        )
        .map_err(err)
    }
}
#[tauri::command]
pub async fn prepare_global_catalog_restore(
    path: String,
    state: tauri::State<'_, Shared>,
) -> Result<Preview> {
    let w = state.inner().clone();
    blocking(move || w.prepare_catalog_restore(&path)).await
}
#[tauri::command]
pub async fn approve_global_catalog_restore(
    id: String,
    state: tauri::State<'_, Shared>,
) -> Result<Preview> {
    let w = state.inner().clone();
    blocking(move || w.approve_catalog_restore(&id)).await
}
#[tauri::command]
pub async fn pending_global_catalog_restore(
    state: tauri::State<'_, Shared>,
) -> Result<Option<Preview>> {
    let w = state.inner().clone();
    blocking(move || w.pending_catalog_restore()).await
}
#[tauri::command]
pub async fn cancel_global_catalog_restore(state: tauri::State<'_, Shared>) -> Result<()> {
    let w = state.inner().clone();
    blocking(move || w.cancel_catalog_restore()).await
}
