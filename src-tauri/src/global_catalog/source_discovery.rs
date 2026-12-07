//! Find media folders without hashing or modifying media. The tree lives in SQLite.
use super::*;
pub(super) const SCHEMA:&str="
CREATE TABLE discovery_runs(id TEXT PRIMARY KEY,root TEXT NOT NULL,volume_id TEXT NOT NULL,state TEXT NOT NULL,created_at TEXT NOT NULL,last_error TEXT);
CREATE TABLE discovery_tasks(id INTEGER PRIMARY KEY,run_id TEXT NOT NULL REFERENCES discovery_runs(id),path TEXT NOT NULL,state TEXT NOT NULL DEFAULT 'pending',media INTEGER NOT NULL DEFAULT 0,bytes INTEGER NOT NULL DEFAULT 0,skipped INTEGER NOT NULL DEFAULT 0,last_error TEXT,UNIQUE(run_id,path));
CREATE INDEX idx_discovery_work ON discovery_tasks(run_id,state,id);
CREATE INDEX idx_discovery_page ON discovery_tasks(run_id,id);
";
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Run {
    pub id: String,
    pub root: String,
    pub state: String,
    pub created_at: String,
    pub folders: i64,
    pub pending: i64,
    pub media: i64,
    pub bytes: i64,
    pub skipped: i64,
    pub errors: i64,
    pub last_error: Option<String>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Folder {
    pub id: i64,
    pub path: String,
    pub name: String,
    pub media: i64,
    pub bytes: i64,
    pub state: String,
    pub last_error: Option<String>,
}
impl Workspace {
    pub fn create_discovery(&self, path: &str) -> Result<String> {
        let mut active = self.work_slot()?;
        if active.is_some() {
            return Err("Aguarde ou pause a tarefa em andamento.".into());
        }
        let conn = self.open()?;
        let root = canonical_root(Path::new(path))?;
        let volume = volume::identify(&root)?.id;
        if root.starts_with(canonical_root(&self.root)?) {
            return Err("Escolha uma pasta de mídias fora do catálogo.".into());
        }
        let id = Uuid::new_v4().to_string();
        conn.execute(
            "INSERT INTO discovery_runs VALUES(?1,?2,?3,'running',?4,NULL)",
            params![id, root.to_string_lossy(), volume, now()],
        )
        .map_err(err)?;
        conn.execute(
            "INSERT INTO discovery_tasks(run_id,path)VALUES(?1,?2)",
            params![id, root.to_string_lossy()],
        )
        .map_err(err)?;
        *active = Some((id.clone(), CancellationToken::default()));
        Ok(id)
    }
    pub fn resume_discovery(&self, id: &str) -> Result<()> {
        let mut active = self.work_slot()?;
        if active.is_some() {
            return Err("Aguarde ou pause a tarefa em andamento.".into());
        }
        let conn = self.open()?;
        let (root, volume, state): (String, String, String) = conn
            .query_row(
                "SELECT root,volume_id,state FROM discovery_runs WHERE id=?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .map_err(err)?;
        if !["paused", "interrupted", "incomplete"].contains(&state.as_str()) {
            return Err("Inicie uma nova busca para atualizar os resultados.".into());
        }
        if volume::identify(&canonical_root(Path::new(&root))?)?.id != volume {
            return Err("Conecte a unidade correspondente à busca.".into());
        }
        conn.execute("UPDATE discovery_tasks SET state='pending',last_error=NULL WHERE run_id=?1 AND state='error'",[id]).map_err(err)?;
        conn.execute(
            "UPDATE discovery_runs SET state='running',last_error=NULL WHERE id=?1",
            [id],
        )
        .map_err(err)?;
        notices::next_attempt(&conn, "discovery", id)?;
        *active = Some((id.to_owned(), CancellationToken::default()));
        Ok(())
    }
    pub fn execute_discovery(&self, id: &str) {
        let cancel = self.active.lock().ok().and_then(|s| {
            s.as_ref()
                .filter(|(known, _)| known == id)
                .map(|(_, c)| c.clone())
        });
        let Some(cancel) = cancel else { return };
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            self.discover_work(id, &cancel)
        }))
        .unwrap_or_else(|_| Err("A busca foi interrompida; retome para continuar.".into()));
        if let Err(error) = result {
            if let Ok(conn) = self.open() {
                let _ = conn.execute(
                    "UPDATE discovery_runs SET state='incomplete',last_error=?2 WHERE id=?1",
                    params![id, error],
                );
            }
        }
        if let Ok(mut active) = self.active.lock() {
            if active.as_ref().is_some_and(|(known, _)| known == id) {
                *active = None;
            }
        }
    }
    pub(super) fn discover_work(&self, id: &str, cancel: &CancellationToken) -> Result<()> {
        let mut conn = self.open()?;
        let (path, expected): (String, String) = conn
            .query_row(
                "SELECT root,volume_id FROM discovery_runs WHERE id=?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(err)?;
        let root = canonical_root(Path::new(&path))?;
        let mut protected = vec![canonical_root(&self.root)?];
        let mut stmt = conn
            .prepare("SELECT path FROM archive_volumes")
            .map_err(err)?;
        for path in stmt.query_map([], |r| r.get::<_, String>(0)).map_err(err)? {
            if let Ok(p) = canonical_root(Path::new(&path.map_err(err)?)) {
                protected.push(p);
            }
        }
        drop(stmt);
        loop {
            let _ = crate::resource::background_checkpoint(cancel);
            if cancel.is_cancelled() {
                conn.execute("UPDATE discovery_runs SET state='paused' WHERE id=?1", [id])
                    .map_err(err)?;
                return Ok(());
            }
            if volume::identify(&canonical_root(&root)?)?.id != expected {
                return Err("A unidade conectada não corresponde à busca.".into());
            }
            let task:Option<(i64,String)>=conn.query_row("SELECT id,path FROM discovery_tasks WHERE run_id=?1 AND state='pending' ORDER BY id LIMIT 1",[id],|r|Ok((r.get(0)?,r.get(1)?))).optional().map_err(err)?;
            let Some((task, path)) = task else {
                conn.execute("UPDATE discovery_runs SET state=CASE WHEN EXISTS(SELECT 1 FROM discovery_tasks WHERE run_id=?1 AND state='error') THEN 'incomplete' ELSE 'completed' END WHERE id=?1",[id]).map_err(err)?;
                return Ok(());
            };
            let result = (|| -> Result<()> {
                let directory = canonical_root(Path::new(&path))?;
                if !directory.starts_with(&root) {
                    return Err("Pasta fora do escopo da busca.".into());
                }
                if protected.iter().any(|p| directory.starts_with(p)) {
                    conn.execute("UPDATE discovery_tasks SET state='skipped',skipped=1,last_error='Armazenamento do Lumina não percorrido.' WHERE id=?1",[task]).map_err(err)?;
                    return Ok(());
                }
                let mut media = 0i64;
                let mut bytes = 0i64;
                let mut skipped = 0i64;
                let mut batch = 0;
                let mut tx = conn.transaction().map_err(err)?;
                for entry in fs::read_dir(&directory).map_err(err)? {
                    if cancel.is_cancelled() {
                        return Ok(());
                    }
                    let entry = entry.map_err(err)?;
                    let path = entry.path();
                    let meta = fs::symlink_metadata(&path).map_err(err)?;
                    if is_link(&meta) {
                        skipped += 1;
                        continue;
                    }
                    if meta.is_dir() {
                        let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
                        if [
                            "$recycle.bin",
                            "system volume information",
                            "windows",
                            "program files",
                            "program files (x86)",
                            "programdata",
                            "appdata",
                            ".git",
                            "node_modules",
                        ]
                        .contains(&name.as_str())
                        {
                            skipped += 1;
                            continue;
                        }
                        tx.execute(
                            "INSERT OR IGNORE INTO discovery_tasks(run_id,path)VALUES(?1,?2)",
                            params![id, path.to_string_lossy()],
                        )
                        .map_err(err)?;
                    } else if meta.is_file()
                        && path.extension().and_then(|s| s.to_str()).is_some_and(|s| {
                            crate::pipeline::MEDIA.contains(&s.to_ascii_lowercase().as_str())
                        })
                    {
                        media += 1;
                        bytes = bytes.saturating_add(i64::try_from(meta.len()).map_err(err)?);
                    }
                    batch += 1;
                    if batch == 64 {
                        tx.commit().map_err(err)?;
                        tx = conn.transaction().map_err(err)?;
                        batch = 0;
                    }
                }
                tx.execute("UPDATE discovery_tasks SET state='done',media=?2,bytes=?3,skipped=?4,last_error=NULL WHERE id=?1",params![task,media,bytes,skipped]).map_err(err)?;
                tx.commit().map_err(err)
            })();
            if let Err(error) = result {
                conn.execute(
                    "UPDATE discovery_tasks SET state='error',last_error=?2 WHERE id=?1",
                    params![task, error],
                )
                .map_err(err)?;
            }
        }
    }
    pub fn discoveries(&self) -> Result<Vec<Run>> {
        let conn = self.open()?;
        let mut stmt=conn.prepare("SELECT r.id,r.root,r.state,r.created_at,COUNT(t.id),COALESCE(SUM(t.state='pending'),0),COALESCE(SUM(t.media),0),COALESCE(SUM(t.bytes),0),COALESCE(SUM(t.skipped),0),COALESCE(SUM(t.state='error'),0),r.last_error FROM (SELECT * FROM discovery_runs ORDER BY rowid DESC LIMIT 10) r LEFT JOIN discovery_tasks t ON t.run_id=r.id GROUP BY r.id ORDER BY r.created_at DESC,r.id").map_err(err)?;
        let rows = stmt
            .query_map([], |r| {
                Ok(Run {
                    id: r.get(0)?,
                    root: r.get(1)?,
                    state: r.get(2)?,
                    created_at: r.get(3)?,
                    folders: r.get(4)?,
                    pending: r.get(5)?,
                    media: r.get(6)?,
                    bytes: r.get(7)?,
                    skipped: r.get(8)?,
                    errors: r.get(9)?,
                    last_error: r.get(10)?,
                })
            })
            .map_err(err)?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(err)?;
        Ok(rows)
    }
    pub fn discovery_folders(&self, id: &str, after: i64) -> Result<Page<Folder>> {
        let conn = self.open()?;
        let mut stmt=conn.prepare("SELECT id,path,media,bytes,state,last_error FROM discovery_tasks WHERE run_id=?1 AND id>?2 AND (media>0 OR state IN('error','skipped')) ORDER BY id LIMIT 51").map_err(err)?;
        let rows = stmt
            .query_map(params![id, after], |r| {
                let path: String = r.get(1)?;
                Ok(Folder {
                    id: r.get(0)?,
                    name: Path::new(&path)
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into(),
                    path,
                    media: r.get(2)?,
                    bytes: r.get(3)?,
                    state: r.get(4)?,
                    last_error: r.get(5)?,
                })
            })
            .map_err(err)?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(err)?;
        let next = (rows.len() > 50).then(|| rows[49].id);
        Ok(Page {
            items: rows.into_iter().take(50).collect(),
            next,
        })
    }
}
#[tauri::command]
pub async fn create_global_discovery(
    path: String,
    state: tauri::State<'_, Shared>,
) -> Result<String> {
    let w = state.inner().clone();
    blocking(move || {
        let id = w.create_discovery(&path)?;
        let job = id.clone();
        tauri::async_runtime::spawn_blocking(move || w.execute_discovery(&job));
        Ok(id)
    })
    .await
}
#[tauri::command]
pub async fn resume_global_discovery(id: String, state: tauri::State<'_, Shared>) -> Result<()> {
    let w = state.inner().clone();
    blocking(move || {
        w.resume_discovery(&id)?;
        tauri::async_runtime::spawn_blocking(move || w.execute_discovery(&id));
        Ok(())
    })
    .await
}
#[tauri::command]
pub async fn list_global_discoveries(state: tauri::State<'_, Shared>) -> Result<Vec<Run>> {
    let w = state.inner().clone();
    blocking(move || w.discoveries()).await
}
#[tauri::command]
pub async fn global_discovery_folders(
    id: String,
    after: i64,
    state: tauri::State<'_, Shared>,
) -> Result<Page<Folder>> {
    let w = state.inner().clone();
    blocking(move || w.discovery_folders(&id, after)).await
}
