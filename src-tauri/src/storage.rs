use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
};

fn replacement_path(destination: &Path) -> PathBuf {
    destination.with_extension(format!(
        "{}.lumina-replacement",
        destination
            .extension()
            .and_then(|value| value.to_str())
            .unwrap_or("tmp")
    ))
}

#[cfg(windows)]
fn move_file_with_retry(source: &Path, destination: &Path, replace: bool) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    use std::{thread, time::Duration};
    use windows_sys::Win32::Storage::FileSystem::{
        MoveFileExW, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH,
    };
    let source = source
        .as_os_str()
        .encode_wide()
        .chain(Some(0))
        .collect::<Vec<_>>();
    let destination = destination
        .as_os_str()
        .encode_wide()
        .chain(Some(0))
        .collect::<Vec<_>>();
    let flags = MOVEFILE_WRITE_THROUGH
        | if replace {
            MOVEFILE_REPLACE_EXISTING
        } else {
            0
        };
    for attempt in 0..12 {
        let result = unsafe { MoveFileExW(source.as_ptr(), destination.as_ptr(), flags) };
        if result != 0 {
            return Ok(());
        }
        let error = std::io::Error::last_os_error();
        let transient = matches!(error.raw_os_error(), Some(5 | 32 | 33));
        if !transient || attempt == 11 {
            return Err(error.to_string());
        }
        thread::sleep(Duration::from_millis(25u64 << attempt.min(4)));
    }
    unreachable!()
}

#[cfg(windows)]
pub fn replace_file(source: &Path, destination: &Path) -> Result<(), String> {
    move_file_with_retry(source, destination, true)
}

#[cfg(windows)]
pub fn promote_file(source: &Path, destination: &Path) -> Result<(), String> {
    move_file_with_retry(source, destination, false)
}

#[cfg(not(windows))]
pub fn replace_file(source: &Path, destination: &Path) -> Result<(), String> {
    fs::rename(source, destination).map_err(|error| error.to_string())
}

#[cfg(not(windows))]
pub fn promote_file(source: &Path, destination: &Path) -> Result<(), String> {
    fs::rename(source, destination).map_err(|error| error.to_string())
}

pub fn atomic_write(destination: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = destination.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let temporary = replacement_path(destination);
    let mut file = File::create(&temporary).map_err(|e| e.to_string())?;
    file.write_all(bytes).map_err(|e| e.to_string())?;
    file.sync_all().map_err(|e| e.to_string())?;
    replace_file(&temporary, destination)
}
pub fn sha256(path: &Path) -> Result<String, String> {
    sha256_cancel(path, None)
}
pub fn sha256_cancel(
    path: &Path,
    cancel: Option<&crate::process::CancellationToken>,
) -> Result<String, String> {
    crate::limits::ensure_supported_file(path)?;
    let mut file = File::open(path).map_err(|e| e.to_string())?;
    sha256_handle(&mut file, cancel)
}

/// Hash the same read-only handle later used for playback, avoiding a second
/// open of a path that may have been replaced in the meantime.
pub fn sha256_handle(
    file: &mut File,
    cancel: Option<&crate::process::CancellationToken>,
) -> Result<String, String> {
    crate::limits::ensure_supported_size(file.metadata().map_err(|e| e.to_string())?.len())?;
    file.seek(SeekFrom::Start(0)).map_err(|e| e.to_string())?;
    let mut hash = Sha256::new();
    let mut buffer = vec![0u8; 8 * 1024 * 1024];
    loop {
        if cancel.is_some_and(|token| token.is_cancelled()) {
            return Err("JOB_CANCELED".into());
        }
        let read = file.read(&mut buffer).map_err(|e| e.to_string())?;
        if read == 0 {
            break;
        }
        hash.update(&buffer[..read])
    }
    Ok(format!("{:x}", hash.finalize()))
}
pub fn copy_verified(source: &Path, destination: &Path, expected: &str) -> Result<(), String> {
    let temp = destination.with_extension(format!(
        "{}.lumina-part",
        destination
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("tmp")
    ));
    copy_verified_via(source, destination, &temp, expected)
}
pub fn copy_verified_via(
    source: &Path,
    destination: &Path,
    temp: &Path,
    expected: &str,
) -> Result<(), String> {
    copy_verified_via_staged(source, destination, temp, expected, |_| {})
}
pub fn copy_verified_via_staged<F: FnMut(&str)>(
    source: &Path,
    destination: &Path,
    temp: &Path,
    expected: &str,
    mut on_stage: F,
) -> Result<(), String> {
    crate::limits::ensure_supported_file(source)?;
    if let Some(parent) = destination.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?
    }
    if let Some(parent) = temp.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?
    }
    if destination.exists() && sha256(destination)? == expected {
        let _ = fs::remove_file(temp);
        return Ok(());
    }
    let mut input = File::open(source).map_err(|e| e.to_string())?;
    let mut output = File::create(temp).map_err(|e| e.to_string())?;
    std::io::copy(&mut input, &mut output).map_err(|e| e.to_string())?;
    output.flush().map_err(|e| e.to_string())?;
    output.sync_all().map_err(|e| e.to_string())?;
    on_stage("verification");
    if sha256(temp)? != expected {
        let _ = fs::remove_file(temp);
        return Err("A verificação SHA-256 da cópia falhou".into());
    }
    if destination.exists() {
        if sha256(destination)? == expected {
            let _ = fs::remove_file(temp);
            return Ok(());
        }
        return Err("O destino já contém outro arquivo".into());
    }
    on_stage("promotion");
    promote_file(temp, destination)?;
    preserve_modified_time(source, destination)?;
    Ok(())
}

