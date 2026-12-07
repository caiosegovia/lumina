use super::*;
use crate::{
    limits, media, media_protocol,
    source_media::{self, Inspection},
};
use std::{
    io::{Read, Seek, SeekFrom},
    time::SystemTime,
};

pub(super) struct Reader {
    file: File,
    bytes: u64,
    modified: SystemTime,
    mime: String,
}
pub(super) struct Resolved {
    pub(super) file: File,
    pub(super) path: PathBuf,
    extension: String,
    occurrence: i64,
    source_name: String,
    bytes: u64,
    modified: SystemTime,
}
type ProtocolPayload = (Vec<u8>, String, Option<(u64, u64, u64)>);

pub(super) fn open_media(
    path: PathBuf,
    expected: &str,
    occurrence: i64,
    source_name: String,
    cancel: &CancellationToken,
) -> Result<Resolved> {
    let mut options = FileOptions::new();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        options.share_mode(windows_sys::Win32::Storage::FileSystem::FILE_SHARE_READ);
    }
    let mut file = options.open(&path).map_err(err)?;
    let before = file.metadata().map_err(err)?;
    let _io = crate::resource::io_cancel(crate::resource::Priority::Interactive, cancel)?;
    let actual = storage::sha256_handle(&mut file, Some(cancel))?;
    let current = file.metadata().map_err(err)?;
    if actual != expected
        || before.len() != current.len()
        || before.modified().map_err(err)? != current.modified().map_err(err)?
    {
        return Err("O arquivo mudou desde a análise. Confira a fonte ou a cópia do acervo antes de abrir esta mídia.".into());
    }
    let extension = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    Ok(Resolved {
        file,
        path,
        extension,
        occurrence,
        source_name,
        bytes: current.len(),
        modified: current.modified().map_err(err)?,
    })
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreparedPreview {
    pub inspection: Inspection,
    pub kind: Option<String>,
    pub ticket: Option<String>,
    pub source_name: Option<String>,
    pub unavailable_reason: Option<String>,
}

impl Workspace {
    fn cache_root(&self) -> PathBuf {
        self.root
            .join("cache")
            .join(format!("source-v{}", source_media::CACHE_VERSION))
    }

    pub(super) fn resolve_content(&self, id: i64, cancel: &CancellationToken) -> Result<Resolved> {
        let conn = self.open()?;
        let expected: String = conn
            .query_row("SELECT sha256 FROM contents WHERE id=?1", [id], |r| {
                r.get(0)
            })
            .map_err(err)?;
        let archived = super::archive::archive_media(&conn, id).and_then(|entry| {
            entry
                .map(|(path, name)| open_media(path, &expected, 0, name, cancel))
                .transpose()
        });
        let archive_error = match archived {
            Ok(Some(found)) => return Ok(found),
            Ok(None) => None,
            Err(error) => Some(error),
        };
        let mut after = 0;
        let mut reason =
            "Nenhuma cópia disponível deste conteúdo. Conecte uma fonte e atualize a análise."
                .to_string();
        loop {
            let mut stmt=conn.prepare("SELECT f.id,f.path,s.path,s.volume_id,s.name FROM source_files f JOIN source_roots s ON s.id=f.source_id WHERE f.content_id=?1 AND f.state='observed' AND f.id>?2 ORDER BY f.id LIMIT 50").map_err(err)?;
            let rows = stmt
                .query_map(params![id, after], |r| {
                    Ok((
                        r.get::<_, i64>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, String>(3)?,
                        r.get::<_, String>(4)?,
                    ))
                })
                .map_err(err)?
                .collect::<std::result::Result<Vec<_>, _>>()
                .map_err(err)?;
            if rows.is_empty() {
                return Err(if let Some(error) = archive_error {
                    format!(
                        "Não foi possível abrir a cópia do acervo: {error}. Nas fontes: {reason}"
                    )
                } else {
                    reason
                });
            }
            for (occurrence, path, root, volume_id, source_name) in rows {
                after = occurrence;
                if cancel.is_cancelled() {
                    return Err("JOB_CANCELED".into());
                }
                let resolved = (|| {
                    let root = canonical_root(Path::new(&root))?;
                    if volume::identify(&root)?.id != volume_id {
                        return Err(
                            "A unidade conectada não corresponde à fonte cadastrada.".into()
                        );
                    }
                    let path = PathBuf::from(path);
                    if !canonical_root(path.parent().ok_or("Caminho inválido")?)?.starts_with(&root)
                        || is_link(&fs::symlink_metadata(&path).map_err(err)?)
                    {
                        return Err("O arquivo saiu do escopo autorizado ou virou um link.".into());
                    }
                    open_media(path, &expected, occurrence, source_name, cancel)
                })();
                match resolved {
                    Ok(found) => return Ok(found),
                    Err(error) => reason = error,
                }
            }
        }
    }

