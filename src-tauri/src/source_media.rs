//! Path-based media inspection shared by all source occurrences of the same
//! bytes. It creates derivatives only in the application's cache.
use crate::{
    formats::{self, MediaFamily},
    media,
    process::{self, CancellationToken, ProcessErrorKind, ProcessSpec},
};
use chrono::{DateTime, NaiveDateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    fs,
    path::Path,
    time::{Duration, SystemTime},
};

pub const VERSION: i64 = 2;
// Metadata extraction changed; existing image derivatives remain compatible.
pub const CACHE_VERSION: i64 = 1;

fn ffmpeg_version(cancel: &CancellationToken) -> Option<String> {
    static VERSION: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    VERSION
        .get_or_init(|| {
            process::run(
                ProcessSpec::new("FFmpeg", "ffmpeg")
                    .args(["-version"])
                    .timeout(Duration::from_secs(10))
                    .logical("FFmpeg version"),
                cancel,
            )
            .ok()
            .and_then(|out| {
                String::from_utf8_lossy(&out.stdout)
                    .lines()
                    .next()
                    .map(str::to_owned)
            })
        })
        .clone()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Field {
    pub key: String,
    pub label: String,
    pub value: Value,
    pub source: String,
    pub estimated: bool,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Inspection {
    pub version: i64,
    pub family: String,
    pub state: String,
    pub validation_tool: String,
    pub validation_detail: String,
    pub metadata_state: String,
    pub preview_state: String,
    pub fields: Vec<Field>,
    pub tools: Vec<Field>,
    pub warnings: Vec<String>,
    pub inspected_at: String,
    #[serde(default)]
    pub metadata_read_at: Option<String>,
    pub occurrence_id: i64,
    #[serde(default)]
    pub raw_exif: Value,
    #[serde(default)]
    pub raw_probe: Value,
}
impl Inspection {
    fn field(&mut self, key: &str, label: &str, value: Value, source: &str, estimated: bool) {
        if !value.is_null() {
            self.fields.push(Field {
                key: key.into(),
                label: label.into(),
                value,
                source: source.into(),
                estimated,
            });
        }
    }

    pub fn preserve_metadata(&mut self, previous: &Self) {
        if self.metadata_state == "extracted" || previous.metadata_state != "extracted" {
            return;
        }
        for field in &previous.fields {
            self.fields.retain(|current| current.key != field.key);
            self.fields.push(field.clone());
        }
        for tool in &previous.tools {
            if !self.tools.iter().any(|current| current.key == tool.key) {
                self.tools.push(tool.clone());
            }
        }
        self.raw_exif = previous.raw_exif.clone();
        if self.raw_probe.is_null() {
            self.raw_probe = previous.raw_probe.clone();
        }
        self.metadata_state = previous.metadata_state.clone();
        self.metadata_read_at = previous
            .metadata_read_at
            .clone()
            .or_else(|| Some(previous.inspected_at.clone()));
        self.warnings.push("A nova extração de metadados não terminou; as informações da leitura anterior foram preservadas.".into());
    }
}

fn value<'a>(raw: &'a Value, keys: &[&'a str]) -> Option<(&'a str, &'a Value)> {
    keys.iter().find_map(|key| {
        raw.get(*key)
            .filter(|v| !v.is_null() && v.as_str() != Some(""))
            .map(|v| (*key, v))
    })
}

/// Preserve camera wall-clock time. Append an offset only when explicitly
/// present. QuickTime dates without an offset remain ambiguous, not fake UTC.
fn capture_date(raw: &str, offset: Option<&str>) -> Option<String> {
    if let Ok(date) = DateTime::parse_from_rfc3339(raw) {
        return Some(date.to_rfc3339());
    }
    let text = match (raw.get(..10), raw.get(10..)) {
        (Some(date), Some(time)) => format!("{}{}", date.replace(':', "-"), time),
        _ => return None,
    };
    let text = text.replacen(' ', "T", 1);
    for pattern in ["%Y-%m-%dT%H:%M:%S%.f", "%Y-%m-%dT%H:%M:%S"] {
        if let Ok(date) = NaiveDateTime::parse_from_str(&text, pattern) {
            if date.date().year() < 1900 {
                return None;
            }
            let wall = date.format("%Y-%m-%dT%H:%M:%S%.f").to_string();
            return Some(match offset {
                Some(zone) if DateTime::parse_from_rfc3339(&format!("{wall}{zone}")).is_ok() => {
                    format!("{wall}{zone}")
                }
                _ => wall,
            });
        }
    }
    DateTime::parse_from_rfc3339(&text)
        .ok()
        .map(|d| d.to_rfc3339())
}
use chrono::Datelike;

fn add_exif(report: &mut Inspection, raw: &Value, modified: SystemTime) {
    report.raw_exif = raw.clone();
    if let Some((tag, version)) = value(raw, &["ExifTool:ExifToolVersion"]) {
        report.tools.push(Field {
            key: "exiftool".into(),
            label: "ExifTool".into(),
            value: version.clone(),
            source: tag.into(),
            estimated: false,
        });
    }
    let offset = value(raw, &["ExifIFD:OffsetTimeOriginal", "ExifIFD:OffsetTime"])
        .and_then(|(_, v)| v.as_str());
    let date = [
        "Composite:SubSecDateTimeOriginal",
        "ExifIFD:DateTimeOriginal",
        "XMP-exif:DateTimeOriginal",
        "QuickTime:CreationDate",
        "Keys:CreationDate",
        "ExifIFD:CreateDate",
        "QuickTime:CreateDate",
        "XMP-xmp:CreateDate",
    ]
    .iter()
    .find_map(|tag| {
        raw.get(*tag)
            .and_then(Value::as_str)
            .and_then(|v| {
                capture_date(
                    v,
                    if tag.starts_with("ExifIFD:") {
                        offset
                    } else {
                        None
                    },
                )
            })
            .map(|v| (*tag, v))
    });
    if let Some((tag, date)) = date {
        report.field("capturedAt", "Data de captura", date.into(), tag, false);
        if tag.starts_with("QuickTime:")
            && !report
                .fields
                .last()
                .unwrap()
                .value
                .as_str()
                .is_some_and(|s| DateTime::parse_from_rfc3339(s).is_ok())
        {
            report.warnings.push(
                "A data QuickTime não informa fuso horário; o horário foi mantido como registrado."
                    .into(),
            );
        }
    } else {
        report.field(
            "capturedAt",
            "Data estimada",
            DateTime::<Utc>::from(modified).to_rfc3339().into(),
            "filesystem.modified_at (ocorrência observada)",
            true,
        );
    }
    for (key, label, keys) in [
        (
            "make",
            "Fabricante",
            &["IFD0:Make", "QuickTime:Make", "Keys:Make"][..],
        ),
        (
            "model",
            "Modelo registrado",
            &["IFD0:Model", "QuickTime:Model", "Keys:Model"][..],
        ),
        (
            "width",
            "Largura",
            &[
                "JPEG:ImageWidth",
                "PNG:ImageWidth",
                "File:ImageWidth",
                "ExifIFD:ExifImageWidth",
                "IFD0:ImageWidth",
                "QuickTime:ImageWidth",
            ][..],
        ),
        (
            "height",
            "Altura",
            &[
                "JPEG:ImageHeight",
                "PNG:ImageHeight",
                "File:ImageHeight",
                "ExifIFD:ExifImageHeight",
                "IFD0:ImageHeight",
                "QuickTime:ImageHeight",
            ][..],
        ),
        (
            "latitude",
            "Latitude",
            &["Composite:GPSLatitude", "GPS:GPSLatitude"][..],
        ),
        (
            "longitude",
            "Longitude",
            &["Composite:GPSLongitude", "GPS:GPSLongitude"][..],
        ),
        (
            "altitude",
            "Altitude",
            &["Composite:GPSAltitude", "GPS:GPSAltitude"][..],
        ),
        (
            "orientation",
            "Orientação registrada",
            &["IFD0:Orientation"][..],
        ),
        (
            "software",
            "Software registrado",
            &["IFD0:Software", "XMP-xmp:CreatorTool", "QuickTime:Software"][..],
        ),
        (
            "city",
            "Cidade registrada",
            &["IPTC:City", "XMP-photoshop:City"][..],
        ),
        (
            "region",
            "Região registrada",
            &["IPTC:Province-State", "XMP-photoshop:State"][..],
        ),
        (
            "country",
            "País registrado",
            &["IPTC:Country-PrimaryLocationName", "XMP-photoshop:Country"][..],
        ),
        (
            "sublocation",
            "Local registrado",
            &["IPTC:Sub-location", "XMP-iptcCore:Location"][..],
        ),
        (
            "lens",
            "Lente",
            &["ExifIFD:LensModel", "Composite:LensID"][..],
        ),
        ("iso", "ISO", &["ExifIFD:ISO"][..]),
        ("aperture", "Abertura", &["ExifIFD:FNumber"][..]),
        ("exposure", "Exposição", &["ExifIFD:ExposureTime"][..]),
        (
            "focalLength",
            "Distância focal",
            &["ExifIFD:FocalLength"][..],
        ),
    ] {
        if let Some((tag, v)) = value(raw, keys) {
            let v = if matches!(key, "latitude" | "longitude") {
                // Uncomposited EXIF coordinates need their hemisphere refs.
                let mut n = v.as_f64();
                if tag.starts_with("GPS:") {
                    let reference = raw
                        .get(if key == "latitude" {
                            "GPS:GPSLatitudeRef"
                        } else {
                            "GPS:GPSLongitudeRef"
                        })
                        .and_then(Value::as_str);
                    n = match reference {
                        Some("S" | "W") => n.map(|x| -x.abs()),
                        Some("N" | "E") => n.map(f64::abs),
                        _ => None,
                    };
                }
                match n.filter(|n| {
                    n.is_finite() && n.abs() <= if key == "latitude" { 90.0 } else { 180.0 }
                }) {
                    Some(n) => Value::from(n),
                    None => continue,
                }
            } else {
                v.clone()
            };
            report.field(key, label, v, tag, false);
        }
    }
    for tag in ["ExifTool:Warning", "ExifTool:Error"] {
        if let Some(v) = raw.get(tag).and_then(Value::as_str) {
            report.warnings.push(format!("ExifTool: {v}"));
        }
    }
}

fn add_probe(report: &mut Inspection, raw: &Value) -> bool {
    report.raw_probe = raw.clone();
    if let Some(version) = raw.pointer("/program_version/version") {
        report.tools.push(Field {
            key: "ffprobe".into(),
            label: "FFprobe".into(),
            value: version.clone(),
            source: "program_version.version".into(),
            estimated: false,
        });
    }
    let video = raw
        .get("streams")
        .and_then(Value::as_array)
        .and_then(|streams| {
            streams
                .iter()
                .enumerate()
                .find(|(_, s)| s["codec_type"] == "video")
        });
    let Some((index, stream)) = video else {
        return false;
    };
    for (key, label, property) in [
        ("width", "Largura", "width"),
        ("height", "Altura", "height"),
        ("codec", "Codec de vídeo", "codec_name"),
        ("pixelFormat", "Formato de pixels", "pix_fmt"),
        ("frameRate", "Taxa de quadros registrada", "avg_frame_rate"),
    ] {
        if let Some(v) = stream.get(property) {
            report.fields.retain(|f| f.key != key);
            report.field(
                key,
                label,
                v.clone(),
                &format!("FFprobe.streams[{index}].{property}"),
                false,
            );
        }
    }
    for (key, label, pointer) in [
        ("duration", "Duração (segundos)", "/format/duration"),
        ("container", "Contêiner", "/format/format_name"),
        ("bitrate", "Taxa de bits", "/format/bit_rate"),
    ] {
        if let Some(v) = raw.pointer(pointer) {
            report.field(key, label, v.clone(), &format!("FFprobe{pointer}"), false);
        }
    }
    if let Some(audio) = raw
        .get("streams")
        .and_then(Value::as_array)
        .and_then(|s| s.iter().find(|s| s["codec_type"] == "audio"))
    {
        report.field(
            "audioCodec",
            "Codec de áudio",
            audio["codec_name"].clone(),
            "FFprobe.streams[audio].codec_name",
            false,
        );
    }
    if let Some(rotation) = stream
        .get("side_data_list")
        .and_then(Value::as_array)
        .and_then(|data| data.iter().find_map(|v| v.get("rotation")))
    {
        report.field(
            "rotation",
            "Rotação (graus)",
            rotation.clone(),
            &format!("FFprobe.streams[{index}].side_data_list.rotation"),
            false,
        );
    }
    if report
        .fields
        .iter()
        .find(|f| f.key == "capturedAt")
        .is_some_and(|f| f.estimated)
    {
        if let Some(date) = stream
            .pointer("/tags/creation_time")
            .or_else(|| raw.pointer("/format/tags/creation_time"))
            .and_then(Value::as_str)
            .and_then(|s| capture_date(s, None))
        {
            report.fields.retain(|f| f.key != "capturedAt");
            report.field(
                "capturedAt",
                "Data de criação do vídeo",
                date.into(),
                "FFprobe.tags.creation_time",
                false,
            );
        }
    }
    true
}

pub fn inspect(
    path: &Path,
    extension: &str,
    sha: &str,
    cache: &Path,
    occurrence: i64,
    cancel: &CancellationToken,
) -> Result<Inspection, String> {
    let family = formats::family(extension);
    let meta = fs::metadata(path).map_err(|e| e.to_string())?;
    let mut report = Inspection {
        version: VERSION,
        family: family.as_str().into(),
        state: "unknown".into(),
        validation_tool: "lumina".into(),
        validation_detail: "Leitura ainda não concluída".into(),
        metadata_state: "unavailable".into(),
        preview_state: "unavailable".into(),
        fields: vec![],
        tools: vec![],
        warnings: vec![],
        inspected_at: Utc::now().to_rfc3339(),
        metadata_read_at: None,
        occurrence_id: occurrence,
        raw_exif: Value::Null,
        raw_probe: Value::Null,
    };
    if meta.len() == 0 {
        report.state = "invalid".into();
        report.validation_detail = "O arquivo está vazio.".into();
        return Ok(report);
    }
    // Reuse the bounded image decoder for common raster formats. A failed
    // derivative never changes the independent validation result.
    if matches!(
        extension,
        "jpg" | "jpeg" | "jpe" | "png" | "gif" | "bmp" | "tif" | "tiff" | "webp"
    ) {
        let validation = media::validate(path, extension, cancel);
        report.validation_tool = validation.tool;
        report.validation_detail = validation.details;
        report.state = match validation.state {
            media::ValidationState::Valid => "decoded",
            media::ValidationState::Corrupted => "invalid",
            media::ValidationState::ValidWithoutPreview
            | media::ValidationState::UnsupportedFormat => "unsupported",
            _ => "unknown",
        }
        .into();
        if report.state == "invalid" {
            return Ok(report);
        }
    }
    let spec = ProcessSpec::new("ExifTool", "exiftool")
        .args([
            "-json",
            "-G1",
            "-n",
            "-ExifToolVersion",
            "-DateTimeOriginal",
            "-SubSecDateTimeOriginal",
            "-SubSecTimeOriginal",
            "-SerialNumber",
            "-BurstUUID",
            "-SequenceFileNumber",
            "-SequenceNumber",
            "-ReleaseMode2",
            "-CreateDate",
            "-CreationDate",
            "-OffsetTimeOriginal",
            "-OffsetTime",
            "-Make",
            "-Model",
            "-ImageWidth",
            "-ImageHeight",
            "-GPSLatitude",
            "-GPSLongitude",
            "-GPSLatitudeRef",
            "-GPSLongitudeRef",
            "-GPSAltitude",
            "-Orientation",
            "-Software",
            "-CreatorTool",
            "-City",
            "-State",
            "-Province-State",
            "-Country",
            "-Country-PrimaryLocationName",
            "-Sub-location",
            "-Location",
            "-LensModel",
            "-ISO",
            "-FNumber",
            "-ExposureTime",
            "-FocalLength",
            "-Warning",
            "-Error",
            path.to_string_lossy().as_ref(),
        ])
        .timeout(Duration::from_secs(30))
        .logical("Source metadata (read only)");
    match process::run(spec, cancel) {
        Ok(out) => match serde_json::from_slice::<Vec<Value>>(&out.stdout)
            .ok()
            .and_then(|v| v.into_iter().next())
        {
            Some(raw) => {
                report.metadata_state = "extracted".into();
                report.metadata_read_at = Some(Utc::now().to_rfc3339());
                add_exif(
                    &mut report,
                    &raw,
                    meta.modified().map_err(|e| e.to_string())?,
                );
            }
            None => report
                .warnings
                .push("ExifTool não retornou metadados válidos.".into()),
        },
        Err(error) => {
            if error.kind == ProcessErrorKind::Canceled {
                return Err("JOB_CANCELED".into());
            }
            report
                .warnings
                .push(format!("Metadados indisponíveis: {}", error.message));
        }
    }
    if report.fields.iter().all(|f| f.key != "capturedAt") {
        add_exif(
            &mut report,
            &Value::Null,
            meta.modified().map_err(|e| e.to_string())?,
        );
    }
    if family == MediaFamily::Video {
        let spec = ProcessSpec::new("FFprobe", "ffprobe")
            .args([
                "-v",
                "error",
                "-show_program_version",
                "-show_streams",
                "-show_format",
                "-of",
                "json",
                path.to_string_lossy().as_ref(),
            ])
            .timeout(Duration::from_secs(30))
            .logical("Source video metadata");
        match process::run(spec, cancel) {
            Ok(out) => match serde_json::from_slice::<Value>(&out.stdout) {
                Ok(raw) if add_probe(&mut report, &raw) => {
                    report.state = "structure_read".into();
                    report.validation_tool = "FFprobe".into();
                    report.validation_detail="Contêiner e stream de vídeo identificados; decodificação completa não executada.".into();
                }
                _ => {
                    report.state = "invalid".into();
                    report.validation_detail =
                        "O contêiner não apresenta um stream de vídeo reconhecido.".into();
                }
            },
            Err(error) => {
                if error.kind == ProcessErrorKind::Canceled {
                    return Err("JOB_CANCELED".into());
                }
                report.warnings.push(format!(
                    "Não foi possível examinar o vídeo: {}",
                    error.message
                ));
            }
        }
    } else if family == MediaFamily::Raw {
        let validation = media::validate(path, extension, cancel);
        report.validation_tool = validation.tool;
        report.validation_detail = validation.details;
        report.state = match validation.state {
            // ExifTool diagnostics can also mean an unsupported RAW variant.
            // Keep that uncertainty; an embedded-preview error is not proof
            // that the original sensor data is corrupt.
            media::ValidationState::Corrupted => "unknown",
            media::ValidationState::Valid | media::ValidationState::ValidWithoutPreview => {
                "structure_read"
            }
            media::ValidationState::UnsupportedFormat => "unsupported",
            _ => "unknown",
        }
        .into();
    }
    if !formats::descriptor(extension).thumbnail {
        report.preview_state = "not_supported".into();
        if report.state == "unknown" {
            report.state = "unsupported".into();
        }
        return Ok(report);
    }
    if report.state != "invalid" {
        if let Some(version) = ffmpeg_version(cancel) {
            report.tools.push(Field {
                key: "ffmpeg".into(),
                label: "FFmpeg".into(),
                value: version.into(),
                source: "ffmpeg -version".into(),
                estimated: false,
            });
        }
        match media::generate_thumbnail(path, extension, sha, cache, cancel) {
            Ok(_) => {
                report.preview_state = "ready".into();
                if family == MediaFamily::Video {
                    report.state = "sample_decoded".into();
                    report.validation_tool = "FFprobe + FFmpeg".into();
                    report.validation_detail="Stream identificado e primeiro quadro decodificado. O restante do vídeo não foi validado integralmente.".into();
                } else if family == MediaFamily::Photo && report.state == "unknown" {
                    report.state = "decoded".into();
                    report.validation_tool = "FFmpeg".into();
                    report.validation_detail = "Um quadro da imagem foi decodificado.".into();
                }
            }
            Err(error) => {
                if cancel.is_cancelled() {
                    return Err("JOB_CANCELED".into());
                }
                report.preview_state = "error".into();
                report
                    .warnings
                    .push(format!("Prévia indisponível: {error}"));
            }
        }
    }
    if cancel.is_cancelled() {
        return Err("JOB_CANCELED".into());
    }
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn report() -> Inspection {
        serde_json::from_value(serde_json::json!({"version":1,"family":"photo","state":"unknown","validationTool":"test","validationDetail":"test","metadataState":"extracted","previewState":"unavailable","fields":[],"tools":[],"warnings":[],"inspectedAt":"now","occurrenceId":1})).unwrap()
    }
    #[test]
    fn dates_preserve_calendar_and_offset_and_invalid_camera_dates_use_observed_mtime() {
        assert_eq!(
            capture_date("2020:12:31 23:45:00", Some("-03:00")).unwrap(),
            "2020-12-31T23:45:00-03:00"
        );
        assert_eq!(
            capture_date("2020:12:31 23:45:00", None).unwrap(),
            "2020-12-31T23:45:00"
        );
        let mut r = report();
        add_exif(
            &mut r,
            &serde_json::json!({"ExifIFD:DateTimeOriginal":"0000:00:00 00:00:00"}),
            SystemTime::UNIX_EPOCH,
        );
        assert!(r.fields[0].estimated);
        assert!(r.fields[0].source.starts_with("filesystem."));
    }
    #[test]
    fn gps_hemispheres_are_applied_and_raw_equipment_codes_remain_unchanged() {
        let mut r = report();
        add_exif(
            &mut r,
            &serde_json::json!({"GPS:GPSLatitude":23.5,"GPS:GPSLatitudeRef":"S","GPS:GPSLongitude":46.5,"GPS:GPSLongitudeRef":"W","IFD0:Make":"DJI","IFD0:Model":"unmapped-code"}),
            SystemTime::UNIX_EPOCH,
        );
        assert_eq!(
            r.fields.iter().find(|f| f.key == "latitude").unwrap().value,
            -23.5
        );
        assert_eq!(
            r.fields
                .iter()
                .find(|f| f.key == "longitude")
                .unwrap()
                .value,
            -46.5
        );
        assert_eq!(
            r.fields.iter().find(|f| f.key == "model").unwrap().value,
            "unmapped-code"
        );
        let mut unknown = report();
        add_exif(
            &mut unknown,
            &serde_json::json!({"GPS:GPSLatitude":23.5}),
            SystemTime::UNIX_EPOCH,
        );
        assert!(!unknown.fields.iter().any(|f| f.key == "latitude"));
    }
    #[test]
    fn video_fields_have_sources_and_audio_only_is_not_accepted_as_video() {
        let mut r = report();
        let raw = serde_json::json!({"streams":[{"codec_type":"video","width":1920,"height":1080,"codec_name":"h264","side_data_list":[{"rotation":90}]}],"format":{"duration":"11.5"}});
        assert!(add_probe(&mut r, &raw));
        assert_eq!(
            r.fields.iter().find(|f| f.key == "rotation").unwrap().value,
            90
        );
        assert!(r
            .fields
            .iter()
            .find(|f| f.key == "width")
            .unwrap()
            .source
            .contains("FFprobe"));
        assert!(!add_probe(
            &mut r,
            &serde_json::json!({"streams":[{"codec_type":"audio"}]})
        ));
    }

    #[test]
    fn fractional_exif_capture_time_takes_priority_and_preserves_clock_basis() {
        for (value, expected) in [
            ("2025:05:01 12:00:00.123", "2025-05-01T12:00:00.123"),
            (
                "2025:05:01 12:00:00.123-03:00",
                "2025-05-01T12:00:00.123-03:00",
            ),
        ] {
            let mut r = report();
            add_exif(
                &mut r,
                &serde_json::json!({"ExifIFD:DateTimeOriginal":"2025:05:01 12:00:00","Composite:SubSecDateTimeOriginal":value}),
                SystemTime::UNIX_EPOCH,
            );
            let date = r.fields.iter().find(|f| f.key == "capturedAt").unwrap();
            assert_eq!(date.value, expected);
            assert!(!date.estimated);
            assert_eq!(date.source, "Composite:SubSecDateTimeOriginal");
        }
    }
    #[test]
    fn failed_metadata_retry_does_not_erase_previous_gps_or_capture_data() {
        let mut previous = report();
        add_exif(
            &mut previous,
            &serde_json::json!({"ExifIFD:DateTimeOriginal":"2018:05:04 11:09:43","Composite:GPSLatitude":-23.5,"Composite:GPSLongitude":-46.5}),
            SystemTime::UNIX_EPOCH,
        );
        let mut retried = report();
        retried.metadata_state = "unavailable".into();
        add_exif(&mut retried, &Value::Null, SystemTime::UNIX_EPOCH);
        retried.preserve_metadata(&previous);
        assert_eq!(
            retried
                .fields
                .iter()
                .find(|f| f.key == "latitude")
                .unwrap()
                .value,
            -23.5
        );
        assert!(
            !retried
                .fields
                .iter()
                .find(|f| f.key == "capturedAt")
                .unwrap()
                .estimated
        );
        assert_eq!(retried.raw_exif, previous.raw_exif);
        assert_eq!(retried.metadata_read_at.as_deref(), Some("now"));
    }
}
