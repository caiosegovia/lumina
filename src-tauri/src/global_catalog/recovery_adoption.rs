//! Explicit adoption changes catalog locations only, after fresh local hashes.
//! A recovery receipt is not reused as proof of the present file contents.
use super::*;
use rusqlite::TransactionBehavior;

pub(super) const SCHEMA: &str = "
CREATE TABLE adoption_runs(id TEXT PRIMARY KEY,recovery_id TEXT NOT NULL REFERENCES recovery_runs(id),revision INTEGER NOT NULL,destination TEXT NOT NULL,volume_id TEXT NOT NULL,name TEXT NOT NULL,state TEXT NOT NULL,created_at TEXT NOT NULL,approved_at TEXT,completed_at TEXT,last_error TEXT);
CREATE INDEX idx_adoption_recovery ON adoption_runs(recovery_id,created_at DESC);
CREATE TABLE adoption_items(id INTEGER PRIMARY KEY,run_id TEXT NOT NULL REFERENCES adoption_runs(id),content_id INTEGER NOT NULL REFERENCES contents(id),relative_path TEXT NOT NULL,old_volume_id TEXT,old_relative_path TEXT,old_verified_at TEXT,state TEXT NOT NULL DEFAULT 'pending',checked_bytes INTEGER,checked_modified TEXT,last_error TEXT,UNIQUE(run_id,content_id));
CREATE INDEX idx_adoption_work ON adoption_items(run_id,state,id);
CREATE INDEX idx_adoption_page ON adoption_items(run_id,id);
CREATE INDEX idx_recovery_completed ON recovery_runs(state,created_at DESC);
";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Run {
    pub id: String,
    pub destination: String,
    pub name: String,
    pub state: String,
    pub items: i64,
    pub bytes: i64,
    pub checked: i64,
    pub failed: i64,
    pub replacing: i64,
    pub skipped: i64,
    pub current: bool,
    pub last_error: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub id: i64,
    pub filename: String,
    pub destination: String,
    pub previous: Option<String>,
    pub state: String,
    pub last_error: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecoveredArchive {
    id: String,
    destination: String,
    created_at: String,
    items: i64,
}

fn modified(meta: &fs::Metadata) -> Result<String> {
    Ok(format!("{:?}", meta.modified().map_err(err)?))
}

// Enforce the same volume/root ownership as normal archive registration.
fn destination(w: &Workspace, conn: &Connection, path: &str, expected: &str) -> Result<PathBuf> {
    let root = canonical_root(Path::new(path))?;
    if volume::identify(&root)?.id != expected {
        return Err("Conecte o disco usado na recuperação para adotar os arquivos.".into());
    }
    let local = canonical_root(&w.root)?;
    if root.starts_with(&local) || local.starts_with(&root) {
        return Err("O acervo deve ficar fora da pasta do catálogo.".into());
    }
    let relative = volume::relative_path(&root)?;
    let mut stmt = conn
        .prepare("SELECT relative_path FROM source_roots WHERE volume_id=?1")
        .map_err(err)?;
    for other in stmt
        .query_map([expected], |r| r.get::<_, String>(0))
        .map_err(err)?
    {
        let other = PathBuf::from(other.map_err(err)?);
        if relative.starts_with(&other) || other.starts_with(&relative) {
            return Err("A pasta recuperada passou a conter uma fonte ou ficar dentro dela. Escolha um destino separado.".into());
        }
    }
    let known: Option<String> = conn
        .query_row(
            "SELECT relative_path FROM archive_volumes WHERE volume_id=?1",
            [expected],
            |r| r.get(0),
        )
        .optional()
        .map_err(err)?;
    if known.is_some_and(|known| Path::new(&known) != relative) {
        return Err("Este disco já tem outra pasta de acervo cadastrada. Para adotar a recuperação, use um disco sem outra pasta de acervo.".into());
    }
    Ok(root)
}

