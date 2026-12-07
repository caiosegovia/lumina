use crate::{
    catalog,
    models::{CacheResult, LibraryConfig, ThumbnailAudit},
    process::{self, CancellationToken, ProcessErrorKind, ProcessSpec},
};
#[cfg(test)]
use base64::Engine;
use image::ImageReader;
use rusqlite::{params, OptionalExtension};
use serde::Serialize;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicI64, AtomicU8, Ordering},
    time::Duration,
};

const MAX_EMBEDDED_PREVIEW_BYTES: usize = crate::limits::MAX_PROCESS_STREAM_BYTES;
const MAX_DECODED_EDGE: u32 = 32_768;
const MAX_DECODED_BYTES: u64 = 256 * 1024 * 1024;

fn decode_bounded<R: std::io::BufRead + std::io::Seek>(
    reader: R,
) -> Result<image::DynamicImage, String> {
    let mut reader = ImageReader::new(reader)
        .with_guessed_format()
        .map_err(|error| error.to_string())?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MAX_DECODED_EDGE);
    limits.max_image_height = Some(MAX_DECODED_EDGE);
    limits.max_alloc = Some(MAX_DECODED_BYTES);
    reader.limits(limits);
    reader.decode().map_err(|error| error.to_string())
}

pub const THUMBNAIL_VERSION: i64 = 3;
pub const VIEWER_PREVIEW_VERSION: i64 = 2;
const VIEWER_PREVIEW_EDGE: u32 = 2560;
const VIEWER_CACHE_LIMIT_BYTES: u64 = 2 * 1024 * 1024 * 1024;
const INTERNAL_IMAGE: &[&str] = &["jpg", "jpeg", "png", "gif", "webp", "tif", "tiff", "bmp"];
static REPAIR_RUNNING: AtomicU8 = AtomicU8::new(0);
static REPAIR_PROCESSED: AtomicI64 = AtomicI64::new(0);
static REPAIR_TOTAL: AtomicI64 = AtomicI64::new(0);
static REPAIR_REGENERATED: AtomicI64 = AtomicI64::new(0);
static REPAIR_FAILED: AtomicI64 = AtomicI64::new(0);

pub fn repair_progress() -> crate::models::ThumbnailRepairProgress {
    crate::models::ThumbnailRepairProgress {
        running: REPAIR_RUNNING.load(Ordering::Relaxed) == 1,
        processed: REPAIR_PROCESSED.load(Ordering::Relaxed),
        total: REPAIR_TOTAL.load(Ordering::Relaxed),
        regenerated: REPAIR_REGENERATED.load(Ordering::Relaxed),
        failed: REPAIR_FAILED.load(Ordering::Relaxed),
    }
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ValidationState {
    Valid,
    ValidWithoutPreview,
    UnsupportedFormat,
    Corrupted,
    Unreadable,
    Timeout,
    MissingDependency,
}
impl ValidationState {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Valid => "valid",
            Self::ValidWithoutPreview => "valid_without_preview",
            Self::UnsupportedFormat => "unsupported_format",
            Self::Corrupted => "corrupted",
            Self::Unreadable => "unreadable",
            Self::Timeout => "timeout",
            Self::MissingDependency => "missing_dependency",
        }
    }
    pub fn accepted(&self) -> bool {
        matches!(self, Self::Valid | Self::ValidWithoutPreview)
    }
}
#[derive(Debug, Clone, Serialize)]
pub struct ValidationResult {
    pub state: ValidationState,
    pub tool: String,
    pub details: String,
}

fn process_failure(tool: &str, error: process::ProcessError) -> ValidationResult {
    let state = match error.kind {
        ProcessErrorKind::MissingDependency => ValidationState::MissingDependency,
        ProcessErrorKind::Timeout => ValidationState::Timeout,
        ProcessErrorKind::Canceled => ValidationState::Unreadable,
        _ => ValidationState::Corrupted,
    };
    ValidationResult {
        state,
        tool: tool.into(),
        details: error.message,
    }
}

pub fn validate(path: &Path, extension: &str, cancel: &CancellationToken) -> ValidationResult {
    let file_bytes = fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    if file_bytes == 0 {
        return ValidationResult {
            state: ValidationState::Unreadable,
            tool: "filesystem".into(),
            details: "Arquivo vazio ou ilegível".into(),
        };
    }
    if let Err(details) = crate::limits::ensure_supported_size(file_bytes) {
        return ValidationResult {
            state: ValidationState::UnsupportedFormat,
            tool: "filesystem".into(),
            details,
        };
    }
    let ext = extension.to_ascii_lowercase();
    let format = crate::formats::descriptor(&ext);
    if format.family != crate::formats::MediaFamily::Unknown && !format.preview {
        return ValidationResult {
            state: ValidationState::ValidWithoutPreview,
            tool: "lumina".into(),
            details: format!(
                "{} preservado; esta versÃ£o nÃ£o gera preview",
                format.label
            ),
        };
    }
    if INTERNAL_IMAGE.contains(&ext.as_str()) {
        // Validation remains in-process because it is a hot import path, but
        // unlike the old unbounded decode it now rejects excessive dimensions
        // and allocations before they can exhaust the application.
        let result = fs::File::open(path)
            .map_err(|error| error.to_string())
            .and_then(|file| decode_bounded(std::io::BufReader::new(file)));
        return match result {
            Ok(_) => ValidationResult {
                state: ValidationState::Valid,
                tool: "image".into(),
                details: "Imagem decodificada".into(),
            },
            Err(error) => ValidationResult {
                state: if (error.contains("does not support")
                    || error.contains("Memory limit exceeded")
                    || error.contains("Unsupported"))
                    && crate::formats::descriptor(&ext).family
                        != crate::formats::MediaFamily::Unknown
                {
                    ValidationState::ValidWithoutPreview
                } else {
                    ValidationState::Corrupted
                },
                tool: "image".into(),
                details: error,
            },
        };
    }
    if crate::formats::family(&ext) == crate::formats::MediaFamily::Video {
        let probe = ProcessSpec::new("FFprobe", "ffprobe")
            .args([
                "-v",
                "error",
                "-select_streams",
                "v:0",
                "-show_entries",
                "stream=codec_name,width,height,duration",
                "-of",
                "json",
                path.to_string_lossy().as_ref(),
            ])
            .timeout(Duration::from_secs(30))
            .logical("FFprobe validation");
        if let Err(error) = process::run(probe, cancel) {
            return process_failure("ffprobe", error);
        }
        let decode = ProcessSpec::new("FFmpeg", "ffmpeg")
            .args([
                "-v",
                "error",
                "-i",
                path.to_string_lossy().as_ref(),
                "-frames:v",
                "1",
                "-f",
                "null",
                "-",
            ])
            .timeout(Duration::from_secs(60))
            .logical("FFmpeg frame validation");
        return match process::run(decode, cancel) {
            Ok(_) => ValidationResult {
                state: ValidationState::Valid,
                tool: "ffprobe+ffmpeg".into(),
                details: "Stream e frame decodificados".into(),
            },
            Err(error) => process_failure("ffmpeg", error),
        };
    }
    if crate::formats::family(&ext) == crate::formats::MediaFamily::Raw {
        let spec = ProcessSpec::new("ExifTool", "exiftool")
            .args([
                "-validate",
                "-warning",
                "-error",
                "-json",
                path.to_string_lossy().as_ref(),
            ])
            .timeout(Duration::from_secs(30))
            .logical("ExifTool RAW validation");
        return match process::run(spec, cancel) {
            Ok(out) => {
                let body = String::from_utf8_lossy(&out.stdout);
                let state = if body.contains("Error") {
                    ValidationState::Corrupted
                } else {
                    let preview = ProcessSpec::new("ExifTool", "exiftool")
                        .args(["-b", "-PreviewImage", path.to_string_lossy().as_ref()])
                        .timeout(Duration::from_secs(30))
                        .logical("ExifTool RAW preview");
                    match process::run(preview, cancel) {
                        Ok(value) if !value.stdout.is_empty() => ValidationState::Valid,
                        Ok(_) => ValidationState::ValidWithoutPreview,
                        Err(error) if error.kind == ProcessErrorKind::MissingDependency => {
                            ValidationState::MissingDependency
                        }
                        Err(_) => ValidationState::ValidWithoutPreview,
                    }
                };
                ValidationResult {
                    state,
                    tool: "exiftool".into(),
                    details: format!(
                        "{} · {} ms · {}",
                        out.logical_command,
                        out.duration_ms,
                        process::sanitize(&body)
                    ),
                }
            }
            Err(error) => process_failure("exiftool", error),
        };
    }
    if crate::formats::family(&ext) == crate::formats::MediaFamily::Photo {
        let spec = ProcessSpec::new("FFmpeg", "ffmpeg")
            .args([
                "-v",
                "error",
                "-i",
                path.to_string_lossy().as_ref(),
                "-frames:v",
                "1",
                "-f",
                "null",
                "-",
            ])
            .timeout(Duration::from_secs(45))
            .logical("FFmpeg image validation");
        return match process::run(spec, cancel) {
            Ok(_) => ValidationResult {
                state: ValidationState::Valid,
                tool: "ffmpeg".into(),
                details: "Imagem decodificada por ferramenta compatível".into(),
            },
            Err(error) => process_failure("ffmpeg", error),
        };
    }
    ValidationResult {
        state: ValidationState::UnsupportedFormat,
        tool: "lumina".into(),
        details: format!("Formato .{ext} não suportado"),
    }
}

