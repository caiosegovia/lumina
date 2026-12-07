//! Dated evidence for manual cleanup. No deletion command or deletion script.
//! Every eligible occurrence is hashed; primary and cloud proofs are separate.
use super::drive_auth::{Http, Session};
use super::library_view::archive_revision;
use super::*;
use std::io::{BufWriter, Write};

pub(super) const SCHEMA:&str="
CREATE TABLE cleanup_runs(id TEXT PRIMARY KEY,source_id TEXT NOT NULL REFERENCES source_roots(id),inventory_id TEXT,revision INTEGER NOT NULL,account_id TEXT,root TEXT NOT NULL,volume_id TEXT NOT NULL,state TEXT NOT NULL,created_at TEXT NOT NULL,checked_at TEXT,last_error TEXT);
CREATE TABLE cleanup_entries(id INTEGER PRIMARY KEY,run_id TEXT NOT NULL REFERENCES cleanup_runs(id),path TEXT NOT NULL,relative_path TEXT NOT NULL,kind TEXT NOT NULL,state TEXT NOT NULL DEFAULT 'pending',content_id INTEGER REFERENCES contents(id),bytes INTEGER NOT NULL DEFAULT 0,modified_at TEXT,checked_at TEXT,last_error TEXT,UNIQUE(run_id,relative_path));
CREATE INDEX idx_cleanup_work ON cleanup_entries(run_id,state,kind,id);
CREATE INDEX idx_cleanup_content ON cleanup_entries(run_id,content_id,state);
CREATE INDEX idx_cleanup_page ON cleanup_entries(run_id,id);
CREATE TABLE cleanup_proofs(run_id TEXT NOT NULL REFERENCES cleanup_runs(id),content_id INTEGER NOT NULL REFERENCES contents(id),state TEXT NOT NULL,primary_path TEXT,remote_id TEXT,remote_version TEXT,checked_at TEXT NOT NULL,last_error TEXT,PRIMARY KEY(run_id,content_id));
";
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub id: String,
    pub source_id: String,
    pub source_name: String,
    pub scope: String,
    pub state: String,
    pub created_at: String,
    pub checked_at: Option<String>,
    pub inventory_id: Option<String>,
    pub inventory_state: Option<String>,
    pub files: i64,
    pub processed: i64,
    pub eligible: i64,
    pub retired_eligible: i64,
    pub verified: i64,
    pub physical_pending: i64,
    pub cloud_pending: i64,
    pub decision_pending: i64,
    pub not_included: i64,
    pub changed: i64,
    pub unknown: i64,
    pub other: i64,
    pub errors: i64,
    pub missing: i64,
    pub eligible_bytes: i64,
    pub stale: bool,
    pub last_error: Option<String>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub id: i64,
    pub filename: String,
    pub path: String,
    pub state: String,
    pub bytes: i64,
    pub sha256: Option<String>,
    pub primary_path: Option<String>,
    pub remote_id: Option<String>,
    pub remote_version: Option<String>,
    pub checked_at: Option<String>,
    pub last_error: Option<String>,
    pub replacement_sha256: Option<String>,
    pub replacement_filename: Option<String>,
    pub approval_id: Option<i64>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Export {
    pub path: String,
    pub rows: i64,
}
struct Scope {
    source: String,
    root: String,
    volume: String,
    inventory: Option<String>,
    revision: i64,
    account: Option<String>,
}
struct Proof {
    state: String,
    primary: Option<String>,
    remote: Option<String>,
    version: Option<String>,
    error: Option<String>,
}
struct Release<'a> {
    workspace: &'a Workspace,
    id: String,
}
impl Drop for Release<'_> {
    fn drop(&mut self) {
        if let Ok(mut active) = self.workspace.active.lock() {
            if active.as_ref().is_some_and(|(id, _)| id == &self.id) {
                *active = None;
            }
        }
    }
}
fn account(w: &Workspace) -> Result<Option<String>> {
    Ok(w.read_drive_secret::<Session>("drive-session.dpapi")?
        .filter(|s| !s.invalidated)
        .map(|s| s.account.id))
}
fn latest(conn: &Connection, source: &str) -> Result<Option<String>> {
    conn.query_row(
        "SELECT id FROM inventory_runs WHERE source_id=?1 ORDER BY rowid DESC LIMIT 1",
        [source],
        |r| r.get(0),
    )
    .optional()
    .map_err(err)
}
fn scope(conn: &Connection, id: &str) -> Result<Scope> {
    conn.query_row("SELECT source_id,root,volume_id,inventory_id,revision,account_id FROM cleanup_runs WHERE id=?1",[id],|r|Ok(Scope{source:r.get(0)?,root:r.get(1)?,volume:r.get(2)?,inventory:r.get(3)?,revision:r.get(4)?,account:r.get(5)?})).map_err(err)
}
fn connected(scope: &Scope) -> Result<PathBuf> {
    let root = canonical_root(Path::new(&scope.root))?;
    if volume::identify(&root)?.id != scope.volume {
        return Err("A unidade conectada não corresponde à fonte desta conferência.".into());
    }
    Ok(root)
}
fn freshness(w: &Workspace, conn: &Connection, scope: &Scope) -> Result<Option<String>> {
    let identity: (String, String) = conn
        .query_row(
            "SELECT path,volume_id FROM source_roots WHERE id=?1",
            [&scope.source],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map_err(err)?;
    if identity != (scope.root.clone(), scope.volume.clone()) {
        return Ok(Some(
            "O cadastro da fonte mudou. Faça uma nova conferência.".into(),
        ));
    }
    if archive_revision(conn)? != scope.revision {
        return Ok(Some(
            "As escolhas de preservação mudaram. Faça uma nova conferência.".into(),
        ));
    }
    if latest(conn, &scope.source)? != scope.inventory {
        return Ok(Some(
            "A fonte recebeu outra análise. Faça uma nova conferência.".into(),
        ));
    }
    if account(w)? != scope.account {
        return Ok(Some(
            "A conexão com a conta Google mudou. Faça uma nova conferência.".into(),
        ));
    }
    if connected(scope).is_err() {
        return Ok(Some("Conecte a fonte correspondente para consultar os itens conferidos para exclusão manual.".into()));
    }
    Ok(None)
}
fn reset(conn: &mut Connection, id: &str, root: &str) -> Result<()> {
    let tx = conn.transaction().map_err(err)?;
    tx.execute("DELETE FROM cleanup_entries WHERE run_id=?1", [id])
        .map_err(err)?;
    tx.execute("DELETE FROM cleanup_proofs WHERE run_id=?1", [id])
        .map_err(err)?;
    tx.execute(
        "INSERT INTO cleanup_entries(run_id,path,relative_path,kind)VALUES(?1,?2,'','directory')",
        params![id, root],
    )
    .map_err(err)?;
    tx.execute(
        "UPDATE cleanup_runs SET state='running',checked_at=NULL,last_error=NULL WHERE id=?1",
        [id],
    )
    .map_err(err)?;
    tx.commit().map_err(err)
}
fn state_for(entry: &str, report: &Report) -> String {
    if ["eligible", "retired_eligible"].contains(&entry)
        && (report.state != "completed" || report.stale)
    {
        if report.stale {
            "stale"
        } else {
            "awaiting_completion"
        }
    } else {
        entry
    }
    .to_owned()
}
impl Workspace {
    pub fn create_cleanup(&self, source: &str) -> Result<String> {
        let mut active = self.work_slot()?;
        if active.is_some() {
            return Err("Aguarde ou pause a tarefa em andamento antes de conferir a fonte.".into());
        }
        let mut conn = self.open()?;
        let (path, volume): (String, String) = conn
            .query_row(
                "SELECT path,volume_id FROM source_roots WHERE id=?1",
                [source],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(err)?;
        let snapshot = Scope {
            source: source.to_owned(),
            root: path,
            volume,
            inventory: latest(&conn, source)?,
            revision: archive_revision(&conn)?,
            account: account(self)?,
        };
        let root = connected(&snapshot)?;
        let id = Uuid::new_v4().to_string();
        conn.execute("INSERT INTO cleanup_runs(id,source_id,inventory_id,revision,account_id,root,volume_id,state,created_at)VALUES(?1,?2,?3,?4,?5,?6,?7,'running',?8)",params![id,source,snapshot.inventory,snapshot.revision,snapshot.account,root.to_string_lossy(),snapshot.volume,now()]).map_err(err)?;
        reset(&mut conn, &id, &root.to_string_lossy())?;
        *active = Some((id.clone(), CancellationToken::default()));
        Ok(id)
    }
    pub fn resume_cleanup(&self, id: &str) -> Result<()> {
        let mut active = self.work_slot()?;
        if active.is_some() {
            return Err("Aguarde ou pause a tarefa em andamento.".into());
        }
        let mut conn = self.open()?;
        let state: String = conn
            .query_row("SELECT state FROM cleanup_runs WHERE id=?1", [id], |r| {
                r.get(0)
            })
            .map_err(err)?;
        if !["paused", "interrupted", "incomplete"].contains(&state.as_str()) {
            return Err("Faça uma nova conferência desta fonte.".into());
        }
        let scope = scope(&conn, id)?;
        if let Some(reason) = freshness(self, &conn, &scope)? {
            return Err(reason);
        }
        // Evidence before a pause may be old. Recheck the whole scope instead
        // of presenting earlier partial results as fresh deletion evidence.
        reset(&mut conn, id, &scope.root)?;
        notices::next_attempt(&conn, "cleanup", id)?;
        *active = Some((id.to_owned(), CancellationToken::default()));
        Ok(())
    }
    pub fn execute_cleanup(&self, id: &str) {
        let cancel = self.active.lock().ok().and_then(|a| {
            a.as_ref()
                .filter(|(known, _)| known == id)
                .map(|(_, token)| token.clone())
        });
        let Some(cancel) = cancel else { return };
        let _release = Release {
            workspace: self,
            id: id.to_owned(),
        };
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            self.cleanup_work(id, &cancel, &Http::new()?)
        }))
        .unwrap_or_else(|_| {
            Err(
                "A conferência foi interrompida. Retome para conferir novamente os arquivos."
                    .into(),
            )
        });
        if let Err(error) = result {
            if let Ok(conn) = self.open() {
                let _ = conn.execute(
                    "UPDATE cleanup_runs SET state='incomplete',last_error=?2 WHERE id=?1",
                    params![id, error],
                );
            }
        }
    }
    pub(super) fn cleanup_work(
        &self,
        id: &str,
        cancel: &CancellationToken,
        http: &Http,
    ) -> Result<()> {
        let mut conn = self.open()?;
        let snapshot = scope(&conn, id)?;
        loop {
            let _ = crate::resource::background_checkpoint(cancel);
            if cancel.is_cancelled() {
                conn.execute("UPDATE cleanup_runs SET state='paused' WHERE id=?1", [id])
                    .map_err(err)?;
                return Ok(());
            }
            if let Some(reason) = freshness(self, &conn, &snapshot)? {
                conn.execute(
                    "UPDATE cleanup_runs SET state='stale',last_error=?2 WHERE id=?1",
                    params![id, reason],
                )
                .map_err(err)?;
                return Ok(());
            }
            let root = connected(&snapshot)?;
            let task:Option<(i64,String,String)>=conn.query_row("SELECT id,path,kind FROM cleanup_entries WHERE run_id=?1 AND state='pending' ORDER BY kind DESC,id DESC LIMIT 1",[id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).optional().map_err(err)?;
            let Some((entry, path, kind)) = task else {
                conn.execute(
                    "UPDATE cleanup_runs SET state='completed',checked_at=?2 WHERE id=?1",
                    params![id, now()],
                )
                .map_err(err)?;
                return Ok(());
            };
            let path = PathBuf::from(path);
            let result = if kind == "directory" {
                self.cleanup_directory(&mut conn, id, &root, &path, cancel)
            } else {
                self.cleanup_file(&conn, id, entry, &snapshot, &root, &path, cancel, http)
            };
            if cancel.is_cancelled() {
                continue;
            }
            match result {
                Ok(()) => {
                    if kind == "directory" {
                        conn.execute(
                            "UPDATE cleanup_entries SET state='done' WHERE id=?1",
                            [entry],
                        )
                        .map_err(err)?;
                    }
                }
                Err(error) => {
                    conn.execute("UPDATE cleanup_entries SET state='error',last_error=?2,checked_at=?3 WHERE id=?1",params![entry,error,now()]).map_err(err)?;
                }
            }
        }
    }
    fn cleanup_directory(
        &self,
        conn: &mut Connection,
        id: &str,
        root: &Path,
        path: &Path,
        cancel: &CancellationToken,
    ) -> Result<()> {
        if !canonical_root(path)?.starts_with(root) {
            return Err("A pasta saiu do escopo desta fonte.".into());
        }
        let mut tx = conn.transaction().map_err(err)?;
        let mut batch = 0;
        for entry in fs::read_dir(path).map_err(err)? {
            if cancel.is_cancelled() {
                return Ok(());
            }
            let entry = entry.map_err(err)?;
            let path = entry.path();
            let meta = fs::symlink_metadata(&path).map_err(err)?;
            let extension = path
                .extension()
                .and_then(|s| s.to_str())
                .unwrap_or_default()
                .to_ascii_lowercase();
            let (kind, state, message) = if is_link(&meta) {
                ("link", "unhandled", Some("Link ou junção não percorrido."))
            } else if meta.is_dir() {
                ("directory", "pending", None)
            } else if meta.is_file() && crate::pipeline::MEDIA.contains(&extension.as_str()) {
                ("media", "pending", None)
            } else {
                ("other","unhandled",Some("Arquivo fora da análise de fotos e vídeos; não classificado para exclusão."))
            };
            let relative = path.strip_prefix(root).map_err(err)?.to_string_lossy();
            tx.execute("INSERT OR IGNORE INTO cleanup_entries(run_id,path,relative_path,kind,state,bytes,last_error)VALUES(?1,?2,?3,?4,?5,?6,?7)",params![id,path.to_string_lossy(),relative,kind,state,i64::try_from(meta.len()).map_err(err)?,message]).map_err(err)?;
            batch += 1;
            if batch == 64 {
                tx.commit().map_err(err)?;
                tx = conn.transaction().map_err(err)?;
                batch = 0;
            }
        }
        tx.commit().map_err(err)
    }
    #[allow(clippy::too_many_arguments)]
    fn cleanup_file(
        &self,
        conn: &Connection,
        run: &str,
        entry: i64,
        snapshot: &Scope,
        root: &Path,
        path: &Path,
        cancel: &CancellationToken,
        http: &Http,
    ) -> Result<()> {
        let parent = canonical_root(path.parent().ok_or("Arquivo sem pasta.")?)?;
        let meta = fs::symlink_metadata(path).map_err(err)?;
        if !parent.starts_with(root) || is_link(&meta) || !meta.is_file() {
            return Err("O arquivo saiu do escopo ou virou um link. Atualize a análise.".into());
        }
        let relative = path.strip_prefix(root).map_err(err)?.to_string_lossy();
        let known:Option<i64>=conn.query_row("SELECT content_id FROM source_files WHERE source_id=?1 AND relative_path=?2 AND state='observed'",params![snapshot.source,relative],|r|r.get(0)).optional().map_err(err)?;
        let Some(content_id) = known else {
            conn.execute("UPDATE cleanup_entries SET state='unknown',last_error='Arquivo novo ou ainda não confirmado no inventário. Atualize a análise.',checked_at=?2 WHERE id=?1",params![entry,now()]).map_err(err)?;
            return Ok(());
        };
        let content = review::content(conn, content_id)?;
        let source = match media_access::open_media(
            path.to_path_buf(),
            &content.sha256,
            entry,
            "Fonte em conferência".into(),
            cancel,
        ) {
            Ok(source) => source,
            Err(error) => {
                conn.execute("UPDATE cleanup_entries SET content_id=?2,state='source_changed',last_error=?3,checked_at=?4 WHERE id=?1",params![entry,content_id,error,now()]).map_err(err)?;
                return Ok(());
            }
        };
        let modified = chrono::DateTime::<Utc>::from(
            source
                .file
                .metadata()
                .map_err(err)?
                .modified()
                .map_err(err)?,
        )
        .to_rfc3339();
        let mut state = match content.decision.as_str() {
            "preserve" => "eligible",
            "exclude" => "not_included",
            _ => "decision_pending",
        }
        .to_owned();
        let mut error = None;
        let retirement = if content.decision == "exclude" {
            retirements::get(conn, content_id)?
        } else {
            None
        };
        let mut protected_id = content_id;
        if let Some(r) = retirement.as_ref() {
            conn.execute(
                "UPDATE cleanup_entries SET replacement_id=?2,approval_id=?3 WHERE id=?1",
                params![entry, r.preferred, r.event],
            )
            .map_err(err)?;
            if retirements::valid(conn, r)? {
                state = "eligible".into();
                protected_id = r.preferred;
            } else {
                state = "retirement_pending".into();
                error=Some("A substituição aprovada precisa de revisão: confira vínculo, metadados e preservação da versão indicada.".into());
            }
        }
        if state == "eligible" {
            let existing: Option<(String, Option<String>)> = conn
                .query_row(
                    "SELECT state,last_error FROM cleanup_proofs WHERE run_id=?1 AND content_id=?2",
                    params![run, protected_id],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()
                .map_err(err)?;
            if let Some((proof_state, message)) = existing {
                state = proof_state;
                error = message;
            } else {
                let protected = review::content(conn, protected_id)?;
                let proof = self.cleanup_proof(conn, snapshot, &protected, cancel, http);
                state = proof.state.clone();
                error = proof.error.clone();
                conn.execute("INSERT INTO cleanup_proofs(run_id,content_id,state,primary_path,remote_id,remote_version,checked_at,last_error)VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",params![run,protected_id,state,proof.primary,proof.remote,proof.version,now(),error]).map_err(err)?;
            }
            if retirement.is_some() {
                state = format!("retired_{state}");
            }
        }
        conn.execute("UPDATE cleanup_entries SET content_id=?2,bytes=?3,modified_at=?4,state=?5,last_error=?6,checked_at=?7 WHERE id=?1",params![entry,content_id,content.bytes,modified,state,error,now()]).map_err(err)?;
        let _stable_source = source.file;
        Ok(())
    }
    fn cleanup_proof(
        &self,
        conn: &Connection,
        snapshot: &Scope,
        content: &Content,
        cancel: &CancellationToken,
        http: &Http,
    ) -> Proof {
        let mut proof = Proof {
            state: "physical_pending".into(),
            primary: None,
            remote: None,
            version: None,
            error: None,
        };
        let result = (|| -> Result<()> {
            let (path, name) = archive::archive_media(conn, content.id)?
                .ok_or("Falta uma cópia física registrada no acervo.")?;
            let primary = media_access::open_media(path.clone(), &content.sha256, 0, name, cancel)?;
            proof.primary = Some(path.to_string_lossy().into());
            proof.state = "cloud_pending".into();
            let account = snapshot.account.as_deref().ok_or(
                "Conecte a conta Google e faça outra conferência para confirmar a cópia remota.",
            )?;
            let (id,path): (String,String)=conn.query_row("SELECT remote_id,remote_path FROM drive_files WHERE account_id=?1 AND content_id=?2 AND verified_at IS NOT NULL",params![account,content.id],|r|Ok((r.get(0)?,r.get(1)?))).optional().map_err(err)?.ok_or("Falta uma cópia remota conferida deste conteúdo no Drive.")?;
            proof.remote = Some(id.clone());
            let normalized = drive_transfer::normalized_path(&path)?;
            let (folder, name) = normalized
                .rsplit_once('/')
                .unwrap_or(("", normalized.as_str()));
            let parent: String = conn
                .query_row(
                    "SELECT remote_id FROM drive_folders WHERE account_id=?1 AND path=?2",
                    params![account, folder],
                    |r| r.get(0),
                )
                .map_err(err)?;
            let remote = self
                .remote(http, account, &id)?
                .ok_or("A cópia remota não está disponível no Drive.")?;
            let catalog: String = conn
                .query_row("SELECT id FROM catalog_identity", [], |r| r.get(0))
                .map_err(err)?;
            self.verify_remote(
                http, account, content.id, content, &remote, &parent, name, &catalog, cancel,
            )?;
            proof.version = remote.version;
            proof.state = "eligible".into();
            let _stable_primary = primary.file;
            Ok(())
        })();
        if let Err(error) = result {
            proof.error = Some(error);
        }
        proof
    }
    pub fn cleanup_reports(&self, source: &str) -> Result<Vec<Report>> {
        let conn = self.open()?;
        let mut stmt = conn
            .prepare("SELECT id FROM cleanup_runs WHERE source_id=?1 ORDER BY rowid DESC LIMIT 10")
            .map_err(err)?;
        let ids = stmt
            .query_map([source], |r| r.get::<_, String>(0))
            .map_err(err)?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(err)?;
        ids.into_iter()
            .map(|id| self.cleanup_report(&conn, &id))
            .collect()
    }
    fn cleanup_report(&self, conn: &Connection, id: &str) -> Result<Report> {
        let snapshot = scope(conn, id)?;
        let (source_name,state,created_at,checked_at,last_error):(String,String,String,Option<String>,Option<String>)=conn.query_row("SELECT s.name,r.state,r.created_at,r.checked_at,r.last_error FROM cleanup_runs r JOIN source_roots s ON s.id=r.source_id WHERE r.id=?1",[id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?))).map_err(err)?;
        let reason = freshness(self, conn, &snapshot)?;
        let stale = reason.is_some() || state == "stale";
        let count = |condition: &str| -> Result<i64> {
            conn.query_row(
                &format!("SELECT COUNT(*) FROM cleanup_entries WHERE run_id=?1 AND ({condition})"),
                [id],
                |r| r.get(0),
            )
            .map_err(err)
        };
        let verified = count("state='eligible'")?;
        let retired_verified = count("state='retired_eligible'")?;
        let complete = state == "completed" && !stale;
        let inventory_state = snapshot
            .inventory
            .as_ref()
            .map(|id| {
                conn.query_row("SELECT state FROM inventory_runs WHERE id=?1", [id], |r| {
                    r.get(0)
                })
                .optional()
                .map_err(err)
            })
            .transpose()?
            .flatten();
        let missing=conn.query_row("SELECT COUNT(*) FROM source_files f WHERE f.source_id=?1 AND f.state='observed' AND NOT EXISTS(SELECT 1 FROM cleanup_entries e WHERE e.run_id=?2 AND e.relative_path=f.relative_path)",params![snapshot.source,id],|r|r.get(0)).map_err(err)?;
        let eligible_bytes = if complete {
            conn.query_row("SELECT COALESCE(SUM(bytes),0) FROM cleanup_entries WHERE run_id=?1 AND state IN('eligible','retired_eligible')",[id],|r|r.get(0)).map_err(err)?
        } else {
            0
        };
        Ok(Report {
            id: id.to_owned(),
            source_id: snapshot.source,
            source_name,
            scope: snapshot.root,
            state: if stale { "stale".into() } else { state },
            created_at,
            checked_at,
            inventory_id: snapshot.inventory,
            inventory_state,
            files: count("kind<>'directory'")?,
            processed: count("kind<>'directory' AND state<>'pending'")?,
            eligible: if complete { verified } else { 0 },
            retired_eligible: if complete { retired_verified } else { 0 },
            verified,
            physical_pending: count("state IN('physical_pending','retired_physical_pending')")?,
            cloud_pending: count("state IN('cloud_pending','retired_cloud_pending')")?,
            decision_pending: count("state IN('decision_pending','retirement_pending')")?,
            not_included: count("state='not_included'")?,
            changed: count("state='source_changed'")?,
            unknown: count("state='unknown'")?,
            other: count("kind='other'")?,
            errors: count("state='error' OR kind='link'")?,
            missing,
            eligible_bytes,
            stale,
            last_error: reason.or(last_error),
        })
    }
    pub fn cleanup_entries(&self, id: &str, after: i64) -> Result<Page<Entry>> {
        let conn = self.open()?;
        let report = self.cleanup_report(&conn, id)?;
        let mut stmt=conn.prepare("SELECT e.id,e.path,e.state,e.bytes,c.sha256,p.primary_path,p.remote_id,p.remote_version,e.checked_at,e.last_error,replacement.sha256,replacement.original_name,e.approval_id FROM cleanup_entries e LEFT JOIN contents c ON c.id=e.content_id LEFT JOIN cleanup_proofs p ON p.run_id=e.run_id AND p.content_id=COALESCE(e.replacement_id,e.content_id) LEFT JOIN contents replacement ON replacement.id=e.replacement_id WHERE e.run_id=?1 AND e.id>?2 AND (e.kind<>'directory' OR e.state='error') ORDER BY e.id LIMIT 51").map_err(err)?;
        let rows = stmt
            .query_map(params![id, after], |r| {
                Ok(Entry {
                    id: r.get(0)?,
                    filename: Path::new(&r.get::<_, String>(1)?)
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into(),
                    path: r.get(1)?,
                    state: state_for(&r.get::<_, String>(2)?, &report),
                    bytes: r.get(3)?,
                    sha256: r.get(4)?,
                    primary_path: r.get(5)?,
                    remote_id: r.get(6)?,
                    remote_version: r.get(7)?,
                    checked_at: r.get(8)?,
                    last_error: r.get(9)?,
                    replacement_sha256: r.get(10)?,
                    replacement_filename: r.get(11)?,
                    approval_id: r.get(12)?,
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
    pub fn reveal_cleanup_entry(&self, id: &str, entry: i64) -> Result<()> {
        let conn = self.open()?;
        let snapshot = scope(&conn, id)?;
        let root = connected(&snapshot)?;
        let path: String = conn
            .query_row(
                "SELECT path FROM cleanup_entries WHERE run_id=?1 AND id=?2",
                params![id, entry],
                |r| r.get(0),
            )
            .map_err(err)?;
        let path = PathBuf::from(path);
        if !canonical_root(path.parent().ok_or("Arquivo sem pasta.")?)?.starts_with(&root)
            || is_link(&fs::symlink_metadata(&path).map_err(err)?)
        {
            return Err("O caminho mudou ou saiu do escopo desta fonte.".into());
        }
        #[cfg(windows)]
        return crate::reveal_path_native(&path);
        #[cfg(not(windows))]
        Err("Abrir a localização requer Windows.".into())
    }
    pub fn export_cleanup(&self, id: &str, destination: &str) -> Result<Export> {
        let mut active = self.work_slot()?;
        if active.is_some() {
            return Err(
                "Aguarde ou pause a tarefa em andamento antes de exportar a conferência.".into(),
            );
        }
        let task = Uuid::new_v4().to_string();
        let cancel = CancellationToken::default();
        *active = Some((task.clone(), cancel.clone()));
        drop(active);
        let _release = Release {
            workspace: self,
            id: task,
        };
        let conn = self.open()?;
        let report = self.cleanup_report(&conn, id)?;
        if report.state != "completed" || report.stale {
            return Err("Conclua uma conferência atualizada antes de exportar o roteiro.".into());
        }
        self.cleanup_export_preflight(&conn, id, &cancel)?;
        let root = canonical_root(Path::new(destination))?;
        let local = canonical_root(&self.root)?;
        if root.starts_with(&local) || local.starts_with(&root) {
            return Err(
                "Exporte para uma pasta separada do catálogo, das fontes e do acervo.".into(),
            );
        }
        let volume = volume::identify(&root)?.id;
        let relative = volume::relative_path(&root)?;
        let mut stmt=conn.prepare("SELECT relative_path FROM source_roots WHERE volume_id=?1 UNION ALL SELECT relative_path FROM archive_volumes WHERE volume_id=?1").map_err(err)?;
        for path in stmt
            .query_map([volume], |r| r.get::<_, String>(0))
            .map_err(err)?
        {
            let path = PathBuf::from(path.map_err(err)?);
            if relative.starts_with(&path) || path.starts_with(&relative) {
                return Err(
                    "O relatório precisa ficar fora das fontes e do acervo principal.".into(),
                );
            }
        }
        let folder = root.join(format!("lumina-conferencia-{}", Uuid::new_v4()));
        fs::create_dir(&folder).map_err(err)?;
        let mut csv = BufWriter::new(
            FileOptions::new()
                .write(true)
                .create_new(true)
                .open(folder.join("roteiro.csv"))
                .map_err(err)?,
        );
        csv.write_all(b"\xef\xbb\xbf").map_err(err)?;
        writeln!(csv,"estado;caminho;bytes;sha256;copia_fisica;arquivo_drive;versao_drive;conferido_em;pendencia;sha256_substituta;nome_substituta;aprovacao").map_err(err)?;
        let mut json = BufWriter::new(
            FileOptions::new()
                .write(true)
                .create_new(true)
                .open(folder.join("roteiro.ndjson"))
                .map_err(err)?,
        );
        serde_json::to_writer(
            &mut json,
            &serde_json::json!({"type":"report","format":2,"report":report}),
        )
        .map_err(err)?;
        writeln!(json).map_err(err)?;
        let mut cursor = 0;
        let mut rows = 0;
        loop {
            if cancel.is_cancelled() {
                return Err(
                    "Exportação interrompida. Gere outro pacote para obter um relatório completo."
                        .into(),
                );
            }
            let page = self.cleanup_entries(id, cursor)?;
            for entry in page.items {
                let fields = [
                    entry_label(&entry.state).to_owned(),
                    entry.path.clone(),
                    entry.bytes.to_string(),
                    entry.sha256.clone().unwrap_or_default(),
                    entry.primary_path.clone().unwrap_or_default(),
                    entry.remote_id.clone().unwrap_or_default(),
                    entry.remote_version.clone().unwrap_or_default(),
                    entry.checked_at.clone().unwrap_or_default(),
                    entry.last_error.clone().unwrap_or_default(),
                    entry.replacement_sha256.clone().unwrap_or_default(),
                    entry.replacement_filename.clone().unwrap_or_default(),
                    entry
                        .approval_id
                        .map(|id| id.to_string())
                        .unwrap_or_default(),
                ];
                writeln!(
                    csv,
                    "{}",
                    fields
                        .iter()
                        .map(|s| csv_cell(s))
                        .collect::<Vec<_>>()
                        .join(";")
                )
                .map_err(err)?;
                serde_json::to_writer(
                    &mut json,
                    &serde_json::json!({"type":"entry","entry":entry}),
                )
                .map_err(err)?;
                writeln!(json).map_err(err)?;
                rows += 1;
            }
            if let Some(next) = page.next {
                cursor = next;
            } else {
                break;
            }
        }
        self.cleanup_export_preflight(&conn, id, &cancel)?;
        let current = self.cleanup_report(&conn, id)?;
        if current.stale || current.state != "completed" {
            return Err("A conferência mudou durante a exportação. Gere outra conferência antes de usar o roteiro.".into());
        }
        csv.flush().map_err(err)?;
        csv.get_ref().sync_all().map_err(err)?;
        json.flush().map_err(err)?;
        json.get_ref().sync_all().map_err(err)?;
        let mut readme = FileOptions::new()
            .write(true)
            .create_new(true)
            .open(folder.join("LEIA-ME.txt"))
            .map_err(err)?;
        write!(readme,"LUMINA — ROTEIRO PARA EXCLUSÃO MANUAL\nFonte: {}\nEscopo: {}\nConferência concluída: {}\n\nEste pacote completo contém roteiro.csv e roteiro.ndjson. Os arquivos refletem a conferência indicada; não acompanham alterações posteriores. Faça outra conferência se a fonte ou suas cópias mudarem.\n\nO estado eligible registra confirmação dos bytes da fonte, da cópia física e da cópia remota naquela conferência. not_included registra uma escolha de não centralizar, sem comprovar proteção. Os demais estados têm pendências. Não há comando de exclusão neste pacote.\n\nO alcance é a pasta informada, não o disco inteiro. Arquivos fora da análise, links, locais ausentes e pastas não percorridas permanecem nas pendências do resumo. Nenhum arquivo da fonte foi excluído ou alterado pelo Lumina.\n",current.source_name,current.scope,current.checked_at.as_deref().unwrap_or_default()).map_err(err)?;
        write!(readme,"\nO CSV usa nomes de estados em português; eligible corresponde a 'Conferido para exclusão manual' e not_included a 'Você escolheu não incluir; sem comprovação de proteção'. O NDJSON mantém os identificadores dos estados.\n\nRESUMO DA PASTA CONFERIDA\nArquivos encontrados: {}\nConferidos para exclusão manual: {} ({} bytes nesta fonte)\nFalta cópia física: {}\nFalta cópia no Drive: {}\nFalta decisão: {}\nEscolhidos para não incluir: {}\nAlterados na fonte: {}\nNovos ou sem análise: {}\nFora dos formatos de mídia: {}\nFalhas ou links não percorridos: {}\nCaminhos do inventário não encontrados: {}\n",current.files,current.eligible+current.retired_eligible,current.eligible_bytes,current.physical_pending,current.cloud_pending,current.decision_pending,current.not_included,current.changed,current.unknown,current.other,current.errors,current.missing).map_err(err)?;
        write!(readme,"\nVERSÕES DISPENSADAS POR APROVAÇÃO\n{} ocorrência(s) com estado retired_eligible. Este estado não afirma igualdade dos bytes. Ele registra uma substituição explicitamente aprovada, com vínculo ainda válido, fonte conferida por seu próprio SHA-256 e cópias física/remota da substituta conferidas por outro SHA-256. O CSV e o NDJSON identificam o arquivo substituto, seu hash e o evento de aprovação. A decisão e a exclusão manual continuam sob responsabilidade do usuário. Falta de proteção, mudança dos arquivos, desfazer ou reconsiderar a escolha exigem outra conferência.\n",current.retired_eligible).map_err(err)?;
        readme.sync_all().map_err(err)?;
        Ok(Export {
            path: folder.to_string_lossy().into(),
            rows,
        })
    }
    fn cleanup_export_preflight(
        &self,
        conn: &Connection,
        id: &str,
        cancel: &CancellationToken,
    ) -> Result<()> {
        let snapshot = scope(conn, id)?;
        let root = connected(&snapshot)?;
        let mut stmt=conn.prepare("SELECT path,bytes,modified_at FROM cleanup_entries WHERE run_id=?1 AND state IN('eligible','retired_eligible')").map_err(err)?;
        let mut rows = stmt.query([id]).map_err(err)?;
        while let Some(row) = rows.next().map_err(err)? {
            if cancel.is_cancelled() {
                return Err("Exportação pausada antes de concluir o pacote.".into());
            }
            let path = PathBuf::from(row.get::<_, String>(0).map_err(err)?);
            let expected: i64 = row.get(1).map_err(err)?;
            let modified: String = row.get(2).map_err(err)?;
            let valid = (|| -> Result<bool> {
                if !canonical_root(path.parent().ok_or("Arquivo sem pasta.")?)?.starts_with(&root) {
                    return Ok(false);
                }
                let meta = fs::symlink_metadata(&path).map_err(err)?;
                Ok(!is_link(&meta)
                    && meta.is_file()
                    && meta.len() == expected as u64
                    && chrono::DateTime::<Utc>::from(meta.modified().map_err(err)?).to_rfc3339()
                        == modified)
            })()
            .unwrap_or(false);
            if !valid {
                conn.execute("UPDATE cleanup_runs SET state='stale',last_error='Um arquivo mudou ou não está mais acessível. Faça uma nova conferência.' WHERE id=?1",[id]).map_err(err)?;
                return Err("Um arquivo mudou desde a conferência. Faça uma nova conferência antes de exportar.".into());
            }
        }
        Ok(())
    }
}
fn csv_cell(value: &str) -> String {
    let guarded = if value.trim_start().starts_with(['=', '+', '-', '@']) {
        format!("'{value}")
    } else {
        value.to_owned()
    };
    format!("\"{}\"", guarded.replace('"', "\"\""))
}
fn entry_label(state: &str) -> &str {
    match state {
        "retired_eligible" => "Versão dispensada por aprovação; substituta protegida",
        "retired_physical_pending" => "Substituição aprovada; falta cópia física da substituta",
        "retired_cloud_pending" => "Substituição aprovada; falta proteção da substituta no Drive",
        "retirement_pending" => "Substituição precisa de revisão",
        "eligible" => "Conferido para exclusão manual",
        "physical_pending" => "Falta cópia física conferida",
        "cloud_pending" => "Falta cópia no Drive conferida",
        "decision_pending" => "Falta decidir o que preservar",
        "not_included" => "Você escolheu não incluir; sem comprovação de proteção",
        "source_changed" => "Arquivo mudou na fonte",
        "unknown" => "Precisa atualizar a análise",
        "unhandled" => "Fora da conferência de mídias",
        "error" => "Não foi possível conferir",
        "pending" => "Aguardando conferência",
        "awaiting_completion" => "Aguardando conclusão da conferência",
        "stale" => "Precisa conferir novamente",
        _ => state,
    }
}
#[cfg(test)]
mod export_format_tests {
    use super::*;
    #[test]
    fn csv_quotes_cells_and_guards_spreadsheet_formulas() {
        assert_eq!(csv_cell("a;\"b\"\nc"), "\"a;\"\"b\"\"\nc\"");
        assert_eq!(csv_cell(" =SUM(1)"), "\"' =SUM(1)\"");
        assert_eq!(csv_cell("@file"), "\"'@file\"");
        assert_eq!(entry_label("eligible"), "Conferido para exclusão manual");
    }
}
#[tauri::command]
pub async fn create_global_cleanup(
    source_id: String,
    state: tauri::State<'_, Shared>,
) -> Result<String> {
    let w = state.inner().clone();
    blocking(move || {
        let id = w.create_cleanup(&source_id)?;
        let worker = id.clone();
        tauri::async_runtime::spawn_blocking(move || w.execute_cleanup(&worker));
        Ok(id)
    })
    .await
}
#[tauri::command]
pub async fn resume_global_cleanup(id: String, state: tauri::State<'_, Shared>) -> Result<()> {
    let w = state.inner().clone();
    blocking(move || {
        w.resume_cleanup(&id)?;
        tauri::async_runtime::spawn_blocking(move || w.execute_cleanup(&id));
        Ok(())
    })
    .await
}
#[tauri::command]
pub async fn list_global_cleanup_reports(
    source_id: String,
    state: tauri::State<'_, Shared>,
) -> Result<Vec<Report>> {
    let w = state.inner().clone();
    blocking(move || w.cleanup_reports(&source_id)).await
}
#[tauri::command]
pub async fn global_cleanup_entries(
    id: String,
    after: i64,
    state: tauri::State<'_, Shared>,
) -> Result<Page<Entry>> {
    let w = state.inner().clone();
    blocking(move || w.cleanup_entries(&id, after)).await
}
#[tauri::command]
pub async fn export_global_cleanup(
    id: String,
    destination: String,
    state: tauri::State<'_, Shared>,
) -> Result<Export> {
    let w = state.inner().clone();
    blocking(move || w.export_cleanup(&id, &destination)).await
}
#[tauri::command]
pub async fn reveal_global_cleanup_entry(
    id: String,
    entry: i64,
    state: tauri::State<'_, Shared>,
) -> Result<()> {
    let w = state.inner().clone();
    blocking(move || w.reveal_cleanup_entry(&id, entry)).await
}