fn check(conn: &Connection, id: &str) -> Result<(String, String, String)> {
    let (revision, path, volume, recovery, state): (i64, String, String, String, String) = conn.query_row("SELECT revision,destination,volume_id,recovery_id,state FROM adoption_runs WHERE id=?1", [id], |r| Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?))).map_err(err)?;
    if !["ready", "running", "paused", "interrupted", "incomplete"].contains(&state.as_str()) {
        return Err("Prepare uma nova proposta de adoção para esta recuperação.".into());
    }
    if library_view::archive_revision(conn)? != revision {
        return Err(
            "As decisões ou os destinos mudaram. Prepare outra proposta antes de adotar.".into(),
        );
    }
    let unchanged: bool = conn.query_row("SELECT EXISTS(SELECT 1 FROM recovery_runs WHERE id=?1 AND state='completed' AND destination=?2 AND volume_id=?3) AND NOT EXISTS(SELECT 1 FROM adoption_items a LEFT JOIN recovery_items i ON i.run_id=?1 AND i.content_id=a.content_id LEFT JOIN archive_files f ON f.content_id=a.content_id WHERE a.run_id=?4 AND (i.id IS NULL OR i.state NOT IN('verified','reused') OR i.relative_path<>a.relative_path OR f.volume_id IS NOT a.old_volume_id OR f.relative_path IS NOT a.old_relative_path OR f.verified_at IS NOT a.old_verified_at))", params![recovery,path,volume,id], |r| r.get(0)).map_err(err)?;
    if !unchanged {
        return Err("A recuperação ou os locais do acervo mudaram. Prepare outra proposta.".into());
    }
    Ok((path, volume, recovery))
}

