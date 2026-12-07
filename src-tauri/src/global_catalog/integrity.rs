//! Read-only media maintenance. Receipts never authorize source deletion.
use super::drive_auth::{Http, Session};
use super::*;
use rusqlite::TransactionBehavior;

pub(super) const SCHEMA:&str="
CREATE TABLE maintenance_settings(id INTEGER PRIMARY KEY CHECK(id=1),enabled INTEGER NOT NULL DEFAULT 1,interval_days INTEGER NOT NULL DEFAULT 30,remote INTEGER NOT NULL DEFAULT 0,notifications INTEGER NOT NULL DEFAULT 1,next_attempt TEXT,last_notification_error TEXT);
INSERT INTO maintenance_settings(id)VALUES(1);
CREATE TABLE integrity_runs(id TEXT PRIMARY KEY,state TEXT NOT NULL,remote INTEGER NOT NULL,account_id TEXT,automatic INTEGER NOT NULL,created_at TEXT NOT NULL,finished_at TEXT,last_error TEXT);
CREATE TABLE integrity_items(id INTEGER PRIMARY KEY,run_id TEXT NOT NULL REFERENCES integrity_runs(id),content_id INTEGER NOT NULL REFERENCES contents(id),archive_id TEXT NOT NULL,relative_path TEXT NOT NULL,physical TEXT NOT NULL DEFAULT 'pending',remote TEXT NOT NULL DEFAULT 'pending',checked_at TEXT,last_error TEXT,UNIQUE(run_id,content_id));
CREATE INDEX idx_integrity_work ON integrity_items(run_id,physical,id);
CREATE INDEX idx_integrity_page ON integrity_items(run_id,id);
CREATE TABLE integrity_receipts(content_id INTEGER PRIMARY KEY REFERENCES contents(id),archive_id TEXT NOT NULL,relative_path TEXT NOT NULL,checked_at TEXT NOT NULL);
";
#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Settings {
    pub enabled: bool,
    pub interval_days: i64,
    pub remote: bool,
    pub notifications: bool,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Run {
    pub id: String,
    pub state: String,
    pub remote: bool,
    pub automatic: bool,
    pub created_at: String,
    pub finished_at: Option<String>,
    pub items: i64,
    pub verified: i64,
    pub unavailable: i64,
    pub remote_verified: i64,
    pub remote_pending: i64,
    pub last_error: Option<String>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub id: i64,
    pub content: Content,
    pub physical: String,
    pub remote: String,
    pub checked_at: Option<String>,
    pub last_error: Option<String>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub settings: Settings,
    pub next_attempt: Option<String>,
    pub last_notification_error: Option<String>,
    pub runs: Vec<Run>,
}
fn settings(conn: &Connection) -> Result<Settings> {
    conn.query_row(
        "SELECT enabled,interval_days,remote,notifications FROM maintenance_settings WHERE id=1",
        [],
        |r| {
            Ok(Settings {
                enabled: r.get(0)?,
                interval_days: r.get(1)?,
                remote: r.get(2)?,
                notifications: r.get(3)?,
            })
        },
    )
    .map_err(err)
}
fn matches_location(conn: &Connection, content: i64, archive: &str, path: &str) -> Result<bool> {
    conn.query_row("SELECT EXISTS(SELECT 1 FROM archive_files WHERE content_id=?1 AND volume_id=?2 AND relative_path=?3)",params![content,archive,path],|r|r.get(0)).map_err(err)
}
impl Workspace {
    pub fn maintenance_status(&self) -> Result<Status> {
        let conn = self.open()?;
        let (next_attempt, last_notification_error) = conn
            .query_row(
                "SELECT next_attempt,last_notification_error FROM maintenance_settings WHERE id=1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(err)?;
        let mut stmt=conn.prepare("SELECT r.id,r.state,r.remote,r.automatic,r.created_at,r.finished_at,COUNT(i.id),COALESCE(SUM(i.physical='verified'),0),COALESCE(SUM(i.physical='unavailable'),0),COALESCE(SUM(i.remote='verified'),0),COALESCE(SUM(i.remote='unavailable'),0),r.last_error FROM integrity_runs r LEFT JOIN integrity_items i ON i.run_id=r.id GROUP BY r.id ORDER BY r.rowid DESC LIMIT 10").map_err(err)?;
        let runs = stmt
            .query_map([], |r| {
                Ok(Run {
                    id: r.get(0)?,
                    state: r.get(1)?,
                    remote: r.get(2)?,
                    automatic: r.get(3)?,
                    created_at: r.get(4)?,
                    finished_at: r.get(5)?,
                    items: r.get(6)?,
                    verified: r.get(7)?,
                    unavailable: r.get(8)?,
                    remote_verified: r.get(9)?,
                    remote_pending: r.get(10)?,
                    last_error: r.get(11)?,
                })
            })
            .map_err(err)?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(err)?;
        Ok(Status {
            settings: settings(&conn)?,
            next_attempt,
            last_notification_error,
            runs,
        })
    }
    pub fn set_maintenance_settings(&self, s: Settings) -> Result<()> {
        if ![7, 30, 90].contains(&s.interval_days) {
            return Err("Escolha um intervalo de 7, 30 ou 90 dias.".into());
        }
        self.open()?.execute("UPDATE maintenance_settings SET enabled=?1,interval_days=?2,remote=?3,notifications=?4,next_attempt=NULL WHERE id=1",params![s.enabled,s.interval_days,s.remote,s.notifications]).map_err(err)?;
        Ok(())
    }
    pub fn create_integrity(&self, remote: bool, automatic: bool) -> Result<Option<String>> {
        let mut active = self.work_slot()?;
        if active.is_some() {
            if automatic {
                return Ok(None);
            }
            return Err("Aguarde ou pause a tarefa em andamento.".into());
        }
        let mut conn = self.open()?;
        let s = settings(&conn)?;
        if automatic {
            let due:bool=conn.query_row("SELECT enabled AND (next_attempt IS NULL OR julianday(next_attempt)<=julianday('now')) AND NOT EXISTS(SELECT 1 FROM integrity_runs WHERE state IN('running','paused','interrupted','incomplete')) FROM maintenance_settings WHERE id=1",[],|r|r.get(0)).map_err(err)?;
            if !due {
                return Ok(None);
            }
        }
        // Disconnected volumes are not opened or treated as corruption.
        let connected = if automatic {
            let mut stmt = conn
                .prepare("SELECT id,path,volume_id FROM archive_volumes")
                .map_err(err)?;
            let rows = stmt
                .query_map([], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                    ))
                })
                .map_err(err)?;
            let mut ids = Vec::new();
            for row in rows {
                let (id, path, expected) = row.map_err(err)?;
                if canonical_root(Path::new(&path))
                    .ok()
                    .and_then(|p| volume::identify(&p).ok())
                    .is_some_and(|v| v.id == expected)
                {
                    ids.push(id);
                }
            }
            Some(serde_json::to_string(&ids).map_err(err)?)
        } else {
            None
        };
        let remote = if automatic { s.remote } else { remote };
        let session = if remote {
            self.read_drive_secret::<Session>("drive-session.dpapi")
                .ok()
                .flatten()
                .filter(|s| !s.invalidated)
        } else {
            None
        };
        let tx = conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(err)?;
        let id = Uuid::new_v4().to_string();
        tx.execute("INSERT INTO integrity_runs(id,state,remote,account_id,automatic,created_at)VALUES(?1,'running',?2,?3,?4,?5)",params![id,remote,session.map(|s|s.account.id),automatic,now()]).map_err(err)?;
        tx.execute("INSERT INTO integrity_items(run_id,content_id,archive_id,relative_path,remote) SELECT ?1,f.content_id,f.volume_id,f.relative_path,CASE WHEN ?2 THEN 'pending' ELSE 'not_requested' END FROM archive_files f JOIN preservation p ON p.content_id=f.content_id AND p.value='preserve' LEFT JOIN integrity_receipts r ON r.content_id=f.content_id AND r.archive_id=f.volume_id AND r.relative_path=f.relative_path WHERE ?3=0 OR (f.volume_id IN(SELECT value FROM json_each(?4)) AND julianday(COALESCE(r.checked_at,f.verified_at))<=julianday('now',?5))",params![id,remote,automatic,connected,format!("-{} days",s.interval_days)]).map_err(err)?;
        let count: i64 = tx
            .query_row(
                "SELECT COUNT(*) FROM integrity_items WHERE run_id=?1",
                [&id],
                |r| r.get(0),
            )
            .map_err(err)?;
        if count == 0 {
            tx.execute("DELETE FROM integrity_runs WHERE id=?1", [&id])
                .map_err(err)?;
            if automatic {
                tx.execute("UPDATE maintenance_settings SET next_attempt=strftime('%Y-%m-%dT%H:%M:%fZ','now','+1 hour')",[]).map_err(err)?;
            }
            tx.commit().map_err(err)?;
            return if automatic {
                Ok(None)
            } else {
                Err(
                    "Não há versões preservadas com cópia principal registrada para conferir."
                        .into(),
                )
            };
        }
        tx.execute("UPDATE maintenance_settings SET next_attempt=strftime('%Y-%m-%dT%H:%M:%fZ','now','+1 day')",[]).map_err(err)?;
        tx.execute("UPDATE integrity_runs SET state='stale' WHERE id<>?1 AND state IN('paused','interrupted','incomplete')",[&id]).map_err(err)?;
        tx.commit().map_err(err)?;
        *active = Some((id.clone(), CancellationToken::default()));
        Ok(Some(id))
    }
    pub fn resume_integrity(&self, id: &str) -> Result<()> {
        let mut active = self.work_slot()?;
        if active.is_some() {
            return Err("Aguarde ou pause a tarefa em andamento.".into());
        }
        let mut conn = self.open()?;
        let tx = conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(err)?;
        let state: String = tx
            .query_row("SELECT state FROM integrity_runs WHERE id=?1", [id], |r| {
                r.get(0)
            })
            .map_err(err)?;
        if !["paused", "interrupted", "incomplete"].contains(&state.as_str()) {
            return Err("Esta conferência não pode ser retomada.".into());
        }
        let (remote, expected): (bool, Option<String>) = tx
            .query_row(
                "SELECT remote,account_id FROM integrity_runs WHERE id=?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(err)?;
        if remote {
            let current = self
                .read_drive_secret::<Session>("drive-session.dpapi")
                .ok()
                .flatten()
                .filter(|s| !s.invalidated)
                .map(|s| s.account.id);
            if expected.is_some() && current.is_some() && expected != current {
                return Err(
                    "Reconecte a conta usada nesta conferência ou prepare uma nova seleção.".into(),
                );
            }
            if expected.is_none() {
                tx.execute(
                    "UPDATE integrity_runs SET account_id=?2 WHERE id=?1",
                    params![id, current],
                )
                .map_err(err)?;
            }
        }
        tx.execute("UPDATE integrity_items SET physical='pending',remote=CASE WHEN (SELECT remote FROM integrity_runs WHERE id=?1) THEN 'pending' ELSE 'not_requested' END,checked_at=NULL,last_error=NULL WHERE run_id=?1",[id]).map_err(err)?;
        tx.execute("UPDATE integrity_runs SET state='running',finished_at=NULL,last_error=NULL WHERE id=?1",[id]).map_err(err)?;
        tx.commit().map_err(err)?;
        notices::next_attempt(&conn, "integrity", id)?;
        *active = Some((id.into(), CancellationToken::default()));
        Ok(())
    }
    pub fn execute_integrity(&self, id: &str) {
        let token = self.active.lock().ok().and_then(|a| {
            a.as_ref()
                .filter(|(key, _)| key == id)
                .map(|(_, c)| c.clone())
        });
        let Some(token) = token else {
            return;
        };
        let result = (|| self.integrity_work(id, &token, &Http::new()?))();
        if let Err(error) = result {
            if let Ok(conn) = self.open() {
                let error = if token.is_cancelled() {
                    "Conferência pausada. Ao retomar, a seleção será conferida novamente."
                        .to_string()
                } else {
                    error
                };
                let _=conn.execute("UPDATE integrity_runs SET state=?2,last_error=?3 WHERE id=?1 AND state='running'",params![id,if token.is_cancelled(){"paused"}else{"incomplete"},error]);
            }
        }
        if let Ok(mut a) = self.active.lock() {
            if a.as_ref().is_some_and(|(key, _)| key == id) {
                *a = None;
            }
        }
    }
    pub(super) fn integrity_work(
        &self,
        id: &str,
        cancel: &CancellationToken,
        http: &Http,
    ) -> Result<()> {
        let conn = self.open()?;
        let (remote, account): (bool, Option<String>) = conn
            .query_row(
                "SELECT remote,account_id FROM integrity_runs WHERE id=?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(err)?;
        loop {
            crate::resource::background_checkpoint(cancel)?;
            if cancel.is_cancelled() {
                return Err(
                    "Conferência pausada. Ao retomar, a seleção será conferida novamente.".into(),
                );
            }
            let item:Option<(i64,i64,String,String)>=conn.query_row("SELECT id,content_id,archive_id,relative_path FROM integrity_items WHERE run_id=?1 AND physical='pending' ORDER BY id LIMIT 1",[id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?))).optional().map_err(err)?;
            let Some((item, content, archive, path)) = item else {
                break;
            };
            let mut physical = "unavailable";
            let mut cloud = if remote {
                "unavailable"
            } else {
                "not_requested"
            };
            let mut message = None;
            let result = (|| -> Result<()> {
                if !matches_location(&conn, content, &archive, &path)? {
                    return Err("O local principal mudou. Prepare outra conferência.".into());
                }
                let c = review::content(&conn, content)?;
                let (file_path, name) = archive::archive_media(&conn, content)?
                    .ok_or("Não há cópia principal registrada.")?;
                let primary = media_access::open_media(file_path, &c.sha256, 0, name, cancel)?;
                if primary.file.metadata().map_err(err)?.len() != c.bytes as u64 {
                    return Err("O tamanho da cópia principal difere do catálogo.".into());
                }
                physical = "verified";
                conn.execute("INSERT INTO integrity_receipts VALUES(?1,?2,?3,?4) ON CONFLICT(content_id) DO UPDATE SET archive_id=excluded.archive_id,relative_path=excluded.relative_path,checked_at=excluded.checked_at",params![content,archive,path,now()]).map_err(err)?;
                if remote {
                    let account = account
                        .as_deref()
                        .ok_or("Conecte a conta Google usada na cópia para conferir o Drive.")?;
                    self.verify_managed_copy(&conn, http, account, &c, cancel)?;
                    cloud = "verified";
                }
                let _stable = primary.file;
                Ok(())
            })();
            if cancel.is_cancelled() {
                return Err("Conferência pausada.".into());
            }
            if let Err(e) = result {
                message = Some(e);
            }
            conn.execute("UPDATE integrity_items SET physical=?2,remote=?3,checked_at=?4,last_error=?5 WHERE id=?1",params![item,physical,cloud,now(),message]).map_err(err)?;
        }
        conn.execute("UPDATE integrity_runs SET state=CASE WHEN EXISTS(SELECT 1 FROM integrity_items WHERE run_id=?1 AND (physical<>'verified' OR remote='unavailable')) THEN 'incomplete' ELSE 'completed' END,finished_at=?2 WHERE id=?1",params![id,now()]).map_err(err)?;
        Ok(())
    }
    pub(super) fn verify_managed_copy(
        &self,
        conn: &Connection,
        http: &Http,
        account: &str,
        c: &Content,
        cancel: &CancellationToken,
    ) -> Result<()> {
        let(id,path):(String,String)=conn.query_row("SELECT remote_id,remote_path FROM drive_files WHERE account_id=?1 AND content_id=?2 AND verified_at IS NOT NULL",params![account,c.id],|r|Ok((r.get(0)?,r.get(1)?))).optional().map_err(err)?.ok_or("Não há cópia remota conferida registrada nesta conta.")?;
        let path = drive_transfer::normalized_path(&path)?;
        let (folder, name) = path.rsplit_once('/').unwrap_or(("", path.as_str()));
        let parent: String = conn
            .query_row(
                "SELECT remote_id FROM drive_folders WHERE account_id=?1 AND path=?2",
                params![account, folder],
                |r| r.get(0),
            )
            .map_err(err)?;
        let remote = self
            .remote(http, account, &id)?
            .ok_or("A cópia remota ficou indisponível.")?;
        let catalog: String = conn
            .query_row("SELECT id FROM catalog_identity", [], |r| r.get(0))
            .map_err(err)?;
        self.verify_remote(
            http, account, c.id, c, &remote, &parent, name, &catalog, cancel,
        )
    }
    pub fn integrity_items(&self, id: &str, after: i64) -> Result<Page<Item>> {
        let conn = self.open()?;
        let mut stmt=conn.prepare("SELECT id,content_id,physical,remote,checked_at,last_error FROM integrity_items WHERE run_id=?1 AND id>?2 ORDER BY id LIMIT 51").map_err(err)?;
        let rows = stmt
            .query_map(params![id, after], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, Option<String>>(4)?,
                    r.get::<_, Option<String>>(5)?,
                ))
            })
            .map_err(err)?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(err)?;
        let next = (rows.len() > 50).then(|| rows[49].0);
        let items = rows
            .into_iter()
            .take(50)
            .map(|(id, content, physical, remote, checked_at, last_error)| {
                Ok(Item {
                    id,
                    content: review::content(&conn, content)?,
                    physical,
                    remote,
                    checked_at,
                    last_error,
                })
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(Page { items, next })
    }
    pub fn periodic_integrity(&self) -> Result<Option<String>> {
        if !self.initialized.load(Ordering::Acquire)
            || self.stopping.load(Ordering::Acquire)
            || self.root.join("pending-restore.json").exists()
        {
            return Ok(None);
        }
        self.create_integrity(false, true)
    }
}
#[tauri::command]
pub async fn global_maintenance_status(state: tauri::State<'_, Shared>) -> Result<Status> {
    let w = state.inner().clone();
    blocking(move || w.maintenance_status()).await
}
#[tauri::command]
pub async fn set_global_maintenance(
    settings: Settings,
    state: tauri::State<'_, Shared>,
) -> Result<()> {
    let w = state.inner().clone();
    blocking(move || w.set_maintenance_settings(settings)).await
}
#[tauri::command]
pub async fn start_global_integrity(
    remote: bool,
    state: tauri::State<'_, Shared>,
) -> Result<String> {
    let w = state.inner().clone();
    blocking(move || {
        let id = w
            .create_integrity(remote, false)?
            .ok_or("Nenhuma conferência preparada.")?;
        let job = id.clone();
        tauri::async_runtime::spawn_blocking(move || w.execute_integrity(&job));
        Ok(id)
    })
    .await
}
#[tauri::command]
pub async fn resume_global_integrity(id: String, state: tauri::State<'_, Shared>) -> Result<()> {
    let w = state.inner().clone();
    blocking(move || {
        w.resume_integrity(&id)?;
        tauri::async_runtime::spawn_blocking(move || w.execute_integrity(&id));
        Ok(())
    })
    .await
}
#[tauri::command]
pub async fn global_integrity_items(
    id: String,
    after: i64,
    state: tauri::State<'_, Shared>,
) -> Result<Page<Item>> {
    let w = state.inner().clone();
    blocking(move || w.integrity_items(&id, after)).await
}
