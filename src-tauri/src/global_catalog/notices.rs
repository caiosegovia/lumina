//! Durable task transitions, grouped before delivery. No filenames in OS text.
use super::*;
pub(super) const SCHEMA:&str="
CREATE TABLE task_notices(id INTEGER PRIMARY KEY AUTOINCREMENT,kind TEXT NOT NULL,task_id TEXT NOT NULL,stage TEXT NOT NULL,state TEXT NOT NULL,created_at TEXT NOT NULL,read_at TEXT,windows_at TEXT,UNIQUE(kind,task_id,stage,state));
CREATE INDEX idx_notice_delivery ON task_notices(windows_at,read_at,id);
CREATE TABLE task_notice_attempts(kind TEXT NOT NULL,task_id TEXT NOT NULL,attempt INTEGER NOT NULL,PRIMARY KEY(kind,task_id));
";
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Notice {
    pub id: i64,
    pub kind: String,
    pub state: String,
    pub created_at: String,
    pub read_at: Option<String>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Feed {
    pub unread: i64,
    pub page: Page<Notice>,
}
pub struct Batch {
    pub completed: i64,
    pub attention: i64,
}
pub(super) fn next_attempt(conn: &Connection, kind: &str, id: &str) -> Result<()> {
    conn.execute("INSERT INTO task_notice_attempts VALUES(?1,?2,1) ON CONFLICT(kind,task_id) DO UPDATE SET attempt=attempt+1",params![kind,id]).map_err(err)?;
    Ok(())
}

pub(super) fn collect(conn: &Connection, seed: bool) -> Result<()> {
    for (table, kind, stage, condition) in [
        (
            "inventory_runs",
            "inventory",
            "attempt_id",
            "CASE WHEN state='completed' AND errors>0 THEN 'attention' ELSE state END",
        ),
        ("archive_plans", "archive", "phase", "state"),
        ("drive_runs", "drive", "phase", "state"),
        ("recovery_runs", "recovery", "phase", "state"),
        ("cleanup_runs", "cleanup", "''", "state"),
        ("discovery_runs", "discovery", "''", "state"),
        ("adoption_runs", "adoption", "''", "state"),
        ("integrity_runs", "integrity", "''", "state"),
        ("video_jobs", "video", "''", "state"),
        ("catalog_backup_runs", "catalog_backup", "''", "state"),
    ] {
        // Identifiers and expressions above are static application code.
        let stage = if stage == "''" {
            stage.to_string()
        } else {
            format!("recent.{stage}")
        };
        let stage=format!("({stage}||':'||COALESCE((SELECT attempt FROM task_notice_attempts a WHERE a.kind=?1 AND a.task_id=recent.id),0))");
        let condition = condition
            .replace("errors", "recent.errors")
            .replace("state", "recent.state");
        let sql=format!("INSERT OR IGNORE INTO task_notices(kind,task_id,stage,state,created_at,read_at,windows_at) SELECT ?1,id,{stage},{condition},?2,?3,?3 FROM (SELECT * FROM {table} ORDER BY rowid DESC LIMIT 200) recent WHERE recent.state IN('ready','completed','incomplete','failed','error') AND NOT EXISTS(SELECT 1 FROM task_notices n WHERE n.kind=?1 AND n.task_id=recent.id AND n.stage={stage} AND n.state={condition})");
        conn.execute(
            &sql,
            params![kind, now(), if seed { Some(now()) } else { None }],
        )
        .map_err(err)?;
    }
    conn.execute("UPDATE task_notices SET windows_at=?1 WHERE windows_at IS NULL AND NOT(SELECT notifications FROM maintenance_settings WHERE id=1)",[now()]).map_err(err)?;
    Ok(())
}
impl Workspace {
    pub fn collect_task_notices(&self) -> Result<()> {
        if !self.initialized.load(Ordering::Acquire) || self.stopping.load(Ordering::Acquire) {
            return Ok(());
        }
        let mut conn = self.open()?;
        let tx = conn.transaction().map_err(err)?;
        collect(&tx, false)?;
        tx.commit().map_err(err)
    }
    pub fn task_notices(&self, before: i64) -> Result<Feed> {
        self.collect_task_notices()?;
        let conn = self.open()?;
        let unread = conn
            .query_row(
                "SELECT COUNT(*) FROM task_notices WHERE read_at IS NULL",
                [],
                |r| r.get(0),
            )
            .map_err(err)?;
        let mut stmt=conn.prepare("SELECT id,kind,state,created_at,read_at FROM task_notices WHERE id<?1 ORDER BY id DESC LIMIT 51").map_err(err)?;
        let rows = stmt
            .query_map([if before <= 0 { i64::MAX } else { before }], |r| {
                Ok(Notice {
                    id: r.get(0)?,
                    kind: r.get(1)?,
                    state: r.get(2)?,
                    created_at: r.get(3)?,
                    read_at: r.get(4)?,
                })
            })
            .map_err(err)?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(err)?;
        let next = (rows.len() > 50).then(|| rows[49].id);
        Ok(Feed {
            unread,
            page: Page {
                items: rows.into_iter().take(50).collect(),
                next,
            },
        })
    }
    pub fn read_task_notices(&self, through: i64) -> Result<()> {
        if through <= 0 {
            return Err("Escolha um aviso existente para marcar como visto.".into());
        }
        self.open()?.execute("UPDATE task_notices SET read_at=?2,windows_at=COALESCE(windows_at,?2) WHERE id<=?1 AND read_at IS NULL",params![through,now()]).map_err(err)?;
        Ok(())
    }
    pub fn notification_batch(&self) -> Result<Option<Batch>> {
        if !self.initialized.load(Ordering::Acquire) || self.stopping.load(Ordering::Acquire) {
            return Ok(None);
        }
        let mut conn = self.open()?;
        let tx = conn.transaction().map_err(err)?;
        let enabled: bool = tx
            .query_row(
                "SELECT notifications FROM maintenance_settings WHERE id=1",
                [],
                |r| r.get(0),
            )
            .map_err(err)?;
        // Leave unread in-app history available even with OS notices disabled.
        if !enabled {
            tx.execute(
                "UPDATE task_notices SET windows_at=?1 WHERE windows_at IS NULL",
                [now()],
            )
            .map_err(err)?;
            tx.commit().map_err(err)?;
            return Ok(None);
        }
        let (count,attention,last):(i64,i64,Option<String>)=tx.query_row("SELECT COUNT(*),COALESCE(SUM(state<>'completed'),0),MAX(created_at) FROM task_notices WHERE windows_at IS NULL AND read_at IS NULL",[],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).map_err(err)?;
        if count == 0 {
            return Ok(None);
        }
        let quiet = last
            .as_deref()
            .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
            .is_some_and(|t| Utc::now().signed_duration_since(t).num_seconds() >= 5);
        if !quiet {
            return Ok(None);
        }
        tx.execute(
            "UPDATE task_notices SET windows_at=?1 WHERE windows_at IS NULL AND read_at IS NULL",
            [now()],
        )
        .map_err(err)?;
        tx.commit().map_err(err)?;
        Ok(Some(Batch {
            completed: count - attention,
            attention,
        }))
    }
    pub fn notification_delivery(&self, error: Option<&str>) {
        if let Ok(conn) = self.open() {
            let _ = conn.execute(
                "UPDATE maintenance_settings SET last_notification_error=?1 WHERE id=1",
                [error],
            );
        }
    }
}
#[tauri::command]
pub async fn global_task_notices(before: i64, state: tauri::State<'_, Shared>) -> Result<Feed> {
    let w = state.inner().clone();
    blocking(move || w.task_notices(before)).await
}
#[tauri::command]
pub async fn read_global_task_notices(through: i64, state: tauri::State<'_, Shared>) -> Result<()> {
    let w = state.inner().clone();
    blocking(move || w.read_task_notices(through)).await
}