pub fn thumbnail_path(cache_root: &Path, hash: &str) -> PathBuf {
    cache_root
        .join("thumbnails")
        .join(format!("v{THUMBNAIL_VERSION}"))
        .join(&hash[..2])
        .join(format!("{hash}.jpg"))
}

fn read_orientation(source: &Path, cancel: &CancellationToken) -> u8 {
    if let Ok(file) = fs::File::open(source) {
        let mut reader = std::io::BufReader::new(file);
        if let Ok(metadata) = exif::Reader::new().read_from_container(&mut reader) {
            if let Some(value) = metadata
                .get_field(exif::Tag::Orientation, exif::In::PRIMARY)
                .and_then(|field| field.value.get_uint(0))
                .filter(|value| (1..=8).contains(value))
            {
                return value as u8;
            }
        }
    }
    let extension = source
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if crate::formats::family(&extension) != crate::formats::MediaFamily::Raw {
        return 1;
    }
    process::run(
        ProcessSpec::new("ExifTool", "exiftool")
            .args(["-Orientation#", "-s3", source.to_string_lossy().as_ref()])
            .timeout(Duration::from_secs(10))
            .logical("ExifTool orientation"),
        cancel,
    )
    .ok()
    .and_then(|value| String::from_utf8(value.stdout).ok())
    .and_then(|value| value.trim().parse::<u8>().ok())
    .filter(|value| (1..=8).contains(value))
    .unwrap_or(1)
}

#[cfg(test)]
fn apply_orientation(image: image::DynamicImage, orientation: u8) -> image::DynamicImage {
    match orientation {
        2 => image.fliph(),
        3 => image.rotate180(),
        4 => image.flipv(),
        5 => image.rotate90().fliph(),
        6 => image.rotate90(),
        7 => image.rotate270().fliph(),
        8 => image.rotate270(),
        _ => image,
    }
}

fn ffmpeg_orientation_filter(orientation: u8, edge: u32) -> String {
    let transform = match orientation {
        2 => "hflip,",
        3 => "hflip,vflip,",
        4 => "vflip,",
        5 => "transpose=1,hflip,",
        6 => "transpose=1,",
        7 => "transpose=2,hflip,",
        8 => "transpose=2,",
        _ => "",
    };
    format!("{transform}scale={edge}:{edge}:force_original_aspect_ratio=decrease")
}

/// Normalizes an embedded RAW preview in a disposable FFmpeg process. RAW
/// payloads are untrusted input and must never be decoded in Lumina's process.
fn normalize_embedded_preview(
    input: &Path,
    output: &Path,
    orientation: u8,
    edge: u32,
    cancel: &CancellationToken,
    logical: &str,
) -> Result<(), String> {
    process::run(
        ProcessSpec::new("FFmpeg", "ffmpeg")
            .args([
                "-y",
                "-v",
                "error",
                "-i",
                input.to_string_lossy().as_ref(),
                "-frames:v",
                "1",
                "-vf",
                &ffmpeg_orientation_filter(orientation, edge),
                "-q:v",
                "2",
                "-pix_fmt",
                "yuvj420p",
                "-strict",
                "unofficial",
                output.to_string_lossy().as_ref(),
            ])
            .timeout(Duration::from_secs(45))
            .logical(logical),
        cancel,
    )
    .map(|_| ())
    .map_err(|error| error.message)
}

const RAW_PREVIEW_TAGS: [&str; 4] = [
    "-PreviewImage",
    "-JpgFromRaw",
    "-OtherImage",
    "-ThumbnailImage",
];

fn extract_raw_preview(
    source: &Path,
    cancel: &CancellationToken,
    logical: &str,
) -> Result<(Vec<u8>, &'static str), String> {
    let mut last_error = None;
    for tag in RAW_PREVIEW_TAGS {
        let result = process::run(
            ProcessSpec::new("ExifTool", "exiftool")
                .args(["-b", tag, source.to_string_lossy().as_ref()])
                .timeout(Duration::from_secs(30))
                .logical(format!("{logical} {tag}")),
            cancel,
        );
        match result {
            Ok(value) if value.stdout.len() >= 32 => {
                if value.stdout.len() > MAX_EMBEDDED_PREVIEW_BYTES {
                    last_error = Some(format!(
                        "Preview RAW {tag} excede o limite seguro de {} MiB",
                        MAX_EMBEDDED_PREVIEW_BYTES / 1024 / 1024
                    ));
                    continue;
                }
                return Ok((value.stdout, tag));
            }
            Ok(_) => {}
            Err(error) if error.kind == ProcessErrorKind::MissingDependency => {
                return Err(error.message)
            }
            Err(error) => last_error = Some(error.message),
        }
    }
    Err(last_error.unwrap_or_else(|| "RAW sem preview embarcado compativel".into()))
}