/// Keep the source filesystem modification time on the verified physical copy.
/// The catalog capture date remains authoritative for the gallery timeline.
pub fn preserve_modified_time(source: &Path, destination: &Path) -> Result<(), String> {
    let metadata = fs::metadata(source).map_err(|e| e.to_string())?;
    let modified = filetime::FileTime::from_last_modification_time(&metadata);
    filetime::set_file_mtime(destination, modified).map_err(|e| e.to_string())
}
pub fn copy_hash_to_temp_verified(
    source: &Path,
    temp: &Path,
    cancel: Option<&crate::process::CancellationToken>,
) -> Result<String, String> {
    crate::limits::ensure_supported_file(source)?;
    if let Some(parent) = temp.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?
    }
    let mut input = File::open(source).map_err(|e| e.to_string())?;
    let mut output = File::create(temp).map_err(|e| e.to_string())?;
    let mut digest = Sha256::new();
    let mut buffer = vec![0u8; 8 * 1024 * 1024];
    loop {
        if cancel.is_some_and(|x| x.is_cancelled()) {
            let _ = fs::remove_file(temp);
            return Err("JOB_CANCELED".into());
        }
        let read = input.read(&mut buffer).map_err(|e| e.to_string())?;
        if read == 0 {
            break;
        }
        digest.update(&buffer[..read]);
        output
            .write_all(&buffer[..read])
            .map_err(|e| e.to_string())?;
    }
    output.flush().map_err(|e| e.to_string())?;
    output.sync_all().map_err(|e| e.to_string())?;
    let source_hash = format!("{:x}", digest.finalize());
    if sha256_cancel(temp, cancel)? != source_hash {
        let _ = fs::remove_file(temp);
        return Err("A verificação SHA-256 da cópia falhou".into());
    }
    Ok(source_hash)
}
#[cfg(test)]
pub fn promote_verified_temp(
    temp: &Path,
    destination: &Path,
    expected: &str,
) -> Result<(), String> {
    if sha256(temp)? != expected {
        return Err("O temporário verificado foi alterado".into());
    }
    if let Some(parent) = destination.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?
    }
    if destination.exists() {
        if sha256(destination)? == expected {
            let _ = fs::remove_file(temp);
            return Ok(());
        }
        return Err("O destino já contém outro arquivo".into());
    }
    promote_file(temp, destination)
}

pub fn promote_preverified_temp(
    temp: &Path,
    destination: &Path,
    expected: &str,
) -> Result<(), String> {
    if let Some(parent) = destination.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?
    }
    if destination.exists() {
        if sha256(destination)? == expected {
            let _ = fs::remove_file(temp);
            return Ok(());
        }
        return Err("O destino já contém outro arquivo".into());
    }
    promote_file(temp, destination)
}
pub fn safe_destination(
    dir: &Path,
    filename: &str,
    source: &Path,
    hash: &str,
) -> Result<std::path::PathBuf, String> {
    let mut destination = dir.join(filename);
    if destination.exists() && sha256(&destination).ok().as_deref() != Some(hash) {
        let stem = source
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("media");
        let extension = source.extension().and_then(|s| s.to_str()).unwrap_or("bin");
        destination = dir.join(format!("{}-{}.{}", stem, &hash[..8], extension))
    }
    Ok(destination)
}
pub fn human_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = bytes as f64;
    let mut unit = 0usize;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