    pub(super) fn inspect_content(
        &self,
        id: i64,
        cancel: &CancellationToken,
    ) -> Result<Inspection> {
        let _work = self.media_gate.lock().map_err(err)?;
        if cancel.is_cancelled() {
            return Err("JOB_CANCELED".into());
        }
        let conn = self.open()?;
        let cached: Option<(String, i64)> = conn
            .query_row(
                "SELECT report_json,version FROM content_media WHERE content_id=?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(err)?;
        let mut historical = None;
        if let Some((json, version)) = cached {
            let mut report: Inspection = serde_json::from_str(&json).map_err(err)?;
            let original = serde_json::to_string(&report).map_err(err)?;
            super::metadata_edits::restore_base(&conn, id, &mut report)?;
            super::takeout::enrich(&conn, id, &mut report)?;
            if version == source_media::VERSION
                && report.state != "unknown"
                && report.preview_state != "error"
                && (report.preview_state != "ready"
                    || self.cached_media_file(id, "thumbnail").is_ok())
            {
                super::metadata_edits::apply(&conn, id, &mut report)?;
                let effective = serde_json::to_string(&report).map_err(err)?;
                if original != effective {
                    conn.execute(
                        "UPDATE content_media SET report_json=?2 WHERE content_id=?1",
                        params![id, effective],
                    )
                    .map_err(err)?;
                }
                return Ok(report);
            }
            historical = Some(report);
        }
        let resolved = match self.resolve_content(id, cancel) {
            Ok(found) => found,
            Err(error) => {
                if cancel.is_cancelled() {
                    return Err(error);
                }
                if let Some(mut report) = historical {
                    super::metadata_edits::apply(&conn, id, &mut report)?;
                    return Ok(report);
                }
                return Err(error);
            }
        };
        let sha: String = conn
            .query_row("SELECT sha256 FROM contents WHERE id=?1", [id], |r| {
                r.get(0)
            })
            .map_err(err)?;
        let mut report = source_media::inspect(
            &resolved.path,
            &resolved.extension,
            &sha,
            &self.cache_root(),
            resolved.occurrence,
            cancel,
        )?;
        if let Some(previous) = historical.as_ref() {
            report.preserve_metadata(previous);
        }
        super::takeout::enrich(&conn, id, &mut report)?;
        super::metadata_edits::apply(&conn, id, &mut report)?;
        if cancel.is_cancelled() {
            return Err("JOB_CANCELED".into());
        }
        let after = resolved.file.metadata().map_err(err)?;
        if after.len() != resolved.bytes || after.modified().map_err(err)? != resolved.modified {
            return Err("O arquivo mudou durante a leitura.".into());
        }
        conn.execute("INSERT INTO content_media(content_id,version,family,state,preview_state,report_json,inspected_at)VALUES(?1,?2,?3,?4,?5,?6,?7)ON CONFLICT(content_id)DO UPDATE SET version=excluded.version,family=excluded.family,state=excluded.state,preview_state=excluded.preview_state,report_json=excluded.report_json,inspected_at=excluded.inspected_at",params![id,source_media::VERSION,report.family,report.state,report.preview_state,serde_json::to_string(&report).map_err(err)?,report.inspected_at]).map_err(err)?;
        Ok(report)
    }

    pub fn prepare_preview(&self, id: i64) -> Result<PreparedPreview> {
        let _flight = self
            .preview_gate
            .try_lock()
            .map_err(|_| "PREVIEW_BUSY".to_string())?;
        let cancel = CancellationToken::default();
        let report = self.inspect_content(id, &cancel)?;
        let _work = self.media_gate.lock().map_err(err)?;
        let mut result = PreparedPreview {
            inspection: report,
            kind: None,
            ticket: None,
            source_name: None,
            unavailable_reason: None,
        };
        if result.inspection.state == "invalid" {
            result.unavailable_reason=Some("Não há prévia: foram encontrados indícios de mídia inválida. O arquivo foi preservado.".into());
            return Ok(result);
        }
        let resolved = match self.resolve_content(id, &cancel) {
            Ok(found) => found,
            Err(error) => {
                result.unavailable_reason = Some(error);
                return Ok(result);
            }
        };
        result.source_name = Some(resolved.source_name);
        if result.inspection.family == "video" {
            let mime = match resolved.extension.as_str() {
                "mp4" | "m4v" => "video/mp4",
                "mov" | "qt" => "video/quicktime",
                "webm" => "video/webm",
                _ => "application/octet-stream",
            };
            let meta = resolved.file.metadata().map_err(err)?;
            let ticket = Uuid::new_v4().to_string();
            let mut readers = self.readers.lock().map_err(err)?;
            while readers.len() >= 8 {
                readers.pop_front();
            }
            readers.push_back((
                ticket.clone(),
                Reader {
                    file: resolved.file,
                    bytes: meta.len(),
                    modified: meta.modified().map_err(err)?,
                    mime: mime.into(),
                },
            ));
            result.ticket = Some(ticket);
            result.kind = Some("video".into());
        } else {
            let conn = self.open()?;
            let sha: String = conn
                .query_row("SELECT sha256 FROM contents WHERE id=?1", [id], |r| {
                    r.get(0)
                })
                .map_err(err)?;
            match media::source_preview_file(
                &resolved.path,
                &resolved.extension,
                &self.cache_root().join("viewer"),
                &sha,
                &cancel,
            ) {
                Ok(_) => result.kind = Some("image".into()),
                Err(error) => {
                    result.unavailable_reason = Some(format!(
                        "Prévia indisponível: {error}. Isso não altera o resultado da validação."
                    ))
                }
            }
        }
        Ok(result)
    }

    pub fn release_preview(&self, ticket: &str) -> Result<()> {
        self.readers
            .lock()
            .map_err(err)?
            .retain(|(key, _)| key != ticket);
        Ok(())
    }

    pub(super) fn cached_media_file(&self, id: i64, kind: &str) -> Result<PathBuf> {
        let conn = self.open()?;
        let sha: String = conn
            .query_row("SELECT sha256 FROM contents WHERE id=?1", [id], |r| {
                r.get(0)
            })
            .map_err(err)?;
        if sha.len() != 64 || !sha.bytes().all(|c| c.is_ascii_hexdigit()) {
            return Err("Hash inválido no catálogo.".into());
        }
        let path = match kind {
            "thumbnail" => media::thumbnail_path(&self.cache_root(), &sha),
            "preview" => self.cache_root().join("viewer").join(format!("{sha}.jpg")),
            _ => return Err("Recurso de mídia inválido.".into()),
        };
        if !path.is_file() {
            return Err("Prévia ainda não preparada.".into());
        }
        Ok(path)
    }

    /// Protocol requests only read prepared cache/handles. They never enumerate
    /// sources, hash originals or start a decoder on the WebView request thread.
    pub fn media_response(
        &self,
        request: &tauri::http::Request<Vec<u8>>,
    ) -> tauri::http::Response<Vec<u8>> {
        let response = (|| -> Result<ProtocolPayload> {
            let parts: Vec<_> = request
                .uri()
                .path()
                .trim_start_matches('/')
                .split('/')
                .collect();
            if parts.len() != 2 {
                return Err("Recurso inválido".into());
            }
            if parts[0] != "video" {
                let id = parts[1].parse::<i64>().map_err(err)?;
                return Ok((
                    limits::read_protocol_file(&self.cached_media_file(id, parts[0])?)?,
                    "image/jpeg".into(),
                    None,
                ));
            }
            let mut readers = self.readers.lock().map_err(err)?;
            let reader = readers
                .iter_mut()
                .find(|(key, _)| key == parts[1])
                .map(|(_, r)| r)
                .ok_or("Reprodução não preparada ou já encerrada")?;
            let meta = reader.file.metadata().map_err(err)?;
            if meta.len() != reader.bytes || meta.modified().map_err(err)? != reader.modified {
                return Err("O arquivo mudou. Atualize a análise.".into());
            }
            let range = media_protocol::parse_bounded_range(
                request.headers().get("Range").and_then(|v| v.to_str().ok()),
                reader.bytes,
                limits::MAX_PROTOCOL_RESPONSE_BYTES,
            )?
            .ok_or("Arquivo vazio")?;
            reader
                .file
                .seek(SeekFrom::Start(range.start))
                .map_err(err)?;
            let mut bytes = vec![0; range.len() as usize];
            reader.file.read_exact(&mut bytes).map_err(err)?;
            Ok((
                bytes,
                reader.mime.clone(),
                Some((range.start, range.end, reader.bytes)),
            ))
        })();
        match response {
            Ok((bytes, mime, range)) => {
                let mut builder = tauri::http::Response::builder()
                    .status(if range.is_some() { 206 } else { 200 })
                    .header("Content-Type", mime)
                    .header("Content-Length", bytes.len().to_string())
                    .header("Cache-Control", "no-store");
                if let Some((start, end, total)) = range {
                    builder = builder
                        .header("Accept-Ranges", "bytes")
                        .header("Content-Range", format!("bytes {start}-{end}/{total}"));
                }
                builder.body(bytes).unwrap()
            }
            Err(error) => tauri::http::Response::builder()
                .status(if error.starts_with("RANGE_") {
                    416
                } else {
                    404
                })
                .header("Content-Type", "text/plain; charset=utf-8")
                .header("Cache-Control", "no-store")
                .body(error.into_bytes())
                .unwrap(),
        }
    }
}
