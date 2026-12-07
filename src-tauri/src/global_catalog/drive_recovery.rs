//! Recovery is a separate approved copy, never a replacement of the live
//! archive or catalog. Expected hashes come from the catalog, not HTTP names.
use super::archive::safe_join;
use super::drive_auth::{Http, Session};
use super::drive_transfer::Remote;
use super::*;
use std::io::{Read, Seek, SeekFrom, Write};

pub(super) const SCHEMA: &str = "
CREATE TABLE recovery_runs(id TEXT PRIMARY KEY,account_id TEXT NOT NULL,destination TEXT NOT NULL,volume_id TEXT NOT NULL,filter_json TEXT NOT NULL,state TEXT NOT NULL,phase TEXT NOT NULL,cursor INTEGER NOT NULL DEFAULT 0,created_at TEXT NOT NULL,approved_at TEXT,last_error TEXT);
CREATE TABLE recovery_items(id INTEGER PRIMARY KEY,run_id TEXT NOT NULL REFERENCES recovery_runs(id),content_id INTEGER NOT NULL REFERENCES contents(id),remote_id TEXT NOT NULL,remote_path TEXT NOT NULL,remote_version TEXT NOT NULL,relative_path TEXT NOT NULL,state TEXT NOT NULL DEFAULT 'pending',received INTEGER NOT NULL DEFAULT 0,conflict INTEGER NOT NULL DEFAULT 0,last_error TEXT,UNIQUE(run_id,content_id));
CREATE INDEX idx_recovery_work ON recovery_items(run_id,state,id);
CREATE INDEX IF NOT EXISTS idx_observations_content_source ON file_observations(content_id,source_id);
";
#[cfg(not(test))]
const CHUNK: u64 = 8 * 1024 * 1024;
#[cfg(test)]
const CHUNK: u64 = 256 * 1024;

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Filter {
    pub source_id: Option<String>,
    pub from: Option<String>,
    pub through: Option<String>,
    pub content_ids: Option<Vec<i64>>,
}
impl Filter {
    fn validate(&self) -> Result<()> {
        for date in [&self.from, &self.through].into_iter().flatten() {
            if date.len() != 10 || chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d").is_err() {
                return Err("Informe datas válidas no formato ano-mês-dia.".into());
            }
        }
        if self
            .from
            .as_ref()
            .zip(self.through.as_ref())
            .is_some_and(|(a, b)| a > b)
        {
            return Err("A data inicial precisa ser anterior ou igual à data final.".into());
        }
        if self
            .content_ids
            .as_ref()
            .is_some_and(|ids| ids.is_empty() || ids.len() > 200 || ids.iter().any(|id| *id <= 0))
        {
            return Err(
                "Selecione de um a 200 arquivos por recuperação, ou escolha todo o acervo/período."
                    .into(),
            );
        }
        Ok(())
    }
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Candidate {
    pub content: Content,
    pub remote_path: String,
    pub captured: Option<String>,
}
struct Entry {
    id: i64,
    remote_id: String,
    path: String,
    version: String,
    captured: Option<String>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Run {
    pub id: String,
    pub state: String,
    pub phase: String,
    pub created_at: String,
    pub destination: String,
    pub filter: Filter,
    pub source_name: Option<String>,
    pub items: i64,
    pub bytes: i64,
    pub verified: i64,
    pub reused: i64,
    pub failed: i64,
    pub conflicts: i64,
    pub received: i64,
    pub last_error: Option<String>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub id: i64,
    pub content: Content,
    pub state: String,
    pub destination: String,
    pub received: i64,
    pub conflict: bool,
    pub last_error: Option<String>,
}
fn session(w: &Workspace) -> Result<Session> {
    w.read_drive_secret::<Session>("drive-session.dpapi")?
        .filter(|s| !s.invalidated)
        .ok_or("Conecte a conta Google correspondente para recuperar as mídias.".into())
}
fn entries(conn: &Connection, account: &str, filter: &Filter, after: i64) -> Result<Vec<Entry>> {
    filter.validate()?;
    let ids = filter
        .content_ids
        .as_ref()
        .map(serde_json::to_string)
        .transpose()
        .map_err(err)?;
    let mut statement=conn.prepare("SELECT f.content_id,f.remote_id,f.remote_path,f.remote_version,s.captured FROM drive_files f LEFT JOIN content_search s ON s.content_id=f.content_id WHERE f.account_id=?1 AND f.verified_at IS NOT NULL AND f.remote_version IS NOT NULL AND f.content_id>?2 AND (?3 IS NULL OR EXISTS(SELECT 1 FROM file_observations o WHERE o.content_id=f.content_id AND o.source_id=?3)) AND (?4 IS NULL OR substr(s.captured,1,10)>=?4) AND (?5 IS NULL OR substr(s.captured,1,10)<=?5) AND (?6 IS NULL OR f.content_id IN(SELECT value FROM json_each(?6))) ORDER BY f.content_id LIMIT 51").map_err(err)?;
    let rows = statement
        .query_map(
            params![
                account,
                after,
                filter.source_id,
                filter.from,
                filter.through,
                ids
            ],
            |r| {
                Ok(Entry {
                    id: r.get(0)?,
                    remote_id: r.get(1)?,
                    path: r.get(2)?,
                    version: r.get(3)?,
                    captured: r.get(4)?,
                })
            },
        )
        .map_err(err)?
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(err)?;
    Ok(rows)
}
fn relative(path: &str) -> Result<String> {
    let normalized = path.replace('\\', "/");
    for part in normalized.split('/') {
        let stem = part
            .split('.')
            .next()
            .unwrap_or_default()
            .to_ascii_uppercase();
        if part.is_empty()
            || part == "."
            || part == ".."
            || part.trim_end_matches([' ', '.']) != part
            || part
                .chars()
                .any(|c| c.is_control() || "<>:\"|?*".contains(c))
            || [
                "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7",
                "COM8", "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8",
                "LPT9",
            ]
            .contains(&stem.as_str())
        {
            return Err("O caminho da mídia não é válido para recuperação no Windows.".into());
        }
    }
    Ok(normalized)
}
fn root(w: &Workspace, conn: &Connection, path: &str, expected: Option<&str>) -> Result<PathBuf> {
    let found = canonical_root(Path::new(path))?;
    let identity = volume::identify(&found)?;
    if expected.is_some_and(|v| v != identity.id) {
        return Err(
            "A unidade conectada não corresponde ao destino aprovado para recuperação.".into(),
        );
    }
    let catalog = canonical_root(&w.root)?;
    if found.starts_with(&catalog) || catalog.starts_with(&found) {
        return Err("Escolha um destino fora da pasta do catálogo e das fontes.".into());
    }
    let relative = volume::relative_path(&found)?;
    let mut stmt=conn.prepare("SELECT relative_path FROM source_roots WHERE volume_id=?1 UNION ALL SELECT relative_path FROM archive_volumes WHERE volume_id=?1").map_err(err)?;
    for other in stmt
        .query_map([identity.id], |r| r.get::<_, String>(0))
        .map_err(err)?
    {
        let other = PathBuf::from(other.map_err(err)?);
        if relative.starts_with(&other) || other.starts_with(&relative) {
            return Err("Recupere em uma pasta separada das fontes e do acervo principal.".into());
        }
    }
    Ok(found)
}
fn file_options(write: bool) -> FileOptions {
    let mut options = FileOptions::new();
    options.read(true).write(write);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        options.share_mode(windows_sys::Win32::Storage::FileSystem::FILE_SHARE_READ);
    }
    options
}
fn exclusive_temporary(file: &File) -> Result<()> {
    #[cfg(windows)]
    {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::Storage::FileSystem::{
            GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION,
        };
        let mut info: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
        if unsafe { GetFileInformationByHandle(file.as_raw_handle() as _, &mut info) } == 0 {
            return Err(
                "Não foi possível conferir a identidade do temporário de recuperação.".into(),
            );
        }
        if info.nNumberOfLinks != 1 {
            return Err("O temporário de recuperação compartilha dados com outro arquivo. Prepare uma nova recuperação em outra pasta.".into());
        }
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if file.metadata().map_err(err)?.nlink() != 1 {
            return Err("O temporário de recuperação compartilha dados com outro arquivo. Prepare uma nova recuperação em outra pasta.".into());
        }
    }
    Ok(())
}
fn matches(path: &Path, expected: &Content, cancel: &CancellationToken) -> Result<bool> {
    let meta = fs::symlink_metadata(path).map_err(err)?;
    if is_link(&meta) || !meta.is_file() {
        return Err("O destino é um link ou não é um arquivo comum.".into());
    }
    let mut file = file_options(false).open(path).map_err(err)?;
    let before = file.metadata().map_err(err)?;
    let hash = storage::sha256_handle(&mut file, Some(cancel))?;
    let after = file.metadata().map_err(err)?;
    if before.len() != after.len()
        || before.modified().map_err(err)? != after.modified().map_err(err)?
    {
        return Err("O arquivo existente mudou durante a conferência.".into());
    }
    Ok(after.len() == expected.bytes as u64 && hash == expected.sha256)
}
fn alternate(path: &str, hash: &str, attempt: usize) -> String {
    let path = Path::new(path);
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    let ext = path
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default();
    let suffix = if attempt == 1 {
        String::new()
    } else {
        format!("-{attempt}")
    };
    path.with_file_name(format!("{stem}__recuperado_{}{suffix}{ext}", &hash[..12]))
        .to_string_lossy()
        .replace('\\', "/")
}
fn check_remote(remote: &Remote, entry: &Entry, content: &Content, catalog: &str) -> Result<()> {
    if remote.id != entry.remote_id
        || remote.trashed
        || remote.mime_type.starts_with("application/vnd.google-apps.")
        || remote.version.as_deref() != Some(entry.version.as_str())
        || remote.size.as_deref().and_then(|s| s.parse::<i64>().ok()) != Some(content.bytes)
        || remote
            .app_properties
            .get("luminaCatalog")
            .map(String::as_str)
            != Some(catalog)
        || remote.app_properties.get("luminaRole").map(String::as_str) != Some("media")
        || remote
            .sha256_checksum
            .as_ref()
            .is_some_and(|h| !h.eq_ignore_ascii_case(&content.sha256))
    {
        return Err("A cópia remota mudou ou não corresponde ao conteúdo registrado. Confira a proteção antes de recuperar este item.".into());
    }
    Ok(())
}
impl Workspace {
    pub fn recovery_candidates(&self, filter: &Filter, after: i64) -> Result<Page<Candidate>> {
        let conn = self.open()?;
        let session = session(self)?;
        let rows = entries(&conn, &session.account.id, filter, after)?;
        let next = (rows.len() > 50).then(|| rows[49].id);
        let items = rows
            .into_iter()
            .take(50)
            .map(|row| {
                Ok(Candidate {
                    content: review::content(&conn, row.id)?,
                    remote_path: row.path,
                    captured: row.captured,
                })
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(Page { items, next })
    }
    pub fn create_recovery(&self, destination: &str, filter: Filter) -> Result<String> {
        filter.validate()?;
        let mut active = self.work_slot()?;
        if active.is_some() {
            return Err(
                "Aguarde ou pause a tarefa em andamento antes de preparar a recuperação.".into(),
            );
        }
        let conn = self.open()?;
        let session = session(self)?;
        let destination = root(self, &conn, destination, None)?;
        let volume = volume::identify(&destination)?;
        let id = Uuid::new_v4().to_string();
        conn.execute("INSERT INTO recovery_runs(id,account_id,destination,volume_id,filter_json,state,phase,created_at)VALUES(?1,?2,?3,?4,?5,'building','planning',?6)",params![id,session.account.id,destination.to_string_lossy(),volume.id,serde_json::to_string(&filter).map_err(err)?,now()]).map_err(err)?;
        *active = Some((id.clone(), CancellationToken::default()));
        Ok(id)
    }
    pub fn start_recovery(&self, id: &str, approve: bool) -> Result<()> {
        let mut active = self.work_slot()?;
        if active.is_some() {
            return Err("Aguarde ou pause a tarefa em andamento.".into());
        }
        let conn = self.open()?;
        let session = session(self)?;
        let (account,state,phase,approved,destination,volume):(String,String,String,Option<String>,String,String)=conn.query_row("SELECT account_id,state,phase,approved_at,destination,volume_id FROM recovery_runs WHERE id=?1",[id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?,r.get(5)?))).map_err(err)?;
        if account != session.account.id {
            return Err("Esta recuperação pertence a outra conta Google.".into());
        }
        if !["ready", "paused", "interrupted", "incomplete"].contains(&state.as_str()) {
            return Err("Esta recuperação não está pronta para iniciar ou retomar.".into());
        }
        let copying = phase != "planning" || state == "ready";
        if copying && approved.is_none() && !approve {
            return Err("Confira e aprove o destino e os arquivos antes de recuperar.".into());
        }
        let destination = root(self, &conn, &destination, Some(&volume))?;
        if copying {
            let (count,bytes):(i64,i64)=conn.query_row("SELECT COUNT(*),COALESCE(SUM(MAX(0,c.bytes-i.received)),0)FROM recovery_items i JOIN contents c ON c.id=i.content_id WHERE i.run_id=?1 AND i.state NOT IN('verified','reused')",[id],|r|Ok((r.get(0)?,r.get(1)?))).map_err(err)?;
            if count == 0 {
                return Err("Não há arquivos pendentes nesta recuperação.".into());
            }
            if fs2::available_space(&destination).map_err(err)? < bytes as u64 {
                return Err("O destino não tem espaço suficiente para a seleção. Escolha um período menor ou outro disco.".into());
            }
        }
        let phase = if copying { "downloading" } else { "planning" };
        conn.execute("UPDATE recovery_runs SET state='running',phase=?2,approved_at=CASE WHEN ?3 THEN ?4 ELSE approved_at END,last_error=NULL WHERE id=?1",params![id,phase,approve&&copying,now()]).map_err(err)?;
        conn.execute("UPDATE recovery_items SET state='pending',last_error=NULL WHERE run_id=?1 AND state='failed'",[id]).map_err(err)?;
        notices::next_attempt(&conn, "recovery", id)?;
        *active = Some((id.to_owned(), CancellationToken::default()));
        Ok(())
    }
    pub fn execute_recovery(&self, id: &str) {
        let cancel = self.active.lock().ok().and_then(|a| {
            a.as_ref()
                .filter(|(known, _)| known == id)
                .map(|(_, t)| t.clone())
        });
        let Some(cancel) = cancel else { return };
        let result=std::panic::catch_unwind(std::panic::AssertUnwindSafe(||self.recovery_work(id,&cancel,&Http::new()?))).unwrap_or_else(|_|Err("A recuperação foi interrompida. Os arquivos recebidos serão conferidos na retomada.".into()));
        if let Err(error) = result {
            if let Ok(conn) = self.open() {
                let _ = conn.execute(
                    "UPDATE recovery_runs SET state='incomplete',last_error=?2 WHERE id=?1",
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
    pub(super) fn recovery_work(
        &self,
        id: &str,
        cancel: &CancellationToken,
        http: &Http,
    ) -> Result<()> {
        let mut conn = self.open()?;
        let (account,destination,volume,filter_json,phase,approved):(String,String,String,String,String,Option<String>)=conn.query_row("SELECT account_id,destination,volume_id,filter_json,phase,approved_at FROM recovery_runs WHERE id=?1",[id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?,r.get(5)?))).map_err(err)?;
        if session(self)?.account.id != account {
            return Err("Reconecte a conta correspondente a esta recuperação.".into());
        }
        if phase == "planning" {
            let filter: Filter = serde_json::from_str(&filter_json).map_err(err)?;
            loop {
                let _ = crate::resource::background_checkpoint(cancel);
                if cancel.is_cancelled() {
                    conn.execute("UPDATE recovery_runs SET state='paused' WHERE id=?1", [id])
                        .map_err(err)?;
                    return Ok(());
                }
                let cursor = conn
                    .query_row("SELECT cursor FROM recovery_runs WHERE id=?1", [id], |r| {
                        r.get(0)
                    })
                    .map_err(err)?;
                let rows = entries(&conn, &account, &filter, cursor)?;
                if rows.is_empty() {
                    conn.execute("UPDATE recovery_runs SET state='ready' WHERE id=?1", [id])
                        .map_err(err)?;
                    return Ok(());
                }
                let tx = conn.transaction().map_err(err)?;
                for row in rows.into_iter().take(50) {
                    let path = relative(&row.path)?;
                    tx.execute("INSERT OR IGNORE INTO recovery_items(run_id,content_id,remote_id,remote_path,remote_version,relative_path)VALUES(?1,?2,?3,?4,?5,?6)",params![id,row.id,row.remote_id,row.path,row.version,path]).map_err(err)?;
                    tx.execute(
                        "UPDATE recovery_runs SET cursor=?2 WHERE id=?1",
                        params![id, row.id],
                    )
                    .map_err(err)?;
                }
                tx.commit().map_err(err)?;
            }
        }
        if approved.is_none() {
            return Err("A recuperação ainda não foi aprovada.".into());
        }
        loop {
            let _ = crate::resource::background_checkpoint(cancel);
            if cancel.is_cancelled() {
                conn.execute("UPDATE recovery_runs SET state='paused' WHERE id=?1", [id])
                    .map_err(err)?;
                return Ok(());
            }
            let item:Option<i64>=conn.query_row("SELECT id FROM recovery_items WHERE run_id=?1 AND state='pending' ORDER BY id LIMIT 1",[id],|r|r.get(0)).optional().map_err(err)?;
            let Some(item) = item else {
                conn.execute("UPDATE recovery_runs SET state=CASE WHEN EXISTS(SELECT 1 FROM recovery_items WHERE run_id=?1 AND state='failed')THEN 'incomplete' ELSE 'completed' END WHERE id=?1",[id]).map_err(err)?;
                return Ok(());
            };
            let destination = root(self, &conn, &destination, Some(&volume))?;
            let result = self.recover_item(&conn, id, item, &account, &destination, cancel, http);
            if cancel.is_cancelled() {
                continue;
            }
            match result {
                Ok(reused) => {
                    conn.execute("UPDATE recovery_items SET state=?2,last_error=NULL,received=(SELECT bytes FROM contents WHERE id=content_id) WHERE id=?1",params![item,if reused{"reused"}else{"verified"}]).map_err(err)?;
                }
                Err(error) => {
                    conn.execute(
                        "UPDATE recovery_items SET state='failed',last_error=?2 WHERE id=?1",
                        params![item, error],
                    )
                    .map_err(err)?;
                }
            }
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn recover_item(
        &self,
        conn: &Connection,
        run: &str,
        item: i64,
        account: &str,
        directory: &Path,
        cancel: &CancellationToken,
        http: &Http,
    ) -> Result<bool> {
        let (content_id,remote_id,remote_path,version,mut path):(i64,String,String,String,String)=conn.query_row("SELECT content_id,remote_id,remote_path,remote_version,relative_path FROM recovery_items WHERE id=?1 AND run_id=?2",params![item,run],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?))).map_err(err)?;
        let content = review::content(conn, content_id)?;
        if content.bytes < 0
            || content.sha256.len() != 64
            || !content.sha256.bytes().all(|b| b.is_ascii_hexdigit())
        {
            return Err("O catálogo contém uma identidade inválida para recuperação.".into());
        }
        path = relative(&path)?;
        let original = path.clone();
        let mut destination = safe_join(directory, &path, true)?;
        for attempt in 0..=100 {
            if !destination.exists() {
                break;
            }
            if matches(&destination, &content, cancel)? {
                return Ok(true);
            }
            if attempt == 100 {
                return Err(
                    "Há muitos conflitos de nome neste destino. Escolha outra pasta.".into(),
                );
            }
            path = alternate(&original, &content.sha256, attempt + 1);
            destination = safe_join(directory, &path, true)?;
            conn.execute(
                "UPDATE recovery_items SET relative_path=?2,conflict=1 WHERE id=?1",
                params![item, path],
            )
            .map_err(err)?;
        }
        let entry = Entry {
            id: content_id,
            remote_id,
            version,
            path: remote_path,
            captured: None,
        };
        let catalog: String = conn
            .query_row("SELECT id FROM catalog_identity", [], |r| r.get(0))
            .map_err(err)?;
        let before = self
            .remote(http, account, &entry.remote_id)?
            .ok_or("A cópia remota não está disponível nesta conta.")?;
        check_remote(&before, &entry, &content, &catalog)?;
        let temporary_relative = format!(".lumina-recovery/{run}-{item}.part");
        let temporary = safe_join(directory, &temporary_relative, true)?;
        let exists = temporary.exists();
        let mut options = file_options(true);
        if !exists {
            options.create_new(true);
        }
        let mut file = options.open(&temporary).map_err(err)?;
        exclusive_temporary(&file)?;
        let total = content.bytes as u64;
        let mut offset = file.metadata().map_err(err)?.len();
        if offset > total {
            return Err(
                "O arquivo temporário tem tamanho inesperado. Escolha uma nova recuperação.".into(),
            );
        }
        conn.execute(
            "UPDATE recovery_items SET received=?2 WHERE id=?1",
            params![item, i64::try_from(offset).map_err(err)?],
        )
        .map_err(err)?;
        while offset < total {
            if cancel.is_cancelled() {
                return Err("Recuperação pausada.".into());
            }
            if fs2::available_space(directory).map_err(err)? < total - offset {
                return Err("O espaço disponível mudou. Libere espaço antes de retomar.".into());
            }
            let end = (offset + CHUNK).min(total) - 1;
            let session = self.drive_session(http, account)?;
            let response = Http::send(
                http.client
                    .get(format!("{}/files/{}", http.api, entry.remote_id))
                    .query(&[("alt", "media")])
                    .header("Range", format!("bytes={offset}-{end}"))
                    .bearer_auth(&session.access_token),
            )
            .map_err(String::from)?;
            let status = response.status().as_u16();
            if status != 200 && status != 206 {
                let _: serde_json::Value = self.drive_json(response, &session)?;
                return Err("O Drive não retornou os bytes solicitados.".into());
            }
            let expected = end - offset + 1;
            if status == 206 {
                let range = format!("bytes {offset}-{end}/{total}");
                if response
                    .headers()
                    .get("content-range")
                    .and_then(|v| v.to_str().ok())
                    != Some(range.as_str())
                {
                    return Err("O Drive retornou um intervalo diferente do solicitado. Nenhum arquivo foi concluído.".into());
                }
            } else if offset != 0 || expected != total {
                return Err(
                    "O servidor não respeitou o intervalo de recuperação. Retome mais tarde."
                        .into(),
                );
            }
            let mut bytes = Vec::with_capacity(expected as usize);
            response.take(expected+1).read_to_end(&mut bytes).map_err(|_|"A transferência foi interrompida. Retome para continuar do último bloco conferido.")?;
            if bytes.len() as u64 != expected {
                return Err(
                    "O bloco recebido tem tamanho inesperado. Retome a recuperação.".into(),
                );
            }
            if cancel.is_cancelled() {
                return Err("Recuperação pausada.".into());
            }
            file.seek(SeekFrom::Start(offset)).map_err(err)?;
            file.write_all(&bytes).map_err(err)?;
            file.sync_all().map_err(err)?;
            offset += expected;
            conn.execute(
                "UPDATE recovery_items SET received=?2 WHERE id=?1",
                params![item, i64::try_from(offset).map_err(err)?],
            )
            .map_err(err)?;
        }
        if cancel.is_cancelled() {
            return Err("Recuperação pausada.".into());
        }
        if storage::sha256_handle(&mut file, Some(cancel))? != content.sha256 {
            file.set_len(0).map_err(err)?;
            file.sync_all().map_err(err)?;
            conn.execute("UPDATE recovery_items SET received=0 WHERE id=?1", [item])
                .map_err(err)?;
            return Err(
                "O SHA-256 recuperado não corresponde ao catálogo. O arquivo não foi concluído."
                    .into(),
            );
        }
        let after = self
            .remote(http, account, &entry.remote_id)?
            .ok_or("A cópia remota desapareceu durante a recuperação.")?;
        check_remote(&after, &entry, &content, &catalog)?;
        if after.version != before.version {
            return Err("A versão remota mudou durante a recuperação.".into());
        }
        if cancel.is_cancelled() {
            return Err("Recuperação pausada.".into());
        }
        file.sync_all().map_err(err)?;
        // Restore the observed file timestamp without changing embedded data.
        let modified: Option<String> = conn
            .query_row(
                "SELECT modified_at FROM file_observations WHERE content_id=?1 ORDER BY id LIMIT 1",
                [content_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(err)?;
        if let Some(Ok(date)) = modified.map(|value| chrono::DateTime::parse_from_rfc3339(&value)) {
            file.set_times(fs::FileTimes::new().set_modified(std::time::SystemTime::from(date)))
                .map_err(err)?;
        }
        drop(file);
        safe_join(directory, &temporary_relative, false)?;
        safe_join(directory, &path, false)?;
        #[cfg(windows)]
        storage::promote_file(&temporary, &destination)?;
        #[cfg(not(windows))]
        {
            fs::hard_link(&temporary, &destination).map_err(err)?;
            fs::remove_file(&temporary).map_err(err)?;
        }
        if !matches(&destination, &content, cancel)? {
            return Err("A conferência final do arquivo recuperado falhou.".into());
        }
        Ok(false)
    }
    pub fn recovery_runs(&self) -> Result<Vec<Run>> {
        let conn = self.open()?;
        let account = self.read_drive_secret::<Session>("drive-session.dpapi")?;
        let Some(account) = account else {
            return Ok(Vec::new());
        };
        let mut stmt=conn.prepare("SELECT id,state,phase,created_at,destination,filter_json,last_error FROM recovery_runs WHERE account_id=?1 ORDER BY rowid DESC LIMIT 10").map_err(err)?;
        let rows = stmt
            .query_map([&account.account.id], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get::<_, String>(5)?,
                    r.get(6)?,
                ))
            })
            .map_err(err)?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(err)?;
        rows.into_iter().map(|(id,state,phase,created_at,destination,filter_json,last_error)|{
            let (items,bytes,verified,reused,failed,conflicts,received)=conn.query_row("SELECT COUNT(*),COALESCE(SUM(c.bytes),0),COALESCE(SUM(i.state IN('verified','reused')),0),COALESCE(SUM(i.state='reused'),0),COALESCE(SUM(i.state='failed'),0),COALESCE(SUM(i.conflict),0),COALESCE(SUM(i.received),0)FROM recovery_items i JOIN contents c ON c.id=i.content_id WHERE i.run_id=?1",[&id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?,r.get(5)?,r.get(6)?))).map_err(err)?;
            let filter:Filter=serde_json::from_str(&filter_json).map_err(err)?;
            let source_name=filter.source_id.as_ref().map(|source|conn.query_row("SELECT name FROM source_roots WHERE id=?1",[source],|r|r.get(0)).optional().map_err(err)).transpose()?.flatten();
            Ok(Run{id,state,phase,created_at,destination,filter,source_name,items,bytes,verified,reused,failed,conflicts,received,last_error})
        }).collect()
    }
    pub fn recovery_items(&self, id: &str, after: i64) -> Result<Page<Item>> {
        let conn = self.open()?;
        let account = self
            .read_drive_secret::<Session>("drive-session.dpapi")?
            .ok_or("Conecte a conta correspondente.")?;
        let mut stmt=conn.prepare("SELECT i.id,i.content_id,i.state,i.relative_path,i.received,i.conflict,i.last_error FROM recovery_items i JOIN recovery_runs r ON r.id=i.run_id WHERE i.run_id=?1 AND r.account_id=?2 AND i.id>?3 ORDER BY i.id LIMIT 51").map_err(err)?;
        let rows = stmt
            .query_map(params![id, account.account.id, after], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                ))
            })
            .map_err(err)?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(err)?;
        let next = (rows.len() > 50).then(|| rows[49].0);
        let items = rows
            .into_iter()
            .take(50)
            .map(
                |(id, content_id, state, destination, received, conflict, last_error)| {
                    Ok(Item {
                        id,
                        content: review::content(&conn, content_id)?,
                        state,
                        destination,
                        received,
                        conflict,
                        last_error,
                    })
                },
            )
            .collect::<Result<Vec<_>>>()?;
        Ok(Page { items, next })
    }
}
#[tauri::command]
pub async fn global_recovery_candidates(
    filter: Filter,
    after: i64,
    state: tauri::State<'_, Shared>,
) -> Result<Page<Candidate>> {
    let w = state.inner().clone();
    blocking(move || w.recovery_candidates(&filter, after)).await
}
#[tauri::command]
pub async fn create_global_recovery(
    destination: String,
    filter: Filter,
    state: tauri::State<'_, Shared>,
) -> Result<String> {
    let w = state.inner().clone();
    blocking(move || {
        let id = w.create_recovery(&destination, filter)?;
        let worker = id.clone();
        tauri::async_runtime::spawn_blocking(move || w.execute_recovery(&worker));
        Ok(id)
    })
    .await
}
#[tauri::command]
pub async fn start_global_recovery(
    id: String,
    approve: bool,
    state: tauri::State<'_, Shared>,
) -> Result<()> {
    let w = state.inner().clone();
    blocking(move || {
        w.start_recovery(&id, approve)?;
        tauri::async_runtime::spawn_blocking(move || w.execute_recovery(&id));
        Ok(())
    })
    .await
}
#[tauri::command]
pub async fn list_global_recoveries(state: tauri::State<'_, Shared>) -> Result<Vec<Run>> {
    let w = state.inner().clone();
    blocking(move || w.recovery_runs()).await
}
#[tauri::command]
pub async fn global_recovery_items(
    id: String,
    after: i64,
    state: tauri::State<'_, Shared>,
) -> Result<Page<Item>> {
    let w = state.inner().clone();
    blocking(move || w.recovery_items(&id, after)).await
}