pub fn generate_thumbnail(
    source: &Path,
    extension: &str,
    hash: &str,
    cache_root: &Path,
    cancel: &CancellationToken,
) -> Result<PathBuf, String> {
    crate::limits::ensure_supported_file(source)?;
    let destination = thumbnail_path(cache_root, hash);
    if destination.exists() {
        return Ok(destination);
    }
    if let Some(parent) = destination.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?
    }
    let temporary = destination.with_extension("job-part.jpg");
    let ext = extension.to_ascii_lowercase();
    if INTERNAL_IMAGE.contains(&ext.as_str()) {
        // Isolate raster codecs from the long-lived desktop process. Besides
        // protecting against decoder aborts/OOM, the timeout guarantees that a
        // single pathological image cannot hold the only thumbnail worker.
        process::run(
            ProcessSpec::new("FFmpeg", "ffmpeg")
                .args([
                    "-y",
                    "-v",
                    "error",
                    "-i",
                    source.to_string_lossy().as_ref(),
                    "-frames:v",
                    "1",
                    "-vf",
                    "scale=640:640:force_original_aspect_ratio=decrease",
                    "-q:v",
                    "3",
                    "-pix_fmt",
                    "yuvj420p",
                    "-strict",
                    "unofficial",
                    temporary.to_string_lossy().as_ref(),
                ])
                .timeout(Duration::from_secs(45))
                .logical("FFmpeg raster thumbnail"),
            cancel,
        )
        .map_err(|error| error.message)?;
    } else if crate::formats::family(&ext) == crate::formats::MediaFamily::Raw {
        let (preview, _tag) = extract_raw_preview(source, cancel, "ExifTool RAW thumbnail")?;
        let preview_path = temporary.with_extension("preview.jpg");
        fs::write(&preview_path, &preview).map_err(|e| e.to_string())?;
        let orientation = read_orientation(source, cancel);
        let result = normalize_embedded_preview(
            &preview_path,
            &temporary,
            orientation,
            640,
            cancel,
            "FFmpeg embedded RAW thumbnail",
        );
        let _ = fs::remove_file(preview_path);
        result?;
    } else {
        let mut args = vec!["-y".to_string(), "-v".into(), "error".into()];
        if crate::formats::family(&ext) == crate::formats::MediaFamily::Video {
            // The first decodable frame also covers sub-second clips. Seeking
            // to one second made valid short videos produce no thumbnail.
            args.extend(["-ss".into(), "0".into()])
        }
        args.extend([
            "-i".into(),
            source.to_string_lossy().into_owned(),
            "-frames:v".into(),
            "1".into(),
            "-vf".into(),
            "scale=640:640:force_original_aspect_ratio=decrease".into(),
            "-pix_fmt".into(),
            "yuvj420p".into(),
            "-strict".into(),
            "unofficial".into(),
            temporary.to_string_lossy().into_owned(),
        ]);
        let refs = args.iter().map(String::as_str);
        process::run(
            ProcessSpec::new("FFmpeg", "ffmpeg")
                .args(refs)
                .timeout(Duration::from_secs(60))
                .logical("FFmpeg thumbnail"),
            cancel,
        )
        .map_err(|e| e.message)?;
    }
    if !temporary.exists() {
        return Err("O gerador não produziu a miniatura".into());
    }
    crate::storage::promote_file(&temporary, &destination)?;
    Ok(destination)
}

pub fn thumbnail_file(cfg: &LibraryConfig, asset: &str) -> Result<Option<PathBuf>, String> {
    let conn = catalog::open(&Path::new(&cfg.master_path).join(".lumina/catalog.sqlite"))
        .map_err(|e| e.to_string())?;
    let row = conn
        .query_row(
            "SELECT a.master_path,a.extension,a.hash,t.path,t.generator_version,t.state FROM assets a LEFT JOIN thumbnails t ON t.asset_id=a.id WHERE a.id=?1",
            [asset],
            |r| Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,String>(2)?,r.get::<_,Option<String>>(3)?,r.get::<_,Option<i64>>(4)?,r.get::<_,Option<String>>(5)?)),
        )
        .optional()
        .map_err(|e| e.to_string())?;
    match row {
        Some((_master, _extension, _hash, stored, version, state)) => {
            let allowed_root = Path::new(&cfg.master_path).join(".lumina/cache/thumbnails");
            if let Some(stored_path) = stored
                .as_ref()
                .filter(|p| !p.is_empty())
                .map(Path::new)
                .filter(|p| p.exists())
            {
                let resolved = fs::canonicalize(stored_path).map_err(|e| e.to_string())?;
                let allowed = fs::canonicalize(&allowed_root).map_err(|e| e.to_string())?;
                if !resolved.starts_with(&allowed) {
                    return Err("Caminho de miniatura fora do cache permitido".into());
                }
            }
            let valid = stored
                .as_ref()
                .filter(|_| state.as_deref() == Some("ready") && version == Some(THUMBNAIL_VERSION))
                .map(Path::new)
                .filter(|p| p.exists() && image::image_dimensions(p).is_ok())
                .map(Path::to_path_buf);
            let Some(value) = valid else {
                return Ok(None);
            };
            let allowed = Path::new(&cfg.master_path).join(".lumina/cache/thumbnails");
            let resolved = fs::canonicalize(&value).map_err(|e| e.to_string())?;
            let allowed = fs::canonicalize(allowed).map_err(|e| e.to_string())?;
            if !resolved.starts_with(allowed) {
                return Err("Caminho de miniatura fora do cache permitido".into());
            }
            Ok(Some(resolved))
        }
        None => Ok(None),
    }
}

/// Produces a bounded, high-quality representation for the photo viewer.
/// Decoding is isolated in FFmpeg so a malformed or very large original cannot
/// exhaust the UI process. The source is never modified.
pub fn viewer_preview_file(cfg: &LibraryConfig, asset: &str) -> Result<PathBuf, String> {
    let conn = catalog::open(&Path::new(&cfg.master_path).join(".lumina/catalog.sqlite"))
        .map_err(|error| error.to_string())?;
    let (source, extension, hash, media_type): (String, String, String, String) = conn
        .query_row(
            "SELECT master_path,LOWER(extension),hash,media_type FROM assets WHERE id=?1",
            [asset],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )
        .map_err(|_| "Mídia não encontrada".to_string())?;
    if media_type == "video" {
        return Err("Preview fotográfico solicitado para um vídeo".into());
    }
    let cache_root = Path::new(&cfg.master_path)
        .join(".lumina/cache/viewer")
        .join(format!("v{VIEWER_PREVIEW_VERSION}"));
    let key = format!("{}-{}", &hash[..16.min(hash.len())], asset);
    source_preview_file(
        Path::new(&source),
        &extension,
        &cache_root,
        &key,
        &CancellationToken::default(),
    )
}

