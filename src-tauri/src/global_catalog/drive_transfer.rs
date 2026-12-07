//! Approved, account-scoped Drive protection. Stable file IDs make retries
//! idempotent. A remote name or custom property is never proof of file bytes.
use super::drive_auth::{Http, Session};
use super::library_view::archive_revision;
use super::*;
use reqwest::{blocking::Response, Url};
use sha2::{Digest, Sha256};
use std::io::{Read, Seek, SeekFrom};

pub(super) const SCHEMA:&str="
CREATE TABLE drive_folders(account_id TEXT NOT NULL,path TEXT NOT NULL,remote_id TEXT NOT NULL,PRIMARY KEY(account_id,path),UNIQUE(account_id,remote_id));
CREATE TABLE drive_files(account_id TEXT NOT NULL,content_id INTEGER NOT NULL REFERENCES contents(id),remote_id TEXT NOT NULL,remote_path TEXT NOT NULL,acknowledged INTEGER NOT NULL DEFAULT 0,verified_at TEXT,remote_version TEXT,PRIMARY KEY(account_id,content_id),UNIQUE(account_id,remote_id),UNIQUE(account_id,remote_path));
CREATE TABLE drive_runs(id TEXT PRIMARY KEY,account_id TEXT NOT NULL,source_id TEXT REFERENCES source_roots(id),revision INTEGER NOT NULL,state TEXT NOT NULL,phase TEXT NOT NULL,cursor INTEGER NOT NULL DEFAULT 0,created_at TEXT NOT NULL,approved_at TEXT,last_error TEXT);
CREATE TABLE drive_run_items(id INTEGER PRIMARY KEY,run_id TEXT NOT NULL REFERENCES drive_runs(id),content_id INTEGER NOT NULL REFERENCES contents(id),state TEXT NOT NULL DEFAULT 'pending',last_error TEXT,UNIQUE(run_id,content_id));
CREATE INDEX idx_drive_run_items ON drive_run_items(run_id,state,id);
";
#[cfg(not(test))]
const CHUNK: u64 = 8 * 1024 * 1024;
#[cfg(test)]
const CHUNK: u64 = 256 * 1024;
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunSummary {
    pub id: String,
    pub state: String,
    pub phase: String,
    pub created_at: String,
    pub items: i64,
    pub bytes: i64,
    pub verified: i64,
    pub failed: i64,
    pub acknowledged: i64,
    pub last_error: Option<String>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunItem {
    pub id: i64,
    pub content: Content,
    pub state: String,
    pub destination: Option<String>,
    pub acknowledged: i64,
    pub last_error: Option<String>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Remote {
    pub id: String,
    pub name: String,
    pub mime_type: String,
    #[serde(default)]
    pub parents: Vec<String>,
    #[serde(default)]
    pub app_properties: std::collections::HashMap<String, String>,
    pub size: Option<String>,
    pub sha256_checksum: Option<String>,
    pub version: Option<String>,
    #[serde(default)]
    pub trashed: bool,
}
pub(super) const FIELDS: &str =
    "id,name,mimeType,parents,appProperties,size,sha256Checksum,version,trashed";
#[derive(Serialize, Deserialize)]
struct Capability {
    remote_id: String,
    url: String,
}
fn valid_id(id: &str) -> Result<()> {
    if id.is_empty()
        || id.len() > 256
        || !id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
    {
        Err("O Drive retornou uma identidade de arquivo inválida.".into())
    } else {
        Ok(())
    }
}
pub(super) fn normalized_path(path: &str) -> Result<String> {
    let parts = path.split(['/', '\\']).collect::<Vec<_>>();
    if parts.is_empty()
        || parts.iter().any(|p| {
            p.is_empty()
                || *p == "."
                || *p == ".."
                || p.chars().any(char::is_control)
                || p.contains(':')
        })
    {
        return Err("O caminho registrado para a cópia do acervo é inválido.".into());
    }
    Ok(parts.join("/"))
}
fn capability_name(account: &str, id: i64) -> String {
    format!(
        "drive-upload-{}-{id}.dpapi",
        &format!("{:x}", Sha256::digest(account.as_bytes()))[..24]
    )
}
pub(super) fn acknowledged(response: &Response, bytes: u64) -> Result<u64> {
    let Some(value) = response.headers().get("range") else {
        return Ok(0);
    };
    let value = value
        .to_str()
        .map_err(|_| "O Drive informou uma posição inválida de upload.")?;
    let end = value
        .strip_prefix("bytes=0-")
        .ok_or("O Drive informou um intervalo inválido de upload.")?
        .parse::<u64>()
        .map_err(|_| "O Drive informou uma posição inválida de upload.")?;
    let next = end
        .checked_add(1)
        .filter(|v| *v <= bytes)
        .ok_or("O Drive informou uma posição fora do arquivo enviado.")?;
    Ok(next)
}
impl Http {
    pub(super) fn session_url(&self, url: &str) -> Result<Url> {
        let base = Url::parse(&self.upload).map_err(|_| "Destino de upload inválido.")?;
        let found = Url::parse(url).map_err(|_| "Sessão de upload inválida.")?;
        if found.scheme() != base.scheme()
            || found.host_str() != base.host_str()
            || found.port_or_known_default() != base.port_or_known_default()
            || found.path() != base.path()
            || !found.username().is_empty()
            || found.password().is_some()
            || found.fragment().is_some()
        {
            return Err("O Drive retornou uma sessão fora do destino autorizado.".into());
        }
        Ok(found)
    }
}
impl Workspace {
    pub(super) fn drive_json<T: serde::de::DeserializeOwned>(
        &self,
        response: Response,
        session: &Session,
    ) -> Result<T> {
        Http::json(response).map_err(|e| self.drive_error(session, e))
    }
    pub(super) fn drive_session(&self, http: &Http, account: &str) -> Result<Session> {
        let session = self.drive_access(http)?;
        if session.account.id != account {
            return Err(
                "Esta tarefa pertence a outra conta Google. Reconecte a conta correspondente."
                    .into(),
            );
        }
        Ok(session)
    }
    pub(super) fn remote(&self, http: &Http, account: &str, id: &str) -> Result<Option<Remote>> {
        valid_id(id)?;
        let session = self.drive_session(http, account)?;
        let response = Http::send(
            http.client
                .get(format!("{}/files/{id}", http.api))
                .query(&[("fields", FIELDS)])
                .bearer_auth(&session.access_token),
        )
        .map_err(String::from)?;
        if response.status().as_u16() == 404 {
            return Ok(None);
        }
        self.drive_json(response, &session).map(Some)
    }
    pub(super) fn allocate_remote_id(&self, http: &Http, account: &str) -> Result<String> {
        #[derive(Deserialize)]
        struct Ids {
            ids: Vec<String>,
        }
        let session = self.drive_session(http, account)?;
        let response = Http::send(
            http.client
                .get(format!("{}/files/generateIds", http.api))
                .query(&[("count", "1"), ("space", "drive"), ("type", "files")])
                .bearer_auth(&session.access_token),
        )
        .map_err(String::from)?;
        let ids: Ids = self.drive_json(response, &session)?;
        if ids.ids.len() != 1 {
            return Err("O Drive não forneceu uma identidade única para o arquivo.".into());
        }
        valid_id(&ids.ids[0])?;
        Ok(ids.ids[0].clone())
    }
    pub(super) fn ensure_folder(
        &self,
        http: &Http,
        account: &str,
        path: &str,
        catalog: &str,
    ) -> Result<String> {
        let mut parent = "root".to_owned();
        let mut components = vec![(String::new(), format!("Lumina - Acervo {}", &catalog[..8]))];
        let mut partial = String::new();
        for name in path.split('/').filter(|s| !s.is_empty()) {
            if !partial.is_empty() {
                partial.push('/');
            }
            partial.push_str(name);
            components.push((partial.clone(), name.to_owned()));
        }
        for (path, name) in components {
            let conn = self.open()?;
            let id: Option<String> = conn
                .query_row(
                    "SELECT remote_id FROM drive_folders WHERE account_id=?1 AND path=?2",
                    params![account, path],
                    |r| r.get(0),
                )
                .optional()
                .map_err(err)?;
            let id = match id {
                Some(id) => id,
                None => {
                    let id = self.allocate_remote_id(http, account)?;
                    conn.execute(
                        "INSERT INTO drive_folders VALUES(?1,?2,?3)",
                        params![account, path, id],
                    )
                    .map_err(err)?;
                    id
                }
            };
            let existing = self.remote(http, account, &id)?;
            if existing.is_none() {
                let session = self.drive_session(http, account)?;
                let response=Http::send(http.client.post(format!("{}/files",http.api)).query(&[("fields",FIELDS)]).bearer_auth(&session.access_token).json(&serde_json::json!({"id":id,"name":name,"mimeType":"application/vnd.google-apps.folder","parents":[parent],"appProperties":{"luminaCatalog":catalog,"luminaRole":"folder","luminaPath":path}}))).map_err(String::from)?;
                if response.status().as_u16() != 409 {
                    let _: Remote = self.drive_json(response, &session)?;
                }
            }
            let found = self
                .remote(http, account, &id)?
                .ok_or("A pasta do acervo não pôde ser confirmada no Drive.")?;
            if found.id != id
                || found.trashed
                || found.name != name
                || found.mime_type != "application/vnd.google-apps.folder"
                || found
                    .app_properties
                    .get("luminaCatalog")
                    .map(String::as_str)
                    != Some(catalog)
                || found.app_properties.get("luminaRole").map(String::as_str) != Some("folder")
                || found.app_properties.get("luminaPath").map(String::as_str) != Some(path.as_str())
                || (!path.is_empty() && !found.parents.contains(&parent))
            {
                return Err("A pasta gerenciada no Drive foi alterada ou não corresponde a este acervo. Nenhum arquivo foi substituído.".into());
            }
            parent = id;
        }
        Ok(parent)
    }
    pub fn create_drive_run(&self, source: Option<&str>) -> Result<String> {
        let mut active = self.work_slot()?;
        if active.is_some() {
            return Err("Aguarde ou pause a tarefa em andamento antes de preparar o envio.".into());
        }
        let session = self
            .read_drive_secret::<Session>("drive-session.dpapi")?
            .filter(|s| !s.invalidated)
            .ok_or("Conecte a conta Google antes de preparar o envio.")?;
        let conn = self.open()?;
        let id = Uuid::new_v4().to_string();
        conn.execute("INSERT INTO drive_runs(id,account_id,source_id,revision,state,phase,created_at)VALUES(?1,?2,?3,?4,'building','planning',?5)",params![id,session.account.id,source,archive_revision(&conn)?,now()]).map_err(err)?;
        *active = Some((id.clone(), CancellationToken::default()));
        Ok(id)
    }
    pub fn start_drive_run(&self, id: &str, approve: bool) -> Result<()> {
        let mut active = self.work_slot()?;
        if active.is_some() {
            return Err("Aguarde ou pause a tarefa em andamento.".into());
        }
        let conn = self.open()?;
        let (account, state, phase, revision, approved): (
            String,
            String,
            String,
            i64,
            Option<String>,
        ) = conn
            .query_row(
                "SELECT account_id,state,phase,revision,approved_at FROM drive_runs WHERE id=?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
            )
            .map_err(err)?;
        if !["ready", "paused", "interrupted", "incomplete"].contains(&state.as_str()) {
            return Err(
                "Esta seleção não está pronta para envio. Prepare uma nova seleção.".into(),
            );
        }
        if archive_revision(&conn)? != revision {
            return Err(
                "As escolhas do acervo mudaram. Prepare uma nova seleção para conferir.".into(),
            );
        }
        let session = self
            .read_drive_secret::<Session>("drive-session.dpapi")?
            .filter(|s| !s.invalidated && s.account.id == account)
            .ok_or("Conecte a conta correspondente a esta seleção de envio.")?;
        let uploading = phase != "planning" || state == "ready";
        if uploading && approved.is_none() && !approve {
            return Err("Confira e aprove a seleção antes de enviar ao Drive.".into());
        }
        if uploading {
            let count: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM drive_run_items WHERE run_id=?1",
                    [id],
                    |r| r.get(0),
                )
                .map_err(err)?;
            if count == 0 {
                return Err("A seleção está vazia. Centralize conteúdos preservados antes de preparar o envio.".into());
            }
            let bytes:i64=conn.query_row("SELECT COALESCE(SUM(MAX(0,c.bytes-COALESCE(f.acknowledged,0))),0)FROM drive_run_items i JOIN contents c ON c.id=i.content_id LEFT JOIN drive_files f ON f.content_id=i.content_id AND f.account_id=?2 WHERE i.run_id=?1 AND i.state<>'verified'",params![id,account],|r|r.get(0)).map_err(err)?;
            if session
                .account
                .total
                .zip(session.account.used)
                .is_some_and(|(t, u)| bytes as u64 > t.saturating_sub(u))
            {
                return Err("A seleção excede o espaço disponível na última conferência. Confira a cota e escolha primeiro uma fonte menor.".into());
            }
        }
        let phase = if phase == "planning" && state != "ready" {
            "planning"
        } else {
            "uploading"
        };
        conn.execute("UPDATE drive_runs SET state='running',phase=?2,approved_at=CASE WHEN ?3 THEN ?4 ELSE approved_at END,last_error=NULL WHERE id=?1",params![id,phase,approve&&phase=="uploading",now()]).map_err(err)?;
        conn.execute("UPDATE drive_run_items SET state='pending',last_error=NULL WHERE run_id=?1 AND state='failed'",[id]).map_err(err)?;
        notices::next_attempt(&conn, "drive", id)?;
        *active = Some((id.into(), CancellationToken::default()));
        Ok(())
    }
    pub fn execute_drive_run(&self, id: &str) {
        let cancel = self.active.lock().ok().and_then(|a| {
            a.as_ref()
                .filter(|(known, _)| known == id)
                .map(|(_, t)| t.clone())
        });
        let Some(cancel) = cancel else { return };
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            self.drive_work(id, &cancel)
        }))
        .unwrap_or_else(|_| {
            Err(
                "A tarefa foi interrompida. As posições confirmadas foram mantidas para retomada."
                    .into(),
            )
        });
        if let Err(error) = result {
            if let Ok(conn) = self.open() {
                let _ = conn.execute(
                    "UPDATE drive_runs SET state='incomplete',last_error=?2 WHERE id=?1",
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
    fn drive_work(&self, id: &str, cancel: &CancellationToken) -> Result<()> {
        let http = Http::new()?;
        self.drive_work_with_http(id, cancel, &http)
    }
    pub(super) fn drive_work_with_http(
        &self,
        id: &str,
        cancel: &CancellationToken,
        http: &Http,
    ) -> Result<()> {
        let mut conn = self.open()?;
        let (account, source, phase, revision): (String, Option<String>, String, i64) = conn
            .query_row(
                "SELECT account_id,source_id,phase,revision FROM drive_runs WHERE id=?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .map_err(err)?;
        if phase == "planning" {
            loop {
                let _ = crate::resource::background_checkpoint(cancel);
                if cancel.is_cancelled() {
                    conn.execute("UPDATE drive_runs SET state='paused' WHERE id=?1", [id])
                        .map_err(err)?;
                    return Ok(());
                }
                if archive_revision(&conn)? != revision {
                    conn.execute("UPDATE drive_runs SET state='stale',last_error='As escolhas mudaram. Prepare uma nova seleção.' WHERE id=?1",[id]).map_err(err)?;
                    return Ok(());
                }
                let cursor: i64 = conn
                    .query_row("SELECT cursor FROM drive_runs WHERE id=?1", [id], |r| {
                        r.get(0)
                    })
                    .map_err(err)?;
                let rows = {
                    let mut stmt=conn.prepare("SELECT c.id FROM contents c JOIN archive_files a ON a.content_id=c.id JOIN preservation p ON p.content_id=c.id AND p.value='preserve' WHERE c.id>?1 AND (?2 IS NULL OR EXISTS(SELECT 1 FROM source_files f WHERE f.content_id=c.id AND f.source_id=?2 AND f.state='observed')) ORDER BY c.id LIMIT 50").map_err(err)?;
                    let rows = stmt
                        .query_map(params![cursor, source], |r| r.get::<_, i64>(0))
                        .map_err(err)?
                        .collect::<std::result::Result<Vec<_>, _>>()
                        .map_err(err)?;
                    rows
                };
                let tx = conn.transaction().map_err(err)?;
                for content in &rows {
                    tx.execute(
                        "INSERT OR IGNORE INTO drive_run_items(run_id,content_id)VALUES(?1,?2)",
                        params![id, content],
                    )
                    .map_err(err)?;
                }
                if let Some(last) = rows.last() {
                    tx.execute(
                        "UPDATE drive_runs SET cursor=?2 WHERE id=?1",
                        params![id, last],
                    )
                    .map_err(err)?;
                } else {
                    tx.execute("UPDATE drive_runs SET state='ready' WHERE id=?1", [id])
                        .map_err(err)?;
                }
                tx.commit().map_err(err)?;
                if rows.is_empty() {
                    return Ok(());
                }
            }
        }
        self.drive_session(http, &account)?;
        self.refresh_drive_with(http)?;
        let catalog: String = conn
            .query_row("SELECT id FROM catalog_identity", [], |r| r.get(0))
            .map_err(err)?;
        loop {
            let _ = crate::resource::background_checkpoint(cancel);
            if cancel.is_cancelled() {
                conn.execute("UPDATE drive_runs SET state='paused' WHERE id=?1", [id])
                    .map_err(err)?;
                return Ok(());
            }
            if archive_revision(&conn)? != revision {
                conn.execute("UPDATE drive_runs SET state='stale',last_error='As escolhas mudaram. Prepare uma nova seleção.' WHERE id=?1",[id]).map_err(err)?;
                return Ok(());
            }
            let item:Option<(i64,i64)>=conn.query_row("SELECT id,content_id FROM drive_run_items WHERE run_id=?1 AND state='pending' ORDER BY id LIMIT 1",[id],|r|Ok((r.get(0)?,r.get(1)?))).optional().map_err(err)?;
            let Some((item, content)) = item else {
                let failed: i64 = conn
                    .query_row(
                        "SELECT COUNT(*)FROM drive_run_items WHERE run_id=?1 AND state='failed'",
                        [id],
                        |r| r.get(0),
                    )
                    .map_err(err)?;
                conn.execute(
                    "UPDATE drive_runs SET state=?2 WHERE id=?1",
                    params![
                        id,
                        if failed == 0 {
                            "completed"
                        } else {
                            "incomplete"
                        }
                    ],
                )
                .map_err(err)?;
                return Ok(());
            };
            let result = self.upload_content(http, &account, content, &catalog, cancel);
            if cancel.is_cancelled() {
                conn.execute("UPDATE drive_runs SET state='paused' WHERE id=?1", [id])
                    .map_err(err)?;
                return Ok(());
            }
            match result {
                Ok(()) => {
                    conn.execute(
                        "UPDATE drive_run_items SET state='verified',last_error=NULL WHERE id=?1",
                        [item],
                    )
                    .map_err(err)?;
                }
                Err(error) => {
                    conn.execute(
                        "UPDATE drive_run_items SET state='failed',last_error=?2 WHERE id=?1",
                        params![item, error],
                    )
                    .map_err(err)?;
                }
            }
        }
    }
    fn upload_content(
        &self,
        http: &Http,
        account: &str,
        id: i64,
        catalog: &str,
        cancel: &CancellationToken,
    ) -> Result<()> {
        let conn = self.open()?;
        let content = review::content(&conn, id)?;
        conn.execute("UPDATE drive_files SET verified_at=NULL,remote_version=NULL WHERE account_id=?1 AND content_id=?2",params![account,id]).map_err(err)?;
        let (path, label) = archive::archive_media(&conn, id)?
            .ok_or("A cópia física principal ainda não está registrada.")?;
        let mut local = media_access::open_media(path, &content.sha256, 0, label, cancel)?;
        let existing:Option<(String,String)>=conn.query_row("SELECT remote_id,remote_path FROM drive_files WHERE account_id=?1 AND content_id=?2",params![account,id],|r|Ok((r.get(0)?,r.get(1)?))).optional().map_err(err)?;
        let (remote_id, path) = if let Some(entry) = existing {
            entry
        } else {
            let original: String = conn
                .query_row(
                    "SELECT relative_path FROM archive_files WHERE content_id=?1",
                    [id],
                    |r| r.get(0),
                )
                .map_err(err)?;
            let mut path = normalized_path(&original)?;
            let collision:bool=conn.query_row("SELECT EXISTS(SELECT 1 FROM drive_files WHERE account_id=?1 AND remote_path=?2)",params![account,path],|r|r.get(0)).map_err(err)?;
            if collision {
                let (dir, name) = path
                    .rsplit_once('/')
                    .ok_or("Caminho do acervo sem período.")?;
                path = format!("{dir}/{}-{name}", &content.sha256[..16]);
            }
            let remote = self.allocate_remote_id(http, account)?;
            conn.execute("INSERT INTO drive_files(account_id,content_id,remote_id,remote_path)VALUES(?1,?2,?3,?4)",params![account,id,remote,path]).map_err(err)?;
            (remote, path)
        };
        let (folder, name) = path
            .rsplit_once('/')
            .ok_or("Caminho remoto sem pasta de organização.")?;
        let parent = self.ensure_folder(http, account, folder, catalog)?;
        if let Some(remote) = self.remote(http, account, &remote_id)? {
            return self.verify_remote(
                http, account, id, &content, &remote, &parent, name, catalog, cancel,
            );
        }
        let bytes = content.bytes as u64;
        let cap_name = capability_name(account, id);
        let mut cap = self
            .read_drive_secret::<Capability>(&cap_name)?
            .filter(|cap| cap.remote_id == remote_id);
        if cap
            .as_ref()
            .is_some_and(|saved| http.session_url(&saved.url).is_err())
        {
            return Err("A sessão salva de upload tem um destino inválido.".into());
        }
        let metadata = serde_json::json!({"id":remote_id,"name":name,"parents":[parent],"mimeType":"application/octet-stream","appProperties":{"luminaCatalog":catalog,"luminaRole":"media","luminaSha256":content.sha256}});
        if bytes == 0 {
            let session = self.drive_session(http, account)?;
            let response = Http::send(
                http.client
                    .post(format!("{}/files", http.api))
                    .query(&[("fields", FIELDS)])
                    .bearer_auth(&session.access_token)
                    .json(&metadata),
            )
            .map_err(String::from)?;
            if response.status().as_u16() != 409 {
                let _: Remote = self.drive_json(response, &session)?;
            }
        } else {
            let mut restarts = 0;
            loop {
                if cancel.is_cancelled() {
                    return Err("Envio pausado.".into());
                }
                if cap.is_none() {
                    let session = self.drive_session(http, account)?;
                    let response = Http::send(
                        http.client
                            .post(&http.upload)
                            .query(&[("uploadType", "resumable"), ("fields", FIELDS)])
                            .header("X-Upload-Content-Type", "application/octet-stream")
                            .header("X-Upload-Content-Length", bytes)
                            .bearer_auth(&session.access_token)
                            .json(&metadata),
                    )
                    .map_err(String::from)?;
                    if response.status().as_u16() == 409 {
                        break;
                    }
                    if !response.status().is_success() {
                        let _: serde_json::Value = self.drive_json(response, &session)?;
                        return Err("Não foi possível iniciar a sessão de upload.".into());
                    }
                    let location = response
                        .headers()
                        .get("location")
                        .and_then(|v| v.to_str().ok())
                        .ok_or("O Drive não informou a sessão de upload.")?;
                    http.session_url(location)?;
                    let saved = Capability {
                        remote_id: remote_id.clone(),
                        url: location.into(),
                    };
                    self.write_drive_secret(&cap_name, &saved)?;
                    cap = Some(saved);
                }
                let url = http.session_url(&cap.as_ref().ok_or("Sessão de upload ausente")?.url)?;
                // Ask the server after every reconnect/uncertain response; the
                // acknowledged position, never our last write, drives resume.
                let session = self.drive_session(http, account)?;
                let response = Http::send(
                    http.client
                        .put(url.clone())
                        .bearer_auth(&session.access_token)
                        .header("Content-Length", 0)
                        .header("Content-Range", format!("bytes */{bytes}"))
                        .body(Vec::new()),
                )
                .map_err(String::from)?;
                let mut offset = match response.status().as_u16() {
                    200 | 201 => break,
                    308 => acknowledged(&response, bytes)?,
                    404 | 410 if restarts < 2 => {
                        cap = None;
                        restarts += 1;
                        continue;
                    }
                    _ => {
                        let _: serde_json::Value = self.drive_json(response, &session)?;
                        return Err("O Drive não confirmou a retomada do upload.".into());
                    }
                };
                conn.execute(
                    "UPDATE drive_files SET acknowledged=?3 WHERE account_id=?1 AND content_id=?2",
                    params![account, id, offset as i64],
                )
                .map_err(err)?;
                while offset < bytes {
                    if cancel.is_cancelled() {
                        return Err("Envio pausado.".into());
                    }
                    let length = (bytes - offset).min(CHUNK);
                    let mut chunk = vec![0u8; length as usize];
                    local.file.seek(SeekFrom::Start(offset)).map_err(err)?;
                    local.file.read_exact(&mut chunk).map_err(err)?;
                    let session = self.drive_session(http, account)?;
                    let response = Http::send(
                        http.client
                            .put(url.clone())
                            .bearer_auth(&session.access_token)
                            .header("Content-Length", length)
                            .header("Content-Type", "application/octet-stream")
                            .header(
                                "Content-Range",
                                format!("bytes {}-{}/{bytes}", offset, offset + length - 1),
                            )
                            .body(chunk),
                    )
                    .map_err(String::from)?;
                    match response.status().as_u16() {
                        200 | 201 => {
                            offset = bytes;
                        }
                        308 => {
                            let next = acknowledged(&response, bytes)?;
                            if next <= offset || next > offset + length {
                                return Err("O Drive não confirmou avanço válido no upload. Retome para consultar a posição remota.".into());
                            }
                            offset = next;
                        }
                        404 | 410 if restarts < 2 => {
                            cap = None;
                            restarts += 1;
                            break;
                        }
                        _ => {
                            let _: serde_json::Value = self.drive_json(response, &session)?;
                            return Err("O Drive não confirmou o bloco enviado.".into());
                        }
                    }
                    conn.execute("UPDATE drive_files SET acknowledged=?3 WHERE account_id=?1 AND content_id=?2",params![account,id,offset as i64]).map_err(err)?;
                }
                if offset == bytes {
                    break;
                }
            }
        }
        let remote = self
            .remote(http, account, &remote_id)?
            .ok_or("O arquivo enviado ainda não pôde ser conferido no Drive.")?;
        self.verify_remote(
            http, account, id, &content, &remote, &parent, name, catalog, cancel,
        )
    }
    #[allow(clippy::too_many_arguments)]
    pub(super) fn verify_remote(
        &self,
        http: &Http,
        account: &str,
        id: i64,
        content: &Content,
        remote: &Remote,
        parent: &str,
        name: &str,
        catalog: &str,
        cancel: &CancellationToken,
    ) -> Result<()> {
        if remote.trashed
            || remote.name != name
            || !remote.parents.iter().any(|p| p == parent)
            || remote.mime_type.starts_with("application/vnd.google-apps.")
            || remote
                .app_properties
                .get("luminaCatalog")
                .map(String::as_str)
                != Some(catalog)
            || remote.app_properties.get("luminaRole").map(String::as_str) != Some("media")
            || remote.size.as_deref().and_then(|v| v.parse::<i64>().ok()) != Some(content.bytes)
        {
            return Err("O arquivo remoto foi alterado ou não corresponde ao conteúdo aprovado. Nenhum arquivo foi substituído.".into());
        }
        let version = remote
            .version
            .as_ref()
            .filter(|s| !s.is_empty())
            .ok_or("O Drive não informou a versão do arquivo para a conferência.")?;
        if let Some(hash) = &remote.sha256_checksum {
            if !hash.eq_ignore_ascii_case(&content.sha256) {
                return Err("O SHA-256 informado pelo Drive difere da cópia física.".into());
            }
        } else {
            let session = self.drive_session(http, account)?;
            let response = Http::send(
                http.client
                    .get(format!("{}/files/{}", http.api, remote.id))
                    .query(&[("alt", "media")])
                    .bearer_auth(&session.access_token),
            )
            .map_err(String::from)?;
            if !response.status().is_success() {
                let _: serde_json::Value = self.drive_json(response, &session)?;
                return Err("Não foi possível ler os bytes da cópia remota.".into());
            }
            let mut input = response;
            let mut hash = Sha256::new();
            let mut seen = 0u64;
            let mut buffer = vec![0u8; 1024 * 1024];
            loop {
                if cancel.is_cancelled() {
                    return Err("Conferência remota pausada.".into());
                }
                let n = input
                    .read(&mut buffer)
                    .map_err(|_| "A leitura de conferência do Drive foi interrompida.")?;
                if n == 0 {
                    break;
                }
                seen += n as u64;
                if seen > content.bytes as u64 {
                    return Err("A cópia remota contém mais bytes que o arquivo esperado.".into());
                }
                hash.update(&buffer[..n]);
            }
            if seen != content.bytes as u64 || format!("{:x}", hash.finalize()) != content.sha256 {
                return Err(
                    "Os bytes lidos do Drive não correspondem ao SHA-256 da cópia física.".into(),
                );
            }
        }
        if cancel.is_cancelled() {
            return Err("Conferência remota pausada.".into());
        }
        let after = self
            .remote(http, account, &remote.id)?
            .ok_or("A cópia remota ficou indisponível durante a conferência.")?;
        if after.id != remote.id
            || after.version.as_ref() != Some(version)
            || after.trashed
            || after.name != remote.name
            || after.parents != remote.parents
            || after.size != remote.size
            || after.sha256_checksum != remote.sha256_checksum
        {
            return Err("A cópia remota mudou durante a conferência. Confira novamente.".into());
        }
        let conn = self.open()?;
        conn.execute("UPDATE drive_files SET verified_at=?3,remote_version=?4,acknowledged=?5 WHERE account_id=?1 AND content_id=?2 AND remote_id=?6",params![account,id,now(),version,content.bytes,remote.id]).map_err(err)?;
        Ok(())
    }
    pub fn drive_runs(&self) -> Result<Vec<RunSummary>> {
        let conn = self.open()?;
        let session = self.read_drive_secret::<Session>("drive-session.dpapi")?;
        let Some(session) = session else {
            return Ok(Vec::new());
        };
        let ids = {
            let mut stmt=conn.prepare("SELECT id FROM drive_runs WHERE account_id=?1 ORDER BY created_at DESC LIMIT 10").map_err(err)?;
            let values = stmt
                .query_map([&session.account.id], |r| r.get::<_, String>(0))
                .map_err(err)?
                .collect::<std::result::Result<Vec<_>, _>>()
                .map_err(err)?;
            values
        };
        ids.into_iter().map(|id|{let(state,phase,created_at,last_error)=conn.query_row("SELECT state,phase,created_at,last_error FROM drive_runs WHERE id=?1",[&id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?))).map_err(err)?;
            let(items,bytes,verified,failed,acknowledged)=conn.query_row("SELECT COUNT(*),COALESCE(SUM(c.bytes),0),COALESCE(SUM(i.state='verified'),0),COALESCE(SUM(i.state='failed'),0),COALESCE(SUM(MIN(c.bytes,COALESCE(f.acknowledged,0))),0)FROM drive_run_items i JOIN contents c ON c.id=i.content_id LEFT JOIN drive_files f ON f.content_id=i.content_id AND f.account_id=?2 WHERE i.run_id=?1",params![id,session.account.id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?))).map_err(err)?;Ok(RunSummary{id,state,phase,created_at,items,bytes,verified,failed,acknowledged,last_error})}).collect()
    }
    pub fn drive_run_items(&self, id: &str, after: i64) -> Result<Page<RunItem>> {
        let conn = self.open()?;
        let ids = {
            let mut stmt = conn
                .prepare(
                    "SELECT id FROM drive_run_items WHERE run_id=?1 AND id>?2 ORDER BY id LIMIT 51",
                )
                .map_err(err)?;
            let rows = stmt
                .query_map(params![id, after], |r| r.get::<_, i64>(0))
                .map_err(err)?
                .collect::<std::result::Result<Vec<_>, _>>()
                .map_err(err)?;
            rows
        };
        let next = if ids.len() > 50 { Some(ids[49]) } else { None };
        let items=ids.into_iter().take(50).map(|item|{let(content,state,destination,acknowledged,last_error):(i64,String,Option<String>,i64,Option<String>)=conn.query_row("SELECT i.content_id,i.state,f.remote_path,COALESCE(f.acknowledged,0),i.last_error FROM drive_run_items i JOIN drive_runs r ON r.id=i.run_id LEFT JOIN drive_files f ON f.content_id=i.content_id AND f.account_id=r.account_id WHERE i.id=?1",[item],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?))).map_err(err)?;Ok(RunItem{id:item,content:review::content(&conn,content)?,state,destination,acknowledged,last_error})}).collect::<Result<Vec<_>>>()?;
        Ok(Page { items, next })
    }
}
#[tauri::command]
pub async fn create_global_drive_run(
    source_id: Option<String>,
    state: tauri::State<'_, Shared>,
) -> Result<String> {
    let w = state.inner().clone();
    blocking(move || {
        let id = w.create_drive_run(source_id.as_deref())?;
        let worker = id.clone();
        tauri::async_runtime::spawn_blocking(move || w.execute_drive_run(&worker));
        Ok(id)
    })
    .await
}
#[tauri::command]
pub async fn start_global_drive_run(
    id: String,
    approve: bool,
    state: tauri::State<'_, Shared>,
) -> Result<()> {
    let w = state.inner().clone();
    blocking(move || {
        w.start_drive_run(&id, approve)?;
        tauri::async_runtime::spawn_blocking(move || w.execute_drive_run(&id));
        Ok(())
    })
    .await
}
#[tauri::command]
pub async fn list_global_drive_runs(state: tauri::State<'_, Shared>) -> Result<Vec<RunSummary>> {
    let w = state.inner().clone();
    blocking(move || w.drive_runs()).await
}
#[tauri::command]
pub async fn global_drive_run_items(
    id: String,
    after: i64,
    state: tauri::State<'_, Shared>,
) -> Result<Page<RunItem>> {
    let w = state.inner().clone();
    blocking(move || w.drive_run_items(&id, after)).await
}