#[cfg(test)]
pub fn ensure_space(required: u64, available: u64) -> Result<(), String> {
    if required > available {
        Err(format!(
            "Espaço insuficiente: são necessários {} e existem {} livres",
            human_bytes(required),
            human_bytes(available)
        ))
    } else {
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;
    #[test]
    fn destination_collision_is_stable() {
        let root = std::env::temp_dir().join(Uuid::new_v4().to_string());
        fs::create_dir_all(&root).unwrap();
        let source = root.join("same.jpg");
        fs::write(root.join("x.jpg"), b"a").unwrap();
        fs::write(&source, b"b").unwrap();
        let result = safe_destination(&root, "x.jpg", &source, &sha256(&source).unwrap()).unwrap();
        let expected = format!("same-{}.jpg", &sha256(&source).unwrap()[..8]);
        assert_eq!(
            result.file_name().and_then(|value| value.to_str()),
            Some(expected.as_str())
        );
        fs::remove_dir_all(root).unwrap()
    }
    #[test]
    fn rejects_insufficient_space_before_copy() {
        let error = ensure_space(101, 100).unwrap_err();
        assert!(error.contains("101 B"));
        assert!(ensure_space(100, 100).is_ok());
    }
    #[test]
    fn hashes_while_copying_and_promotes_only_verified_bytes() {
        let root = std::env::temp_dir().join(Uuid::new_v4().to_string());
        fs::create_dir_all(&root).unwrap();
        let source = root.join("source.bin");
        let temp = root.join("temp.part");
        let destination = root.join("final.bin");
        fs::write(&source, vec![7u8; 1024 * 1024]).unwrap();
        let hash = copy_hash_to_temp_verified(&source, &temp, None).unwrap();
        assert_eq!(hash, sha256(&source).unwrap());
        promote_verified_temp(&temp, &destination, &hash).unwrap();
        assert_eq!(fs::read(destination).unwrap(), fs::read(source).unwrap());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn verified_copy_preserves_the_source_modification_time() {
        let root = std::env::temp_dir().join(Uuid::new_v4().to_string());
        fs::create_dir_all(&root).unwrap();
        let source = root.join("original.jpg");
        let destination = root.join("copy.jpg");
        fs::write(&source, b"original").unwrap();
        let expected = filetime::FileTime::from_unix_time(1_530_000_000, 0);
        filetime::set_file_mtime(&source, expected).unwrap();
        copy_verified(&source, &destination, &sha256(&source).unwrap()).unwrap();
        let actual =
            filetime::FileTime::from_last_modification_time(&fs::metadata(&destination).unwrap());
        assert_eq!(actual.unix_seconds(), expected.unix_seconds());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn promotes_a_preverified_temporary_without_changing_its_bytes() {
        let root = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        fs::create_dir_all(&root).unwrap();
        let source = root.join("source.raw");
        let temp = root.join("copy.part");
        let destination = root.join("final.raw");
        fs::write(&source, b"verified-content").unwrap();
        let hash = copy_hash_to_temp_verified(&source, &temp, None).unwrap();
        promote_preverified_temp(&temp, &destination, &hash).unwrap();
        assert_eq!(fs::read(destination).unwrap(), b"verified-content");
        assert!(!temp.exists());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn atomic_metadata_write_replaces_the_complete_previous_version() {
        let root = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        fs::create_dir_all(&root).unwrap();
        let destination = root.join("manifest.json");
        atomic_write(&destination, br#"{"version":1,"entries":["old"]}"#).unwrap();
        atomic_write(
            &destination,
            br#"{"version":1,"entries":["new","complete"]}"#,
        )
        .unwrap();
        let bytes = fs::read(&destination).unwrap();
        assert_eq!(bytes, br#"{"version":1,"entries":["new","complete"]}"#);
        assert!(!replacement_path(&destination).exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn promotion_waits_for_a_transient_windows_file_lock() {
        use std::os::windows::fs::OpenOptionsExt;
        use std::time::{Duration, Instant};

        let root = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        fs::create_dir_all(&root).unwrap();
        let temporary = root.join("preview.part");
        let destination = root.join("preview.jpg");
        fs::write(&temporary, b"preview").unwrap();
        let locked = fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(&temporary)
            .unwrap();
        let release = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(150));
            drop(locked);
        });
        let started = Instant::now();
        promote_file(&temporary, &destination).unwrap();
        release.join().unwrap();
        assert!(started.elapsed() >= Duration::from_millis(100));
        assert_eq!(fs::read(destination).unwrap(), b"preview");
        fs::remove_dir_all(root).unwrap();
    }
}