/// Shared path-based decoder for the legacy library and source-only catalog.
/// All outputs remain under the caller's application-owned cache directory.
pub fn source_preview_file(
    source: &Path,
    extension: &str,
    cache_root: &Path,
    key: &str,
    cancel: &CancellationToken,
) -> Result<PathBuf, String> {
    if key.is_empty() || !key.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return Err("Chave de cache inválida".into());
    }
    crate::limits::ensure_supported_file(source)?;
    fs::create_dir_all(cache_root).map_err(|error| error.to_string())?;
    let destination = cache_root.join(format!("{key}.jpg"));
    if destination
        .metadata()
        .map(|value| value.len() > 0 && value.len() <= crate::limits::MAX_PROTOCOL_RESPONSE_BYTES)
        .unwrap_or(false)
    {
        return Ok(destination);
    }
    let temporary = destination.with_extension("part.jpg");
    let _ = fs::remove_file(&temporary);
    let mut generated = false;
    let is_raw = crate::formats::family(extension) == crate::formats::MediaFamily::Raw;
    // FFmpeg returns a deterministic decoder failure for several camera RAW
    // containers. Go directly to the embedded preview instead of paying for
    // three doomed subprocesses on every first view.
    if !is_raw {
        for quality in ["2", "5", "8"] {
            let _ = fs::remove_file(&temporary);
            let ffmpeg = ProcessSpec::new("FFmpeg", "ffmpeg")
            .args([
                "-y",
                "-v",
                "error",
                "-i",
                source.to_string_lossy().as_ref(),
                "-frames:v",
                "1",
                "-vf",
                &format!(
                    "scale={VIEWER_PREVIEW_EDGE}:{VIEWER_PREVIEW_EDGE}:force_original_aspect_ratio=decrease"
                ),
                "-q:v",
                quality,
                "-pix_fmt",
                "yuvj420p",
                "-strict",
                "unofficial",
                temporary.to_string_lossy().as_ref(),
            ])
            .timeout(Duration::from_secs(90))
            .logical("High quality photo preview");
            if process::run(ffmpeg, cancel).is_ok()
                && temporary
                    .metadata()
                    .map(|value| {
                        value.len() > 0 && value.len() <= crate::limits::MAX_PROTOCOL_RESPONSE_BYTES
                    })
                    .unwrap_or(false)
            {
                generated = true;
                break;
            }
        }
    }
    if !generated && is_raw {
        let (preview, _tag) = extract_raw_preview(source, cancel, "Embedded RAW viewer preview")?;
        let embedded = temporary.with_extension("embedded.jpg");
        fs::write(&embedded, &preview).map_err(|error| error.to_string())?;
        let result = normalize_embedded_preview(
            &embedded,
            &temporary,
            read_orientation(source, cancel),
            VIEWER_PREVIEW_EDGE,
            cancel,
            "FFmpeg embedded RAW viewer preview",
        );
        let _ = fs::remove_file(embedded);
        result?;
    }
    if !temporary.is_file() {
        return Err("Não foi possível gerar a prévia em alta qualidade".into());
    }
    let preview_bytes = temporary
        .metadata()
        .map_err(|error| error.to_string())?
        .len();
    if preview_bytes > crate::limits::MAX_PROTOCOL_RESPONSE_BYTES {
        let _ = fs::remove_file(&temporary);
        return Err(format!(
            "Preview excedeu o limite de {} MiB",
            crate::limits::MAX_PROTOCOL_RESPONSE_BYTES / 1024 / 1024
        ));
    }
    if destination.exists() {
        fs::remove_file(&destination).map_err(|error| error.to_string())?;
    }
    crate::storage::promote_file(&temporary, &destination)?;
    trim_viewer_cache(cache_root, &destination);
    Ok(destination)
}

/// Resolves only an already generated viewer preview. Protocol handlers must
/// remain read-only and cannot run decoders on the WebView request thread.
pub fn existing_viewer_preview_file(cfg: &LibraryConfig, asset: &str) -> Result<PathBuf, String> {
    let conn = catalog::open(&Path::new(&cfg.master_path).join(".lumina/catalog.sqlite"))
        .map_err(|error| error.to_string())?;
    let (hash, media_type): (String, String) = conn
        .query_row(
            "SELECT hash,media_type FROM assets WHERE id=?1",
            [asset],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .map_err(|_| "Midia nao encontrada".to_string())?;
    if media_type == "video" {
        return Err("Preview fotografico solicitado para um video".into());
    }
    let path = Path::new(&cfg.master_path)
        .join(".lumina/cache/viewer")
        .join(format!("v{VIEWER_PREVIEW_VERSION}"))
        .join(format!("{}-{}.jpg", &hash[..16.min(hash.len())], asset));
    if path
        .metadata()
        .map(|value| value.len() > 0 && value.len() <= crate::limits::MAX_PROTOCOL_RESPONSE_BYTES)
        .unwrap_or(false)
    {
        Ok(path)
    } else {
        Err("Previa ainda nao foi preparada".into())
    }
}

fn trim_viewer_cache(root: &Path, keep: &Path) {
    let Ok(entries) = fs::read_dir(root) else {
        return;
    };
    let mut files = entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let metadata = entry.metadata().ok()?;
            metadata
                .is_file()
                .then(|| (entry.path(), metadata.len(), metadata.modified().ok()))
        })
        .collect::<Vec<_>>();
    let mut total = files.iter().map(|item| item.1).sum::<u64>();
    files.sort_by_key(|item| item.2);
    for (path, bytes, _) in files {
        if total <= VIEWER_CACHE_LIMIT_BYTES {
            break;
        }
        if path != keep && path.starts_with(root) && fs::remove_file(&path).is_ok() {
            total = total.saturating_sub(bytes);
        }
    }
}

#[cfg(test)]
pub fn thumbnail_data(cfg: &LibraryConfig, asset: &str) -> Result<Option<String>, String> {
    thumbnail_file(cfg, asset)?
        .map(|path| {
            fs::read(path)
                .map(|bytes| {
                    format!(
                        "data:image/jpeg;base64,{}",
                        base64::engine::general_purpose::STANDARD.encode(bytes)
                    )
                })
                .map_err(|e| e.to_string())
        })
        .transpose()
}