impl Workspace {
    pub fn recovered_archives(&self) -> Result<Vec<RecoveredArchive>> {
        let conn = self.open()?;
        let mut stmt=conn.prepare("SELECT r.id,r.destination,r.created_at,(SELECT COUNT(*) FROM recovery_items i WHERE i.run_id=r.id) FROM recovery_runs r WHERE r.state='completed' ORDER BY r.created_at DESC LIMIT 20").map_err(err)?;
        let rows = stmt
            .query_map([], |r| {
                Ok(RecoveredArchive {
                    id: r.get(0)?,
                    destination: r.get(1)?,
                    created_at: r.get(2)?,
                    items: r.get(3)?,
                })
            })
            .map_err(err)?;
        rows.collect::<std::result::Result<Vec<_>, _>>()
            .map_err(err)
    }
    pub fn adoption_items(&self, id: &str, after: i64) -> Result<Page<Item>> {
        let conn = self.open()?;
        let mut stmt = conn.prepare("SELECT i.id,COALESCE(c.original_name,'Mídia'),i.relative_path,CASE WHEN i.old_volume_id IS NOT NULL THEN COALESCE(v.name,'Disco anterior')||' / '||i.old_relative_path END,i.state,i.last_error FROM adoption_items i JOIN contents c ON c.id=i.content_id LEFT JOIN archive_volumes v ON v.id=i.old_volume_id WHERE i.run_id=?1 AND i.id>?2 ORDER BY i.id LIMIT 51").map_err(err)?;
        let rows = stmt
            .query_map(params![id, after], |r| {
                Ok(Item {
                    id: r.get(0)?,
                    filename: r.get(1)?,
                    destination: r.get(2)?,
                    previous: r.get(3)?,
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
    pub fn prepare_adoption(&self, recovery: &str, name: &str) -> Result<String> {
        let active = self.work_slot()?;
        if active.is_some() {
            return Err("Aguarde ou pause a tarefa em andamento.".into());
        }
        let name = name.trim();
        if name.is_empty() || name.chars().count() > 100 || name.chars().any(char::is_control) {
            return Err("Dê um nome ao disco do acervo, com até 100 caracteres.".into());
        }
        let mut conn = self.open()?;
        let tx = conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(err)?;
        let (path, volume, state): (String, String, String) = tx
            .query_row(
                "SELECT destination,volume_id,state FROM recovery_runs WHERE id=?1",
                [recovery],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .map_err(err)?;
        if state != "completed" {
            return Err("Conclua a recuperação e resolva suas pendências antes de adotar.".into());
        }
        destination(self, &tx, &path, &volume)?;
        let id = Uuid::new_v4().to_string();
        tx.execute("INSERT INTO adoption_runs(id,recovery_id,revision,destination,volume_id,name,state,created_at) VALUES(?1,?2,?3,?4,?5,?6,'ready',?7)", params![id,recovery,library_view::archive_revision(&tx)?,path,volume,name,now()]).map_err(err)?;
        tx.execute("INSERT INTO adoption_items(run_id,content_id,relative_path,old_volume_id,old_relative_path,old_verified_at) SELECT ?1,i.content_id,i.relative_path,f.volume_id,f.relative_path,f.verified_at FROM recovery_items i JOIN preservation p ON p.content_id=i.content_id AND p.value='preserve' LEFT JOIN archive_files f ON f.content_id=i.content_id WHERE i.run_id=?2 AND i.state IN('verified','reused')", params![id,recovery]).map_err(err)?;
        let count: i64 = tx
            .query_row(
                "SELECT COUNT(*) FROM adoption_items WHERE run_id=?1",
                [&id],
                |r| r.get(0),
            )
            .map_err(err)?;
        if count == 0 {
            return Err("Não há arquivos recuperados com decisão de preservar para adotar.".into());
        }
        tx.commit().map_err(err)?;
        Ok(id)
    }

    pub fn adoptions(&self, recovery: &str) -> Result<Vec<Run>> {
        let conn = self.open()?;
        let revision = library_view::archive_revision(&conn)?;
        let mut stmt = conn.prepare("SELECT a.id,a.destination,a.name,CASE WHEN a.state NOT IN('completed','running') AND a.revision<>?2 THEN 'stale' ELSE a.state END,COUNT(i.id),COALESCE(SUM(c.bytes),0),COALESCE(SUM(i.state='checked'),0),COALESCE(SUM(i.state='failed'),0),COALESCE(SUM(i.old_volume_id IS NOT NULL),0),(SELECT COUNT(*) FROM recovery_items r WHERE r.run_id=a.recovery_id)-COUNT(i.id),a.last_error,a.state='completed' AND NOT EXISTS(SELECT 1 FROM adoption_items x LEFT JOIN archive_files f ON f.content_id=x.content_id LEFT JOIN archive_volumes v ON v.id=f.volume_id WHERE x.run_id=a.id AND (f.content_id IS NULL OR v.path<>a.destination OR v.volume_id<>a.volume_id OR f.relative_path<>x.relative_path)) FROM adoption_runs a JOIN adoption_items i ON i.run_id=a.id JOIN contents c ON c.id=i.content_id WHERE a.recovery_id=?1 GROUP BY a.id ORDER BY a.created_at DESC,a.rowid DESC LIMIT 10").map_err(err)?;
        let rows = stmt
            .query_map(params![recovery, revision], |r| {
                Ok(Run {
                    id: r.get(0)?,
                    destination: r.get(1)?,
                    name: r.get(2)?,
                    state: r.get(3)?,
                    items: r.get(4)?,
                    bytes: r.get(5)?,
                    checked: r.get(6)?,
                    failed: r.get(7)?,
                    replacing: r.get(8)?,
                    skipped: r.get(9)?,
                    last_error: r.get(10)?,
                    current: r.get(11)?,
                })
            })
            .map_err(err)?;
        rows.collect::<std::result::Result<Vec<_>, _>>()
            .map_err(err)
    }

    pub fn start_adoption(&self, id: &str, approve: bool) -> Result<()> {
        let mut active = self.work_slot()?;
        if active.is_some() {
            return Err("Aguarde ou pause a tarefa em andamento.".into());
        }
        let mut conn = self.open()?;
        let tx = conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(err)?;
        let (path, volume, _) = check(&tx, id)?;
        destination(self, &tx, &path, &volume)?;
        let (state, approved): (String, Option<String>) = tx
            .query_row(
                "SELECT state,approved_at FROM adoption_runs WHERE id=?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(err)?;
        if state == "running" {
            return Err("A conferência já está em andamento.".into());
        }
        if approved.is_none() && !approve {
            return Err("Confira a proposta e aprove a adoção do novo acervo.".into());
        }
        tx.execute("UPDATE adoption_runs SET state='running',approved_at=COALESCE(approved_at,?2),last_error=NULL WHERE id=?1", params![id,now()]).map_err(err)?;
        // Restart the full conference: a paused receipt cannot prove today's bytes.
        tx.execute("UPDATE adoption_items SET state='pending',checked_bytes=NULL,checked_modified=NULL,last_error=NULL WHERE run_id=?1", [id]).map_err(err)?;
        tx.commit().map_err(err)?;
        notices::next_attempt(&conn, "adoption", id)?;
        *active = Some((id.into(), CancellationToken::default()));
        Ok(())
    }

    pub fn execute_adoption(&self, id: &str) {
        let cancel = self.active.lock().ok().and_then(|a| {
            a.as_ref()
                .filter(|(key, _)| key == id)
                .map(|(_, c)| c.clone())
        });
        let Some(cancel) = cancel else {
            return;
        };
        if let Err(error) = self.adoption_work(id, &cancel) {
            if let Ok(conn) = self.open() {
                let state = if cancel.is_cancelled() {
                    "paused"
                } else {
                    "incomplete"
                };
                let _ = conn.execute("UPDATE adoption_runs SET state=?2,last_error=?3 WHERE id=?1 AND state='running'", params![id,state,error]);
            }
        }
        if let Ok(mut active) = self.active.lock() {
            if active.as_ref().is_some_and(|(key, _)| key == id) {
                *active = None;
            }
        }
    }

    fn adoption_work(&self, id: &str, cancel: &CancellationToken) -> Result<()> {
        let mut conn = self.open()?;
        let (path, volume, _) = check(&conn, id)?;
        let root = destination(self, &conn, &path, &volume)?;
        let mut after = 0;
        loop {
            crate::resource::background_checkpoint(cancel)?;
            if cancel.is_cancelled() {
                return Err(
                    "Conferência pausada. Ao retomar, os arquivos serão conferidos novamente."
                        .into(),
                );
            }
            let next: Option<(i64,i64,String)> = conn.query_row("SELECT id,content_id,relative_path FROM adoption_items WHERE run_id=?1 AND id>?2 ORDER BY id LIMIT 1", params![id,after], |r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).optional().map_err(err)?;
            let Some((item, content, relative)) = next else {
                break;
            };
            after = item;
            let result = (|| -> Result<_> {
                destination(self, &conn, &path, &volume)?;
                let path = archive::safe_join(&root, &relative, false)?;
                let content = review::content(&conn, content)?;
                let verified = media_access::open_media(
                    path,
                    &content.sha256,
                    0,
                    "Recuperação".into(),
                    cancel,
                )?;
                let meta = verified.file.metadata().map_err(err)?;
                if meta.len() != content.bytes as u64 {
                    return Err("O tamanho recuperado não corresponde ao catálogo.".into());
                }
                Ok((meta.len(), modified(&meta)?))
            })();
            match result {
                Ok((bytes, modified)) => {
                    conn.execute("UPDATE adoption_items SET state='checked',checked_bytes=?2,checked_modified=?3,last_error=NULL WHERE id=?1",params![item,i64::try_from(bytes).map_err(err)?,modified]).map_err(err)?;
                }
                Err(error) => {
                    conn.execute(
                        "UPDATE adoption_items SET state='failed',last_error=?2 WHERE id=?1",
                        params![item, error],
                    )
                    .map_err(err)?;
                }
            }
        }
        if cancel.is_cancelled() {
            return Err("Conferência pausada.".into());
        }
        let failures: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM adoption_items WHERE run_id=?1 AND state<>'checked'",
                [id],
                |r| r.get(0),
            )
            .map_err(err)?;
        if failures > 0 {
            return Err(format!("{failures} arquivos não passaram na conferência. Nenhum local do acervo foi alterado. Confira os itens da recuperação e retome para tentar novamente."));
        }
        let tx = conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(err)?;
        check(&tx, id)?;
        destination(self, &tx, &path, &volume)?;
        let mut stmt = tx.prepare("SELECT relative_path,checked_bytes,checked_modified FROM adoption_items WHERE run_id=?1 ORDER BY id").map_err(err)?;
        let rows = stmt
            .query_map([id], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, i64>(1).and_then(|value| {
                        u64::try_from(value)
                            .map_err(|_| rusqlite::Error::IntegralValueOutOfRange(1, value))
                    })?,
                    r.get::<_, String>(2)?,
                ))
            })
            .map_err(err)?;
        for row in rows {
            let (relative, bytes, stamp) = row.map_err(err)?;
            if cancel.is_cancelled() {
                return Err("Conferência pausada.".into());
            }
            let path = archive::safe_join(&root, &relative, false)?;
            let meta = fs::metadata(path).map_err(err)?;
            if meta.len() != bytes || modified(&meta)? != stamp {
                return Err("Um arquivo mudou após a conferência. Retome para conferir novamente; o acervo anterior foi mantido.".into());
            }
        }
        drop(stmt);
        if cancel.is_cancelled() {
            return Err("Conferência pausada.".into());
        }
        let existing: Option<String> = tx
            .query_row(
                "SELECT id FROM archive_volumes WHERE volume_id=?1",
                [&volume],
                |r| r.get(0),
            )
            .optional()
            .map_err(err)?;
        let archive = existing.unwrap_or_else(|| Uuid::new_v4().to_string());
        let name: String = tx
            .query_row("SELECT name FROM adoption_runs WHERE id=?1", [id], |r| {
                r.get(0)
            })
            .map_err(err)?;
        tx.execute("INSERT INTO archive_volumes(id,name,path,volume_id,relative_path) VALUES(?1,?2,?3,?4,?5) ON CONFLICT(id) DO UPDATE SET path=excluded.path,name=excluded.name", params![archive,name,path,volume,volume::relative_path(&root)?.to_string_lossy()]).map_err(err)?;
        tx.execute("INSERT INTO archive_files(content_id,volume_id,relative_path,verified_at) SELECT content_id,?2,relative_path,?3 FROM adoption_items WHERE run_id=?1 ON CONFLICT(content_id) DO UPDATE SET volume_id=excluded.volume_id,relative_path=excluded.relative_path,verified_at=excluded.verified_at", params![id,archive,now()]).map_err(err)?;
        tx.execute("UPDATE archive_generation SET revision=revision+1", [])
            .map_err(err)?;
        tx.execute("UPDATE adoption_runs SET state='completed',completed_at=?2,last_error=NULL WHERE id=?1", params![id,now()]).map_err(err)?;
        tx.commit().map_err(err)
    }
}

#[tauri::command]
pub async fn prepare_global_adoption(
    recovery: String,
    name: String,
    state: tauri::State<'_, Shared>,
) -> Result<String> {
    let w = state.inner().clone();
    blocking(move || w.prepare_adoption(&recovery, &name)).await
}
#[tauri::command]
pub async fn list_global_adoptions(
    recovery: String,
    state: tauri::State<'_, Shared>,
) -> Result<Vec<Run>> {
    let w = state.inner().clone();
    blocking(move || w.adoptions(&recovery)).await
}
#[tauri::command]
pub async fn global_adoption_items(
    id: String,
    after: i64,
    state: tauri::State<'_, Shared>,
) -> Result<Page<Item>> {
    let w = state.inner().clone();
    blocking(move || w.adoption_items(&id, after)).await
}
#[tauri::command]
pub async fn global_recovered_archives(
    state: tauri::State<'_, Shared>,
) -> Result<Vec<RecoveredArchive>> {
    let w = state.inner().clone();
    blocking(move || w.recovered_archives()).await
}
#[tauri::command]
pub async fn start_global_adoption(
    id: String,
    approve: bool,
    state: tauri::State<'_, Shared>,
) -> Result<()> {
    let w = state.inner().clone();
    blocking(move || {
        w.start_adoption(&id, approve)?;
        tauri::async_runtime::spawn_blocking(move || w.execute_adoption(&id));
        Ok(())
    })
    .await
}
