//! Separate remote package transport. The manifest is sent last, and every
//! file must be verified by provider SHA-256 or a streamed read of its bytes.
use super::drive_auth::Http;
use super::drive_transfer::{acknowledged, Remote, FIELDS};
use super::*;
use sha2::{Digest, Sha256};
use std::io::{Read, Seek, SeekFrom};
#[cfg(not(test))]
const CHUNK: u64 = 8 * 1024 * 1024;
#[cfg(test)]
const CHUNK: u64 = 256 * 1024;
#[derive(Serialize, Deserialize)]
struct Capability {
    remote_id: String,
    url: String,
}
struct RemoteItem<'a> {
    run: &'a str,
    account: &'a str,
    snapshot: &'a str,
    catalog: &'a str,
    name: &'a str,
    parent: &'a str,
    remote_id: &'a str,
    sha256: &'a str,
    bytes: u64,
}
impl Workspace {
    pub(super) fn upload_catalog_package(
        &self,
        http: &Http,
        run: &str,
        account: &str,
        path: &Path,
        manifest: &catalog_backup::Manifest,
        cancel: &CancellationToken,
    ) -> Result<()> {
        self.drive_session(http, account)?;
        let conn = self.open()?;
        let catalog: String = conn
            .query_row("SELECT id FROM catalog_identity", [], |r| r.get(0))
            .map_err(err)?;
        let snapshot: String = conn
            .query_row(
                "SELECT snapshot_id FROM catalog_backup_runs WHERE id=?1 AND account_id=?2",
                params![run, account],
                |r| r.get(0),
            )
            .map_err(err)?;
        if manifest.id != snapshot || manifest.catalog_id != catalog {
            return Err("O pacote não corresponde ao catálogo e à tentativa registrados.".into());
        }
        let parent =
            self.ensure_folder(http, account, &format!("Catalogos/{snapshot}"), &catalog)?;
        let mut fingerprints = manifest
            .files
            .iter()
            .map(|f| catalog_backup::Fingerprint {
                name: f.name.clone(),
                sha256: f.sha256.clone(),
                bytes: f.bytes,
            })
            .collect::<Vec<_>>();
        fingerprints.push(catalog_backup::fingerprint(
            &path.join("manifest.json"),
            "manifest.json",
            cancel,
        )?);
        conn.execute("UPDATE catalog_backup_files SET verified_at=NULL,remote_version=NULL,last_error=NULL WHERE run_id=?1",[run]).map_err(err)?;
        let mut errors = vec![];
        for f in fingerprints {
            crate::resource::background_checkpoint(cancel)?;
            if cancel.is_cancelled() {
                return Err("Envio do catálogo pausado.".into());
            }
            if f.name == "manifest.json" && !errors.is_empty() {
                break;
            }
            conn.execute("INSERT OR IGNORE INTO catalog_backup_files(run_id,name,sha256,bytes)VALUES(?1,?2,?3,?4)",params![run,f.name,f.sha256,f.bytes as i64]).map_err(err)?;
            let (hash,bytes,remote):(String,i64,Option<String>)=conn.query_row("SELECT sha256,bytes,remote_id FROM catalog_backup_files WHERE run_id=?1 AND name=?2",params![run,f.name],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).map_err(err)?;
            if hash != f.sha256 || bytes != f.bytes as i64 {
                return Err("O pacote local mudou depois do início do envio. Os objetos remotos foram preservados.".into());
            }
            let remote = if let Some(id) = remote {
                id
            } else {
                let id = self.allocate_remote_id(http, account)?;
                conn.execute(
                    "UPDATE catalog_backup_files SET remote_id=?3 WHERE run_id=?1 AND name=?2",
                    params![run, f.name, id],
                )
                .map_err(err)?;
                id
            };
            let item = RemoteItem {
                run,
                account,
                snapshot: &snapshot,
                catalog: &catalog,
                name: &f.name,
                parent: &parent,
                remote_id: &remote,
                sha256: &f.sha256,
                bytes: f.bytes,
            };
            if let Err(e) = self.upload_catalog_file(http, item, path, cancel) {
                if cancel.is_cancelled() {
                    return Err(e);
                }
                conn.execute(
                    "UPDATE catalog_backup_files SET last_error=?3 WHERE run_id=?1 AND name=?2",
                    params![run, f.name, e],
                )
                .map_err(err)?;
                errors.push(format!("{}: {e}", f.name));
            }
        }
        if !errors.is_empty() {
            return Err(errors.join("; "));
        }
        Ok(())
    }
    fn upload_catalog_file(
        &self,
        http: &Http,
        item: RemoteItem<'_>,
        path: &Path,
        cancel: &CancellationToken,
    ) -> Result<()> {
        let conn = self.open()?;
        let account = item.account;
        let run = item.run;
        let name = item.name;
        let catalog = item.catalog;
        let parent = item.parent;
        let remote_id = item.remote_id.to_string();
        let mut local =
            media_access::open_media(path.join(name), item.sha256, 0, name.into(), cancel)?;
        if let Some(remote) = self.remote(http, account, &remote_id)? {
            return self.verify_catalog_remote(http, &item, &remote, cancel);
        }
        let bytes = item.bytes;
        let cap_name = format!(
            "catalog-upload-{:x}.dpapi",
            Sha256::digest(format!("{account}:{run}:{name}").as_bytes())
        );
        let mut cap = self
            .read_drive_secret::<Capability>(&cap_name)?
            .filter(|cap| cap.remote_id == remote_id);
        if cap
            .as_ref()
            .is_some_and(|saved| http.session_url(&saved.url).is_err())
        {
            return Err("A sessão salva de upload tem um destino inválido.".into());
        }
        let metadata = serde_json::json!({"id":remote_id,"name":name,"parents":[parent],"mimeType":"application/octet-stream","appProperties":{"luminaCatalog":catalog,"luminaRole":"catalog","luminaBackup":item.snapshot,"luminaSha256":item.sha256}});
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
                    "UPDATE catalog_backup_files SET acknowledged=?3 WHERE run_id=?1 AND name=?2",
                    params![run, name, offset as i64],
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
                    conn.execute("UPDATE catalog_backup_files SET acknowledged=?3 WHERE run_id=?1 AND name=?2",params![run,name,offset as i64]).map_err(err)?;
                }
                if offset == bytes {
                    break;
                }
            }
        }
        let remote = self
            .remote(http, account, &remote_id)?
            .ok_or("O arquivo enviado ainda não pôde ser conferido no Drive.")?;
        self.verify_catalog_remote(http, &item, &remote, cancel)
    }
    fn verify_catalog_remote(
        &self,
        http: &Http,
        item: &RemoteItem<'_>,
        remote: &Remote,
        cancel: &CancellationToken,
    ) -> Result<()> {
        let account = item.account;
        let parent = item.parent;
        let name = item.name;
        let catalog = item.catalog;
        if remote.id != item.remote_id
            || remote
                .app_properties
                .get("luminaBackup")
                .map(String::as_str)
                != Some(item.snapshot)
            || remote.trashed
            || remote.name != name
            || remote.parents != [parent]
            || remote.mime_type != "application/octet-stream"
            || remote
                .app_properties
                .get("luminaCatalog")
                .map(String::as_str)
                != Some(catalog)
            || remote.app_properties.get("luminaRole").map(String::as_str) != Some("catalog")
            || remote.size.as_deref().and_then(|v| v.parse::<i64>().ok()) != Some(item.bytes as i64)
        {
            return Err("O arquivo remoto foi alterado ou não corresponde ao conteúdo aprovado. Nenhum arquivo foi substituído.".into());
        }
        let version = remote
            .version
            .as_ref()
            .filter(|s| !s.is_empty())
            .ok_or("O Drive não informou a versão do arquivo para a conferência.")?;
        if let Some(hash) = &remote.sha256_checksum {
            if !hash.eq_ignore_ascii_case(item.sha256) {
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
                if seen > item.bytes {
                    return Err("A cópia remota contém mais bytes que o arquivo esperado.".into());
                }
                hash.update(&buffer[..n]);
            }
            if seen != item.bytes || format!("{:x}", hash.finalize()) != item.sha256 {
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
            || after.app_properties != remote.app_properties
            || after.mime_type != remote.mime_type
        {
            return Err("A cópia remota mudou durante a conferência. Confira novamente.".into());
        }
        let conn = self.open()?;
        conn.execute("UPDATE catalog_backup_files SET verified_at=?3,remote_version=?4,acknowledged=?5,last_error=NULL WHERE run_id=?1 AND name=?2 AND remote_id=?6",params![item.run,name,now(),version,item.bytes as i64,remote.id]).map_err(err)?;
        Ok(())
    }
}