pub fn enqueue_thumbnail(cfg: &LibraryConfig, asset: &str, priority: i64) -> Result<bool, String> {
    let conn = catalog::open(&Path::new(&cfg.master_path).join(".lumina/catalog.sqlite"))
        .map_err(|e| e.to_string())?;
    let terminal: Option<String> = conn
        .query_row(
            "SELECT state FROM thumbnails WHERE asset_id=?1 AND generator_version=?2 AND state IN('ready','failed')",
            params![asset, THUMBNAIL_VERSION],
            |row| row.get(0),
        )
        .optional()
        .map_err(|e| e.to_string())?;
    if terminal.is_some() {
        return Ok(false);
    }
    let now = chrono::Utc::now().to_rfc3339();
    conn.execute("INSERT OR IGNORE INTO sources(id,name,path,volume_label,available)VALUES('_lumina_maintenance','Manutenção da biblioteca','lumina://maintenance','internal',1)",[]).map_err(|e|e.to_string())?;
    conn.execute("INSERT OR IGNORE INTO jobs(id,source_id,source_path,state,stage,created_at,updated_at,library_state,backup_state)VALUES('_thumbnail_background','_lumina_maintenance','lumina://thumbnails','queued','thumbnail',?1,?1,'verified','pending')",[&now]).map_err(|e|e.to_string())?;
    conn.execute("INSERT INTO thumbnails(asset_id,generator_version,path,state,updated_at)VALUES(?1,?2,'','pending',?3)ON CONFLICT(asset_id)DO UPDATE SET generator_version=excluded.generator_version,state=CASE WHEN thumbnails.state='ready' AND thumbnails.generator_version=?2 THEN 'ready' WHEN thumbnails.state='failed' AND thumbnails.generator_version=?2 THEN 'failed' ELSE 'pending' END,updated_at=excluded.updated_at",params![asset,THUMBNAIL_VERSION,now]).map_err(|e|e.to_string())?;
    let thumbnail_state: String = conn
        .query_row(
            "SELECT state FROM thumbnails WHERE asset_id=?1 AND generator_version=?2",
            params![asset, THUMBNAIL_VERSION],
            |row| row.get(0),
        )
        .map_err(|e| e.to_string())?;
    let ready = thumbnail_state == "ready";
    let permanently_failed = thumbnail_state == "failed";
    let existing: Option<i64> = conn.query_row("SELECT id FROM work_queue WHERE asset_id=?1 AND kind='thumbnail' ORDER BY CASE state WHEN 'processing' THEN 0 WHEN 'pending' THEN 1 ELSE 2 END,id LIMIT 1",[asset],|row|row.get(0)).optional().map_err(|e|e.to_string())?;
    if let Some(id) = existing {
        conn.execute("UPDATE work_queue SET state=CASE WHEN ?2 THEN 'completed' WHEN ?3 OR state='failed' THEN 'failed' WHEN state='processing' THEN state ELSE 'pending' END,last_error=CASE WHEN ?2 THEN NULL ELSE last_error END,priority=MAX(priority,?4),updated_at=?5 WHERE id=?1",params![id,ready,permanently_failed,priority,now]).map_err(|e|e.to_string())?;
        conn.execute("DELETE FROM work_queue WHERE asset_id=?1 AND kind='thumbnail' AND id<>?2 AND state<>'processing'",params![asset,id]).map_err(|e|e.to_string())?;
    } else {
        let state = if ready {
            crate::pipeline::WorkState::Completed.as_str()
        } else if permanently_failed {
            crate::pipeline::WorkState::Failed.as_str()
        } else {
            crate::pipeline::WorkState::Pending.as_str()
        };
        conn.execute("INSERT INTO work_queue(job_id,asset_id,kind,state,priority,created_at,updated_at)VALUES('_thumbnail_background',?1,'thumbnail',?2,?3,?4,?4)",params![asset,state,priority,now]).map_err(|e|e.to_string())?;
    }
    Ok(!ready && !permanently_failed)
}
pub fn clear_cache(cfg: &LibraryConfig) -> Result<i64, String> {
    let cache = Path::new(&cfg.master_path).join(".lumina/cache/thumbnails");
    let lumina =
        fs::canonicalize(Path::new(&cfg.master_path).join(".lumina")).map_err(|e| e.to_string())?;
    if cache.exists() {
        let resolved = fs::canonicalize(&cache).map_err(|e| e.to_string())?;
        if !resolved.starts_with(&lumina) || resolved == lumina {
            return Err("Destino de cache inválido".into());
        }
        fs::remove_dir_all(&resolved).map_err(|e| e.to_string())?
    }
    let conn = catalog::open(&Path::new(&cfg.master_path).join(".lumina/catalog.sqlite"))
        .map_err(|e| e.to_string())?;
    let changed = conn
        .execute(
            "UPDATE thumbnails SET state='missing',path='',updated_at=datetime('now')",
            [],
        )
        .map_err(|e| e.to_string())?;
    Ok(changed as i64)
}
pub fn rebuild_cache(cfg: &LibraryConfig) -> Result<CacheResult, String> {
    let conn = catalog::open(&Path::new(&cfg.master_path).join(".lumina/catalog.sqlite"))
        .map_err(|e| e.to_string())?;
    let mut stmt = conn
        .prepare("SELECT id,master_path,extension,hash FROM assets")
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
            ))
        })
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    drop(stmt);
    let cache = Path::new(&cfg.master_path).join(".lumina/cache");
    let mut generated = 0;
    let mut failed = 0;
    for (id, path, ext, hash) in rows {
        match generate_thumbnail(
            Path::new(&path),
            &ext,
            &hash,
            &cache,
            &CancellationToken::default(),
        ) {
            Ok(thumb) => {
                generated += 1;
                let file_bytes = thumb.metadata().map(|value| value.len()).unwrap_or(0);
                let file_bytes = i64::try_from(file_bytes)
                    .map_err(|_| "Miniatura maior que o limite do catálogo.")?;
                conn.execute("INSERT INTO thumbnails(asset_id,generator_version,path,file_bytes,state,updated_at)VALUES(?1,?2,?3,?4,'ready',datetime('now'))ON CONFLICT(asset_id)DO UPDATE SET generator_version=excluded.generator_version,path=excluded.path,file_bytes=excluded.file_bytes,state='ready',last_error=NULL,updated_at=excluded.updated_at",params![id,THUMBNAIL_VERSION,thumb.to_string_lossy(),file_bytes]).ok();
            }
            Err(error) => {
                failed += 1;
                conn.execute("INSERT INTO thumbnails(asset_id,generator_version,path,state,last_error,updated_at)VALUES(?1,?2,'','failed',?3,datetime('now'))ON CONFLICT(asset_id)DO UPDATE SET generator_version=excluded.generator_version,path='',state='failed',last_error=excluded.last_error,updated_at=excluded.updated_at",params![id,THUMBNAIL_VERSION,error]).ok();
            }
        }
    }
    Ok(CacheResult { generated, failed })
}

