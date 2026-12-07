//! Scheduling is opt-in and runs only while Lumina is open. Remote identity is
//! bound to the saved account; retention owns only completed automatic packages.
use super::drive_auth::{Http, Session};
use super::*;

pub(super) const SCHEMA: &str = "
CREATE TABLE catalog_backup_settings(id INTEGER PRIMARY KEY CHECK(id=1),enabled INTEGER NOT NULL DEFAULT 0,interval_hours INTEGER NOT NULL DEFAULT 168,retention_count INTEGER NOT NULL DEFAULT 7,remote INTEGER NOT NULL DEFAULT 0,account_id TEXT,next_attempt TEXT,retention_warning TEXT);
INSERT INTO catalog_backup_settings(id) VALUES(1);
CREATE TABLE catalog_backup_runs(id TEXT PRIMARY KEY,state TEXT NOT NULL,automatic INTEGER NOT NULL,account_id TEXT,created_at TEXT NOT NULL,finished_at TEXT,snapshot_id TEXT,path TEXT,last_error TEXT,deleted_at TEXT);
CREATE INDEX idx_catalog_backup_state ON catalog_backup_runs(state,automatic,created_at);
CREATE TABLE catalog_backup_files(run_id TEXT NOT NULL REFERENCES catalog_backup_runs(id),name TEXT NOT NULL,sha256 TEXT NOT NULL,bytes INTEGER NOT NULL,remote_id TEXT,acknowledged INTEGER NOT NULL DEFAULT 0,verified_at TEXT,remote_version TEXT,last_error TEXT,PRIMARY KEY(run_id,name));
";
#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub enabled: bool,
    pub interval_hours: i64,
    pub retention_count: i64,
    pub remote: bool,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Run {
    pub id: String,
    pub state: String,
    pub automatic: bool,
    pub account_id: Option<String>,
    pub created_at: String,
    pub path: Option<String>,
    pub snapshot_id: Option<String>,
    pub last_error: Option<String>,
    pub deleted_at: Option<String>,
    pub files: i64,
    pub verified: i64,
    pub bytes: i64,
    pub acknowledged: i64,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub settings: Settings,
    pub account_id: Option<String>,
    pub next_attempt: Option<String>,
    pub retention_warning: Option<String>,
    pub runs: Vec<Run>,
}
fn settings(conn: &Connection) -> Result<Settings> {
    conn.query_row("SELECT enabled,interval_hours,retention_count,remote FROM catalog_backup_settings WHERE id=1",[],|r|Ok(Settings{enabled:r.get(0)?,interval_hours:r.get(1)?,retention_count:r.get(2)?,remote:r.get(3)?})).map_err(err)
}
impl Workspace {
    pub fn backup_service_status(&self) -> Result<Status> {
        let conn = self.open()?;
        let(account_id,next_attempt,retention_warning)=conn.query_row("SELECT account_id,next_attempt,retention_warning FROM catalog_backup_settings WHERE id=1",[],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).map_err(err)?;
        let mut stmt=conn.prepare("SELECT r.id,r.state,r.automatic,r.account_id,r.created_at,r.path,r.snapshot_id,r.last_error,r.deleted_at,COUNT(f.name),COALESCE(SUM(f.verified_at IS NOT NULL),0),COALESCE(SUM(f.bytes),0),COALESCE(SUM(f.acknowledged),0) FROM (SELECT * FROM catalog_backup_runs ORDER BY CASE WHEN state='running' THEN 0 WHEN state IN('paused','interrupted','incomplete') THEN 1 ELSE 2 END,rowid DESC LIMIT 10) r LEFT JOIN catalog_backup_files f ON f.run_id=r.id GROUP BY r.id ORDER BY CASE WHEN r.state='running' THEN 0 WHEN r.state IN('paused','interrupted','incomplete') THEN 1 ELSE 2 END,r.created_at DESC,r.id").map_err(err)?;
        let runs = stmt
            .query_map([], |r| {
                Ok(Run {
                    id: r.get(0)?,
                    state: r.get(1)?,
                    automatic: r.get(2)?,
                    account_id: r.get(3)?,
                    created_at: r.get(4)?,
                    path: r.get(5)?,
                    snapshot_id: r.get(6)?,
                    last_error: r.get(7)?,
                    deleted_at: r.get(8)?,
                    files: r.get(9)?,
                    verified: r.get(10)?,
                    bytes: r.get(11)?,
                    acknowledged: r.get(12)?,
                })
            })
            .map_err(err)?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(err)?;
        Ok(Status {
            settings: settings(&conn)?,
            account_id,
            next_attempt,
            retention_warning,
            runs,
        })
    }
    pub fn set_backup_settings(&self, s: Settings) -> Result<()> {
        if ![24, 168, 720].contains(&s.interval_hours)
            || ![3, 7, 14, 30].contains(&s.retention_count)
        {
            return Err("Escolha um intervalo e uma retenção disponíveis.".into());
        }
        let account = if s.remote {
            Some(self.read_drive_secret::<Session>("drive-session.dpapi")?.filter(|s|!s.invalidated).ok_or("Conecte uma conta Google antes de habilitar a proteção remota do catálogo.")?.account.id)
        } else {
            None
        };
        // Keep a due date when merely changing retention; an actual schedule
        // change starts a new interval immediately due, without a hidden task.
        self.open()?.execute("UPDATE catalog_backup_settings SET next_attempt=CASE WHEN enabled<>?1 OR interval_hours<>?2 THEN NULL ELSE next_attempt END,enabled=?1,interval_hours=?2,retention_count=?3,remote=?4,account_id=?5 WHERE id=1",params![s.enabled,s.interval_hours,s.retention_count,s.remote,account]).map_err(err)?;
        Ok(())
    }
    pub fn periodic_catalog_backup(&self) -> Result<Option<String>> {
        if !self.initialized.load(Ordering::Acquire) || self.stopping.load(Ordering::Acquire) {
            return Ok(None);
        }
        self.begin_catalog_backup(true)
    }
    pub fn begin_catalog_backup(&self, automatic: bool) -> Result<Option<String>> {
        let mut active = self.work_slot()?;
        if active.is_some() {
            if automatic {
                return Ok(None);
            }
            return Err("Aguarde ou pause a tarefa atual antes do backup.".into());
        }
        let mut conn = self.open()?;
        let tx = conn.transaction().map_err(err)?;
        if automatic {
            let due:bool=tx.query_row("SELECT enabled AND (next_attempt IS NULL OR julianday(next_attempt)<=julianday('now')) AND NOT EXISTS(SELECT 1 FROM catalog_backup_runs WHERE state IN('running','paused','interrupted','incomplete')) FROM catalog_backup_settings WHERE id=1",[],|r|r.get(0)).map_err(err)?;
            if !due {
                return Ok(None);
            }
        }
        let id = Uuid::new_v4().to_string();
        tx.execute("INSERT INTO catalog_backup_runs(id,state,automatic,account_id,created_at) SELECT ?1,'running',?2,CASE WHEN remote THEN account_id END,?3 FROM catalog_backup_settings WHERE id=1",params![id,automatic,now()]).map_err(err)?;
        tx.commit().map_err(err)?;
        *active = Some((id.clone(), CancellationToken::default()));
        Ok(Some(id))
    }
    pub fn resume_catalog_backup(&self, id: &str) -> Result<()> {
        let mut active = self.work_slot()?;
        if active.is_some() {
            return Err("Aguarde ou pause a tarefa atual.".into());
        }
        let conn = self.open()?;
        if conn.execute("UPDATE catalog_backup_runs SET state='running',last_error=NULL,finished_at=NULL WHERE id=?1 AND state IN('paused','interrupted','incomplete')",[id]).map_err(err)?!=1{return Err("Este backup não pode ser retomado.".into());}
        notices::next_attempt(&conn, "catalog_backup", id)?;
        *active = Some((id.into(), CancellationToken::default()));
        Ok(())
    }
    pub fn abandon_catalog_backup(&self, id: &str) -> Result<()> {
        let active = self.work_slot()?;
        if active.as_ref().is_some_and(|(key, _)| key == id) {
            return Err(
                "Pause o backup e aguarde a confirmação antes de encerrar a tentativa.".into(),
            );
        }
        let conn = self.open()?;
        if conn.execute("UPDATE catalog_backup_runs SET state='abandoned',finished_at=?2 WHERE id=?1 AND state IN('paused','interrupted','incomplete')",params![id,now()]).map_err(err)?!=1{return Err("Esta tentativa não pode ser encerrada.".into());}
        conn.execute("UPDATE catalog_backup_settings SET next_attempt=strftime('%Y-%m-%dT%H:%M:%fZ','now','+1 hour') WHERE id=1",[]).map_err(err)?;
        Ok(())
    }
    pub fn execute_catalog_backup(&self, id: &str) {
        self.execute_catalog_backup_with(id, &Http::new());
    }
    pub(super) fn execute_catalog_backup_with(&self, id: &str, http: &Result<Http>) {
        let token = self.active.lock().ok().and_then(|a| {
            a.as_ref()
                .filter(|(key, _)| key == id)
                .map(|(_, c)| c.clone())
        });
        let Some(token) = token else {
            return;
        };
        let result = (|| -> Result<()> {
            let conn = self.open()?;
            let (automatic, account, path): (bool, Option<String>, Option<String>) = conn
                .query_row(
                    "SELECT automatic,account_id,path FROM catalog_backup_runs WHERE id=?1",
                    [id],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                )
                .map_err(err)?;
            let path = if let Some(path) = path {
                PathBuf::from(path)
            } else {
                let entry = self.create_catalog_backup_cancellable(None, &token)?;
                conn.execute(
                    "UPDATE catalog_backup_runs SET snapshot_id=?2,path=?3 WHERE id=?1",
                    params![id, entry.id, entry.path],
                )
                .map_err(err)?;
                PathBuf::from(entry.path)
            };
            let (manifest, _) = catalog_backup::verify_package_cancellable(&path, &token)?;
            if let Some(account) = account {
                let http = http.as_ref().map_err(Clone::clone)?;
                self.upload_catalog_package(http, id, &account, &path, &manifest, &token)?;
            }
            if token.is_cancelled() {
                return Err("Backup do catálogo pausado.".into());
            }
            conn.execute("UPDATE catalog_backup_runs SET state='completed',finished_at=?2,last_error=NULL WHERE id=?1",params![id,now()]).map_err(err)?;
            if automatic {
                conn.execute("UPDATE catalog_backup_settings SET next_attempt=strftime('%Y-%m-%dT%H:%M:%fZ','now','+'||interval_hours||' hours') WHERE id=1",[]).map_err(err)?;
                let warning = self.prune_automatic_backups().err();
                conn.execute(
                    "UPDATE catalog_backup_settings SET retention_warning=?1 WHERE id=1",
                    [warning],
                )
                .map_err(err)?;
            }
            Ok(())
        })();
        if let Err(error) = result {
            if let Ok(conn) = self.open() {
                let _=conn.execute("UPDATE catalog_backup_runs SET state=?2,last_error=?3,finished_at=?4 WHERE id=?1",params![id,if token.is_cancelled(){"paused"}else{"incomplete"},error,now()]);
            }
        }
        if let Ok(mut active) = self.active.lock() {
            if active.as_ref().is_some_and(|(key, _)| key == id) {
                *active = None;
            }
        }
    }
    fn prune_automatic_backups(&self) -> Result<()> {
        let _guard = self.backup_gate.lock().map_err(err)?;
        let conn = self.open()?;
        let keep = settings(&conn)?.retention_count;
        let mut stmt=conn.prepare("SELECT id,snapshot_id,path FROM catalog_backup_runs WHERE automatic=1 AND state='completed' AND deleted_at IS NULL ORDER BY created_at DESC,rowid DESC LIMIT -1 OFFSET ?1").map_err(err)?;
        let mut rows = stmt.query([keep]).map_err(err)?;
        let mut warnings = 0;
        while let Some(row) = rows.next().map_err(err)? {
            let id: String = row.get(0).map_err(err)?;
            let snapshot: String = row.get(1).map_err(err)?;
            let path: String = row.get(2).map_err(err)?;
            if self
                .remove_automatic_package(&snapshot, Path::new(&path))
                .is_err()
            {
                warnings += 1;
                continue;
            }
            conn.execute(
                "UPDATE catalog_backup_runs SET deleted_at=?2 WHERE id=?1",
                params![id, now()],
            )
            .map_err(err)?;
        }
        if warnings > 0 {
            return Err(format!("{warnings} pacote(s) antigo(s) mantido(s): a pasta ou os arquivos mudaram. Confira manualmente; o novo backup está concluído."));
        }
        Ok(())
    }
    fn remove_automatic_package(&self, id: &str, path: &Path) -> Result<()> {
        if Uuid::parse_str(id).is_err() {
            return Err("Identidade inválida.".into());
        }
        let parent = canonical_root(&self.root.join("catalog-backups"))?;
        let expected = parent.join(format!("lumina-catalog-{id}"));
        let actual = canonical_root(path)?;
        if actual != expected {
            return Err("Pacote fora da pasta gerenciada.".into());
        }
        let (manifest, _) = catalog_backup::verify_package(&actual)?;
        let catalog: String = self
            .open()?
            .query_row("SELECT id FROM catalog_identity", [], |r| r.get(0))
            .map_err(err)?;
        if manifest.id != id || manifest.catalog_id != catalog {
            return Err("Pacote de outro catálogo.".into());
        }
        let allowed = [
            "catalog.sqlite",
            "catalog.json",
            "organization.ndjson",
            "LEIA-ME.txt",
            "manifest.json",
        ];
        for entry in fs::read_dir(&actual).map_err(err)? {
            let entry = entry.map_err(err)?;
            let meta = fs::symlink_metadata(entry.path()).map_err(err)?;
            if is_link(&meta)
                || !meta.is_file()
                || !allowed.iter().any(|name| entry.file_name() == *name)
            {
                return Err("A pasta contém arquivos não gerenciados.".into());
            }
        }
        // No recursive deletion, traversal, or remotely propagated removal.
        for name in allowed {
            fs::remove_file(actual.join(name)).map_err(err)?;
        }
        fs::remove_dir(actual).map_err(err)
    }
}
#[tauri::command]
pub async fn global_catalog_backup_status(state: tauri::State<'_, Shared>) -> Result<Status> {
    let w = state.inner().clone();
    blocking(move || w.backup_service_status()).await
}
#[tauri::command]
pub async fn set_global_catalog_backup_settings(
    settings: Settings,
    state: tauri::State<'_, Shared>,
) -> Result<()> {
    let w = state.inner().clone();
    blocking(move || w.set_backup_settings(settings)).await
}
#[tauri::command]
pub async fn start_global_catalog_backup(state: tauri::State<'_, Shared>) -> Result<String> {
    let w = state.inner().clone();
    let id = blocking({
        let w = w.clone();
        move || {
            w.begin_catalog_backup(false)?
                .ok_or("O backup não foi iniciado.".into())
        }
    })
    .await?;
    let worker = id.clone();
    tauri::async_runtime::spawn_blocking(move || w.execute_catalog_backup(&worker));
    Ok(id)
}
#[tauri::command]
pub async fn resume_global_catalog_backup(
    id: String,
    state: tauri::State<'_, Shared>,
) -> Result<()> {
    let w = state.inner().clone();
    let worker = id.clone();
    blocking({
        let w = w.clone();
        move || w.resume_catalog_backup(&id)
    })
    .await?;
    tauri::async_runtime::spawn_blocking(move || w.execute_catalog_backup(&worker));
    Ok(())
}
#[tauri::command]
pub async fn abandon_global_catalog_backup(
    id: String,
    state: tauri::State<'_, Shared>,
) -> Result<()> {
    let w = state.inner().clone();
    blocking(move || w.abandon_catalog_backup(&id)).await
}
