use crate::process::CancellationToken;
use std::{fs, path::PathBuf};
use walkdir::DirEntry;

pub struct ScannedFile {
    pub path: PathBuf,
    pub extension: String,
    pub metadata: fs::Metadata,
}

/// Fail closed before reconciliation: an unreadable subtree is not evidence
/// that previously observed files disappeared. Callers persist the job error.
pub fn collect_media(
    entries: impl IntoIterator<Item = Result<DirEntry, walkdir::Error>>,
    cancel: &CancellationToken,
) -> Result<(Vec<ScannedFile>, i64), String> {
    let mut files = Vec::new();
    let mut excluded = 0;
    for entry in entries {
        if cancel.is_cancelled() {
            return Err("JOB_CANCELED".into());
        }
        let entry = entry.map_err(|error| format!("Inventário incompleto: não foi possível ler uma pasta da fonte: {error}. Nenhuma ausência foi confirmada; confira o acesso e tente novamente."))?;
        if !entry.file_type().is_file() {
            continue;
        }
        let extension = entry
            .path()
            .extension()
            .and_then(|value| value.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !crate::pipeline::MEDIA.contains(&extension.as_str()) {
            excluded += 1;
            continue;
        }
        let metadata = entry.metadata().map_err(|error| format!("Inventário incompleto: não foi possível ler o arquivo {}: {error}. Confira a unidade e tente novamente.", entry.path().display()))?;
        files.push(ScannedFile {
            path: entry.into_path(),
            extension,
            metadata,
        });
    }
    Ok((files, excluded))
}

#[cfg(test)]
mod tests {
    use super::*;
    use walkdir::WalkDir;

    #[test]
    fn a_partial_walk_is_never_accepted_as_a_complete_inventory() {
        let root = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        fs::create_dir_all(&root).unwrap();
        let media = root.join("photo.jpg");
        fs::write(&media, b"preserved").unwrap();
        let entries = WalkDir::new(&root)
            .into_iter()
            .chain(WalkDir::new(root.join("unreadable")));
        let error = collect_media(entries, &CancellationToken::default())
            .err()
            .unwrap();
        assert!(error.contains("Inventário incompleto"));
        assert_eq!(fs::read(&media).unwrap(), b"preserved");
        fs::remove_dir_all(root).unwrap();
    }
}