pub fn audit_thumbnails(cfg: &LibraryConfig, repair: bool) -> Result<ThumbnailAudit, String> {
    let conn = catalog::open(&Path::new(&cfg.master_path).join(".lumina/catalog.sqlite"))
        .map_err(|e| e.to_string())?;
    let mut stmt=conn.prepare("SELECT a.id,a.master_path,a.extension,a.hash,t.path,t.generator_version,t.state FROM assets a LEFT JOIN thumbnails t ON t.asset_id=a.id ORDER BY a.id").map_err(|e|e.to_string())?;
    let rows = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, Option<String>>(4)?,
                r.get::<_, Option<i64>>(5)?,
                r.get::<_, Option<String>>(6)?,
            ))
        })
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    drop(stmt);
    if repair {
        REPAIR_RUNNING.store(1, Ordering::Relaxed);
        REPAIR_PROCESSED.store(0, Ordering::Relaxed);
        REPAIR_TOTAL.store(rows.len() as i64, Ordering::Relaxed);
        REPAIR_REGENERATED.store(0, Ordering::Relaxed);
        REPAIR_FAILED.store(0, Ordering::Relaxed);
    }
    let mut out = ThumbnailAudit {
        total: rows.len() as i64,
        valid: 0,
        missing: 0,
        stale: 0,
        corrupt: 0,
        regenerated: 0,
        failed: 0,
        failure_categories: Vec::new(),
    };
    let cache = Path::new(&cfg.master_path).join(".lumina/cache");
    for (id, master, ext, hash, path, version, state) in rows {
        let status = if path
            .as_ref()
            .is_none_or(|p| p.is_empty() || !Path::new(p).exists())
            || state.as_deref() != Some("ready")
        {
            "missing"
        } else if version != Some(THUMBNAIL_VERSION) {
            "stale"
        } else if image::image_dimensions(path.as_ref().unwrap()).is_err() {
            "corrupt"
        } else {
            "valid"
        };
        match status {
            "valid" => out.valid += 1,
            "missing" => out.missing += 1,
            "stale" => out.stale += 1,
            _ => out.corrupt += 1,
        }
        if repair && status != "valid" {
            match generate_thumbnail(
                Path::new(&master),
                &ext,
                &hash,
                &cache,
                &CancellationToken::default(),
            ) {
                Ok(p) => {
                    out.regenerated += 1;
                    REPAIR_REGENERATED.store(out.regenerated, Ordering::Relaxed);
                    let file_bytes = p.metadata().map(|value| value.len()).unwrap_or(0);
                    let file_bytes = i64::try_from(file_bytes)
                        .map_err(|_| "Miniatura maior que o limite do catálogo.")?;
                    conn.execute("INSERT INTO thumbnails(asset_id,generator_version,path,file_bytes,state,last_error,updated_at)VALUES(?1,?2,?3,?4,'ready',NULL,datetime('now'))ON CONFLICT(asset_id)DO UPDATE SET generator_version=excluded.generator_version,path=excluded.path,file_bytes=excluded.file_bytes,state='ready',last_error=NULL,updated_at=excluded.updated_at",params![id,THUMBNAIL_VERSION,p.to_string_lossy(),file_bytes]).map_err(|e|e.to_string())?;
                }
                Err(e) => {
                    out.failed += 1;
                    REPAIR_FAILED.store(out.failed, Ordering::Relaxed);
                    conn.execute("INSERT INTO thumbnails(asset_id,generator_version,path,state,last_error,updated_at)VALUES(?1,?2,'','failed',?3,datetime('now'))ON CONFLICT(asset_id)DO UPDATE SET state='failed',path='',last_error=excluded.last_error,updated_at=excluded.updated_at",params![id,THUMBNAIL_VERSION,e]).ok();
                }
            }
        }
        if repair {
            REPAIR_PROCESSED.fetch_add(1, Ordering::Relaxed);
        }
    }
    if repair {
        REPAIR_RUNNING.store(0, Ordering::Relaxed);
    }
    let mut failures=conn.prepare("SELECT CASE WHEN LOWER(COALESCE(t.last_error,'')) LIKE '%sem pr%via embarcada%' THEN 'raw_without_preview' WHEN LOWER(COALESCE(t.last_error,'')) LIKE '%n%o est% dispon%vel%' OR LOWER(COALESCE(t.last_error,'')) LIKE '%not found%' THEN 'missing_file' WHEN LOWER(COALESCE(t.last_error,'')) LIKE '%timeout%' OR LOWER(COALESCE(t.last_error,'')) LIKE '%tempo limite%' THEN 'timeout' WHEN LOWER(COALESCE(t.last_error,'')) LIKE '%n%o produziu%' THEN 'no_output' WHEN LOWER(COALESCE(t.last_error,'')) LIKE '%ffmpeg%' THEN 'ffmpeg' WHEN LOWER(COALESCE(t.last_error,'')) LIKE '%exiftool%' THEN 'exiftool' WHEN LOWER(COALESCE(t.last_error,'')) LIKE '%corromp%' OR LOWER(COALESCE(t.last_error,'')) LIKE '%decode%' THEN 'corrupt' ELSE 'other' END category,COUNT(*) FROM thumbnails t WHERE t.state='failed' GROUP BY 1 ORDER BY 2 DESC").map_err(|error|error.to_string())?;
    out.failure_categories = failures
        .query_map([], |row| {
            let key: String = row.get(0)?;
            let (label, recoverable) = match key.as_str() {
                "raw_without_preview" => ("RAW sem preview embarcado", false),
                "missing_file" => ("Arquivo indisponível", true),
                "timeout" => ("Tempo limite excedido", true),
                "no_output" => ("Gerador sem saída", true),
                "ffmpeg" => ("Falha no FFmpeg", true),
                "exiftool" => ("Falha no ExifTool", true),
                "corrupt" => ("Arquivo corrompido ou ilegível", false),
                _ => ("Falha não classificada", true),
            };
            Ok(crate::models::ThumbnailFailureCategory {
                key,
                label: label.into(),
                items: row.get(1)?,
                recoverable,
            })
        })
        .map_err(|error| error.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| error.to_string())?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageBuffer, Rgb};
    use uuid::Uuid;
    #[test]
    fn viewer_preview_is_bounded_high_quality_and_reused() {
        let root = std::env::temp_dir().join(Uuid::new_v4().to_string());
        let backup = root.join("backup");
        fs::create_dir_all(root.join(".lumina")).unwrap();
        fs::create_dir_all(&backup).unwrap();
        let source = root.join("large.png");
        ImageBuffer::<Rgb<u8>, _>::from_pixel(3000, 1800, Rgb([40, 90, 130]))
            .save(&source)
            .unwrap();
        let cfg = LibraryConfig {
            id: "viewer".into(),
            name: "Viewer".into(),
            master_path: root.to_string_lossy().into_owned(),
            backup_path: backup.to_string_lossy().into_owned(),
            created_at: chrono::Utc::now().to_rfc3339(),
        };
        let conn = catalog::open(&root.join(".lumina/catalog.sqlite")).unwrap();
        let hash = crate::storage::sha256(&source).unwrap();
        conn.execute("INSERT INTO assets(id,hash,filename,media_type,extension,captured_at,date_source,bytes,master_path,created_at)VALUES('large',?1,'large.png','photo','png',?2,'file',1,?3,?2)",params![hash,chrono::Utc::now().to_rfc3339(),source.to_string_lossy()]).unwrap();
        drop(conn);
        assert!(existing_viewer_preview_file(&cfg, "large").is_err());
        let first = viewer_preview_file(&cfg, "large").unwrap();
        let second = viewer_preview_file(&cfg, "large").unwrap();
        assert_eq!(first, second);
        assert_eq!(existing_viewer_preview_file(&cfg, "large").unwrap(), second);
        let (width, height) = image::image_dimensions(first).unwrap();
        assert_eq!((width, height), (2560, 1536));
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    #[cfg(windows)]
    fn raw_viewer_preview_is_normalized_out_of_process_and_protocol_is_read_only() {
        let root = std::env::temp_dir().join(Uuid::new_v4().to_string());
        let backup = root.join("backup");
        fs::create_dir_all(root.join(".lumina")).unwrap();
        fs::create_dir_all(&backup).unwrap();
        let source = root.join("sample.dng");
        fs::copy(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/sample.dng"),
            &source,
        )
        .unwrap();
        let cfg = LibraryConfig {
            id: "raw-viewer".into(),
            name: "RAW viewer".into(),
            master_path: root.to_string_lossy().into_owned(),
            backup_path: backup.to_string_lossy().into_owned(),
            created_at: chrono::Utc::now().to_rfc3339(),
        };
        let conn = catalog::open(&root.join(".lumina/catalog.sqlite")).unwrap();
        let hash = crate::storage::sha256(&source).unwrap();
        conn.execute("INSERT INTO assets(id,hash,filename,media_type,extension,captured_at,date_source,bytes,master_path,created_at)VALUES('raw',?1,'sample.dng','raw','dng',?2,'file',1,?3,?2)",params![hash,chrono::Utc::now().to_rfc3339(),source.to_string_lossy()]).unwrap();
        drop(conn);
        assert!(existing_viewer_preview_file(&cfg, "raw").is_err());
        let generated = viewer_preview_file(&cfg, "raw").unwrap();
        assert_eq!(
            existing_viewer_preview_file(&cfg, "raw").unwrap(),
            generated
        );
        let (width, height) = image::image_dimensions(generated).unwrap();
        assert!(width <= VIEWER_PREVIEW_EDGE && height <= VIEWER_PREVIEW_EDGE);
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn rejects_fake_image_and_accepts_real_image() {
        let root = std::env::temp_dir().join(Uuid::new_v4().to_string());
        fs::create_dir_all(&root).unwrap();
        let fake = root.join("fake.jpg");
        fs::write(&fake, b"fake").unwrap();
        assert_eq!(
            validate(&fake, "jpg", &CancellationToken::default()).state,
            ValidationState::Corrupted
        );
        let real = root.join("real.png");
        ImageBuffer::<Rgb<u8>, _>::from_pixel(8, 8, Rgb([1, 2, 3]))
            .save(&real)
            .unwrap();
        assert_eq!(
            validate(&real, "png", &CancellationToken::default()).state,
            ValidationState::Valid
        );
        fs::remove_dir_all(root).unwrap()
    }
    #[test]
    fn thumbnail_is_versioned_and_reused() {
        let root = std::env::temp_dir().join(Uuid::new_v4().to_string());
        fs::create_dir_all(&root).unwrap();
        let real = root.join("real.png");
        ImageBuffer::<Rgb<u8>, _>::from_pixel(20, 10, Rgb([1, 2, 3]))
            .save(&real)
            .unwrap();
        let hash = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
        let first =
            generate_thumbnail(&real, "png", hash, &root, &CancellationToken::default()).unwrap();
        let second =
            generate_thumbnail(&real, "png", hash, &root, &CancellationToken::default()).unwrap();
        assert_eq!(first, second);
        assert!(first.to_string_lossy().contains("v3"));
        fs::remove_dir_all(root).unwrap()
    }
    #[test]
    #[cfg(windows)]
    fn validates_video_and_generates_real_frame_thumbnail() {
        let root = std::env::temp_dir().join(Uuid::new_v4().to_string());
        fs::create_dir_all(&root).unwrap();
        let video = root.join("sample.mp4");
        process::run(
            ProcessSpec::new("FFmpeg", "ffmpeg")
                .args([
                    "-y",
                    "-f",
                    "lavfi",
                    "-i",
                    "color=c=blue:s=160x90:d=2",
                    "-c:v",
                    "libx264",
                    "-pix_fmt",
                    "yuv420p",
                    video.to_string_lossy().as_ref(),
                ])
                .timeout(Duration::from_secs(30))
                .logical("FFmpeg test video"),
            &CancellationToken::default(),
        )
        .unwrap();
        let validation = validate(&video, "mp4", &CancellationToken::default());
        assert_eq!(
            validation.state,
            ValidationState::Valid,
            "{}",
            validation.details
        );
        let hash = crate::storage::sha256(&video).unwrap();
        let thumbnail = generate_thumbnail(
            &video,
            "mp4",
            &hash,
            &root.join("cache"),
            &CancellationToken::default(),
        )
        .unwrap();
        assert!(image::image_dimensions(thumbnail).is_ok());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    #[cfg(windows)]
    fn thumbnail_respects_exif_orientation() {
        let root = std::env::temp_dir().join(Uuid::new_v4().to_string());
        fs::create_dir_all(&root).unwrap();
        let photo = root.join("oriented.jpg");
        image::RgbImage::from_pixel(100, 50, image::Rgb([20, 40, 60]))
            .save(&photo)
            .unwrap();
        process::run(
            ProcessSpec::new("ExifTool", "exiftool")
                .args([
                    "-overwrite_original",
                    "-Orientation#=6",
                    photo.to_string_lossy().as_ref(),
                ])
                .logical("ExifTool test orientation"),
            &CancellationToken::default(),
        )
        .unwrap();
        let hash = crate::storage::sha256(&photo).unwrap();
        let thumbnail = generate_thumbnail(
            &photo,
            "jpg",
            &hash,
            &root.join("cache"),
            &CancellationToken::default(),
        )
        .unwrap();
        let (width, height) = image::image_dimensions(thumbnail).unwrap();
        assert!(
            height > width,
            "a orientação EXIF 6 deve produzir uma miniatura vertical"
        );
        assert_eq!(height / width, 2);
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn every_exif_orientation_has_the_expected_geometry() {
        for orientation in 1..=8 {
            let image = image::DynamicImage::ImageRgb8(image::RgbImage::new(100, 50));
            let transformed = apply_orientation(image, orientation);
            if orientation >= 5 {
                assert_eq!((transformed.width(), transformed.height()), (50, 100));
            } else {
                assert_eq!((transformed.width(), transformed.height()), (100, 50));
            }
        }
    }
    #[test]
    #[cfg(windows)]
    fn raw_thumbnail_respects_orientation_from_the_raw_container() {
        let root = std::env::temp_dir().join(Uuid::new_v4().to_string());
        fs::create_dir_all(&root).unwrap();
        let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/sample.dng");
        let raw = root.join("oriented.dng");
        fs::copy(source, &raw).unwrap();
        process::run(
            ProcessSpec::new("ExifTool", "exiftool")
                .args([
                    "-overwrite_original",
                    "-Orientation#=8",
                    raw.to_string_lossy().as_ref(),
                ])
                .logical("ExifTool RAW orientation fixture"),
            &CancellationToken::default(),
        )
        .unwrap();
        assert_eq!(read_orientation(&raw, &CancellationToken::default()), 8);
        let hash = crate::storage::sha256(&raw).unwrap();
        let thumbnail = generate_thumbnail(
            &raw,
            "dng",
            &hash,
            &root.join("cache"),
            &CancellationToken::default(),
        )
        .unwrap();
        let (width, height) = image::image_dimensions(thumbnail).unwrap();
        assert!(
            height > width,
            "RAW EXIF 8 deve produzir miniatura vertical"
        );
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    #[cfg(windows)]
    #[ignore = "usa LUMINA_REAL_RAW_FIXTURE para a regressão no acervo local"]
    fn real_raw_fixture_keeps_portrait_geometry() {
        let source = PathBuf::from(std::env::var("LUMINA_REAL_RAW_FIXTURE").unwrap());
        let orientation = read_orientation(&source, &CancellationToken::default());
        assert!(
            (5..=8).contains(&orientation),
            "fixture deve ser um RAW vertical"
        );
        let root = std::env::temp_dir().join(Uuid::new_v4().to_string());
        let hash = crate::storage::sha256(&source).unwrap();
        let thumbnail = generate_thumbnail(
            &source,
            source.extension().unwrap().to_string_lossy().as_ref(),
            &hash,
            &root,
            &CancellationToken::default(),
        )
        .unwrap();
        let (width, height) = image::image_dimensions(thumbnail).unwrap();
        assert!(height > width, "RAW vertical produziu {width}x{height}");
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    #[cfg(windows)]
    fn validates_real_heic_and_raw_fixtures() {
        let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
        let cache = std::env::temp_dir().join(Uuid::new_v4().to_string());
        let heic = fixtures.join("sample.heic");
        let raw = fixtures.join("sample.dng");
        let heic_validation = validate(&heic, "heic", &CancellationToken::default());
        assert_eq!(
            heic_validation.state,
            ValidationState::Valid,
            "{}",
            heic_validation.details
        );
        let raw_validation = validate(&raw, "dng", &CancellationToken::default());
        assert!(
            matches!(
                raw_validation.state,
                ValidationState::Valid | ValidationState::ValidWithoutPreview
            ),
            "{}",
            raw_validation.details
        );
        for (path, extension) in [(&heic, "heic"), (&raw, "dng")] {
            let hash = crate::storage::sha256(path).unwrap();
            let thumbnail = generate_thumbnail(
                path,
                extension,
                &hash,
                &cache,
                &CancellationToken::default(),
            )
            .unwrap();
            assert!(image::image_dimensions(thumbnail).is_ok());
        }
        fs::remove_dir_all(cache).unwrap();
    }
    #[test]
    fn internal_thumbnail_reader_rejects_cataloged_path_outside_cache() {
        let root = std::env::temp_dir().join(Uuid::new_v4().to_string());
        let master = root.join("master");
        let backup = root.join("backup");
        fs::create_dir_all(master.join(".lumina/cache/thumbnails")).unwrap();
        fs::create_dir_all(&backup).unwrap();
        let outside = root.join("private.jpg");
        fs::write(&outside, b"secret").unwrap();
        let cfg = LibraryConfig {
            id: "l".into(),
            name: "t".into(),
            master_path: master.to_string_lossy().into(),
            backup_path: backup.to_string_lossy().into(),
            created_at: chrono::Utc::now().to_rfc3339(),
        };
        let conn = catalog::open(&master.join(".lumina/catalog.sqlite")).unwrap();
        conn.execute("INSERT INTO assets(id,hash,filename,media_type,extension,captured_at,date_source,bytes,master_path,created_at)VALUES('a',?1,'a.jpg','photo','jpg',?2,'file',1,?3,?2)",params!["a".repeat(64),chrono::Utc::now().to_rfc3339(),outside.to_string_lossy()]).unwrap();
        conn.execute("INSERT INTO thumbnails(asset_id,generator_version,path,state,updated_at)VALUES('a',1,?1,'ready',?2)",params![outside.to_string_lossy(),chrono::Utc::now().to_rfc3339()]).unwrap();
        drop(conn);
        assert!(thumbnail_data(&cfg, "a")
            .unwrap_err()
            .contains("fora do cache"));
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn thumbnail_read_never_generates_work_inside_the_ui_request() {
        let root = std::env::temp_dir().join(Uuid::new_v4().to_string());
        let master = root.join("master");
        let backup = root.join("backup");
        fs::create_dir_all(master.join(".lumina")).unwrap();
        fs::create_dir_all(&backup).unwrap();
        let original = master.join("photo.png");
        image::RgbImage::from_pixel(20, 10, image::Rgb([1, 2, 3]))
            .save(&original)
            .unwrap();
        let cfg = LibraryConfig {
            id: "l".into(),
            name: "t".into(),
            master_path: master.to_string_lossy().into(),
            backup_path: backup.to_string_lossy().into(),
            created_at: chrono::Utc::now().to_rfc3339(),
        };
        let conn = catalog::open(&master.join(".lumina/catalog.sqlite")).unwrap();
        let hash = crate::storage::sha256(&original).unwrap();
        conn.execute("INSERT INTO assets(id,hash,filename,media_type,extension,captured_at,date_source,bytes,master_path,created_at)VALUES('pending',?1,'photo.png','photo','png',?2,'file',1,?3,?2)",params![hash,chrono::Utc::now().to_rfc3339(),original.to_string_lossy()]).unwrap();
        drop(conn);
        assert!(thumbnail_data(&cfg, "pending").unwrap().is_none());
        assert!(!master.join(".lumina/cache/thumbnails/v2").exists());
        enqueue_thumbnail(&cfg, "pending", 100).unwrap();
        enqueue_thumbnail(&cfg, "pending", 180).unwrap();
        let conn = catalog::open(&master.join(".lumina/catalog.sqlite")).unwrap();
        assert_eq!(conn.query_row("SELECT COUNT(*) FROM work_queue WHERE asset_id='pending' AND kind='thumbnail' AND state='pending'",[],|row|row.get::<_,i64>(0)).unwrap(),1);
        assert_eq!(
            conn.query_row(
                "SELECT priority FROM work_queue WHERE asset_id='pending' AND kind='thumbnail'",
                [],
                |row| row.get::<_, i64>(0)
            )
            .unwrap(),
            180
        );
        drop(conn);
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn permanently_failed_thumbnail_is_not_requeued_by_gallery_requests() {
        let root = std::env::temp_dir().join(Uuid::new_v4().to_string());
        let master = root.join("master");
        let backup = root.join("backup");
        fs::create_dir_all(master.join(".lumina")).unwrap();
        fs::create_dir_all(&backup).unwrap();
        let cfg = LibraryConfig {
            id: "l".into(),
            name: "t".into(),
            master_path: master.to_string_lossy().into(),
            backup_path: backup.to_string_lossy().into(),
            created_at: chrono::Utc::now().to_rfc3339(),
        };
        let conn = catalog::open(&master.join(".lumina/catalog.sqlite")).unwrap();
        let now = chrono::Utc::now().to_rfc3339();
        conn.execute("INSERT INTO sources(id,name,path,volume_label)VALUES('_lumina_maintenance','maintenance','lumina://maintenance','internal')",[]).unwrap();
        conn.execute("INSERT INTO jobs(id,source_id,source_path,state,stage,created_at,updated_at)VALUES('_thumbnail_background','_lumina_maintenance','lumina://thumbnails','queued','thumbnail',?1,?1)",[&now]).unwrap();
        conn.execute("INSERT INTO assets(id,hash,filename,media_type,extension,captured_at,date_source,bytes,master_path,created_at)VALUES('failed',?1,'failed.dng','raw','dng',?2,'file',1,'failed.dng',?2)",params!["f".repeat(64),&now]).unwrap();
        conn.execute("INSERT INTO thumbnails(asset_id,generator_version,path,state,last_error,updated_at)VALUES('failed',?1,'','failed','RAW sem previa',?2)",params![THUMBNAIL_VERSION,&now]).unwrap();
        conn.execute("INSERT INTO work_queue(job_id,asset_id,kind,state,attempts,last_error,created_at,updated_at)VALUES('_thumbnail_background','failed','thumbnail','failed',7,'RAW sem previa',?1,?1)",[&now]).unwrap();
        drop(conn);

        for _ in 0..100 {
            enqueue_thumbnail(&cfg, "failed", 200).unwrap();
        }

        let conn = catalog::open(&master.join(".lumina/catalog.sqlite")).unwrap();
        let state: (String, i64, i64) = conn.query_row("SELECT state,attempts,(SELECT COUNT(*) FROM work_queue WHERE asset_id='failed' AND kind='thumbnail') FROM work_queue WHERE asset_id='failed' AND kind='thumbnail'",[],|row|Ok((row.get(0)?,row.get(1)?,row.get(2)?))).unwrap();
        assert_eq!(state, ("failed".into(), 7, 1));
        drop(conn);
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn audit_repairs_missing_and_corrupt_thumbnails_for_every_asset() {
        let root = std::env::temp_dir().join(Uuid::new_v4().to_string());
        let master = root.join("master");
        let backup = root.join("backup");
        fs::create_dir_all(&master).unwrap();
        fs::create_dir_all(&backup).unwrap();
        fs::create_dir_all(master.join(".lumina")).unwrap();
        let cfg = LibraryConfig {
            id: "l".into(),
            name: "t".into(),
            master_path: master.to_string_lossy().into(),
            backup_path: backup.to_string_lossy().into(),
            created_at: chrono::Utc::now().to_rfc3339(),
        };
        let conn = catalog::open(&master.join(".lumina/catalog.sqlite")).unwrap();
        for (index, id) in ["a", "b"].into_iter().enumerate() {
            let image_path = master.join(format!("{id}.png"));
            image::RgbImage::from_pixel(12, 8, image::Rgb([2 + index as u8, 3, 4]))
                .save(&image_path)
                .unwrap();
            let hash = crate::storage::sha256(&image_path).unwrap();
            conn.execute("INSERT INTO assets(id,hash,filename,media_type,extension,captured_at,date_source,bytes,master_path,created_at)VALUES(?1,?2,?3,'photo','png',?4,'file',1,?5,?4)",params![id,hash,format!("{id}.png"),chrono::Utc::now().to_rfc3339(),image_path.to_string_lossy()]).unwrap();
        }
        let corrupt = master.join(".lumina/cache/thumbnails/bad.jpg");
        fs::create_dir_all(corrupt.parent().unwrap()).unwrap();
        fs::write(&corrupt, b"not an image").unwrap();
        conn.execute("INSERT INTO thumbnails(asset_id,generator_version,path,state,updated_at)VALUES('a',?1,?2,'ready',datetime('now'))",params![THUMBNAIL_VERSION,corrupt.to_string_lossy()]).unwrap();
        drop(conn);
        let audit = audit_thumbnails(&cfg, true).unwrap();
        assert_eq!(audit.total, 2);
        assert_eq!(audit.corrupt, 1);
        assert_eq!(audit.missing, 1);
        assert_eq!(audit.regenerated, 2);
        assert_eq!(audit.failed, 0);
        let final_audit = audit_thumbnails(&cfg, false).unwrap();
        assert_eq!(final_audit.valid, 2);
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn preservation_format_is_valid_even_without_a_preview_decoder() {
        let path = std::env::temp_dir().join(format!("{}.jxl", Uuid::new_v4()));
        fs::write(&path, b"valid opaque payload for preservation").unwrap();
        let result = validate(&path, "jxl", &CancellationToken::default());
        assert_eq!(result.state, ValidationState::ValidWithoutPreview);
        assert!(result.state.accepted());
        fs::remove_file(path).unwrap();
    }
}
