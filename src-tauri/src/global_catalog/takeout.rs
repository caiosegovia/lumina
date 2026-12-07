//! Supplemental Google Photos evidence. Never rewrite media files.
use super::*;
use crate::source_media::{Field, Inspection};
use chrono::Datelike;
use serde_json::Value;
pub(super) const SCHEMA:&str="CREATE TABLE takeout_sidecars(path TEXT PRIMARY KEY,run_id TEXT NOT NULL REFERENCES inventory_runs(id),directory TEXT NOT NULL,title TEXT,data_json TEXT,sha256 TEXT,state TEXT NOT NULL,last_error TEXT);CREATE INDEX idx_takeout_match ON takeout_sidecars(directory,title,run_id);";
const MAX_JSON: u64 = 2 * 1024 * 1024;
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub indexed: i64,
    pub matched: i64,
    pub invalid: i64,
    pub unmatched: i64,
}
pub(super) fn summary(conn: &Connection, run: &str) -> Result<Option<Summary>> {
    let (indexed,matched,invalid):(i64,i64,i64)=conn.query_row("SELECT COALESCE(SUM(t.state='indexed'),0),COALESCE(SUM(t.state='indexed' AND EXISTS(SELECT 1 FROM source_files f WHERE f.last_run_id=t.run_id AND f.filename=t.title AND f.path=t.directory||?2||t.title AND f.state='observed')),0),COALESCE(SUM(t.state='invalid'),0) FROM takeout_sidecars t WHERE t.run_id=?1",params![run,std::path::MAIN_SEPARATOR.to_string()],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).map_err(err)?;
    Ok((indexed + invalid > 0).then_some(Summary {
        indexed,
        matched,
        invalid,
        unmatched: indexed - matched,
    }))
}
pub(super) fn index(conn: &Connection, run: &str, path: &Path) -> Result<()> {
    let name = path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase();
    let recognizable = name.contains(".supplemental-")
        || name.ends_with(".jpg.json")
        || name.ends_with(".mp4.json")
        || name.ends_with(".jpeg.json")
        || name.ends_with(".heic.json");
    let load = (|| -> Result<Option<(String, String, String)>> {
        let meta = fs::symlink_metadata(path).map_err(err)?;
        if is_link(&meta) || !meta.is_file() || meta.len() > MAX_JSON {
            return Err("JSON suplementar maior que o limite ou não é um arquivo comum.".into());
        }
        use std::io::Read;
        let mut bytes = Vec::new();
        File::open(path)
            .map_err(err)?
            .take(MAX_JSON + 1)
            .read_to_end(&mut bytes)
            .map_err(err)?;
        if bytes.len() > MAX_JSON as usize {
            return Err("JSON suplementar excedeu o limite.".into());
        }
        let data: Value =
            serde_json::from_slice(&bytes).map_err(|_| "JSON suplementar inválido.")?;
        let Some(title) = data.get("title").and_then(Value::as_str) else {
            return Ok(None);
        };
        if !data.is_object()
            || (!data.get("photoTakenTime").is_some_and(Value::is_object)
                && !data.get("creationTime").is_some_and(Value::is_object))
        {
            return Ok(None);
        }
        if title.is_empty() || title.len() > 1024 || title.contains(['\\', '/']) {
            return Err("Título suplementar incompatível com um nome de mídia.".into());
        }
        use sha2::{Digest, Sha256};
        Ok(Some((
            title.into(),
            serde_json::to_string(&data).map_err(err)?,
            format!("{:x}", Sha256::digest(&bytes)),
        )))
    })();
    let (title, data, sha, state, error) = match load {
        Ok(Some((t, d, s))) => (Some(t), Some(d), Some(s), "indexed", None),
        Ok(None) => return Ok(()),
        Err(error) if recognizable => (None, None, None, "invalid", Some(error)),
        Err(_) => return Ok(()),
    };
    conn.execute("INSERT INTO takeout_sidecars VALUES(?1,?2,?3,?4,?5,?6,?7,?8)ON CONFLICT(path)DO UPDATE SET run_id=excluded.run_id,directory=excluded.directory,title=excluded.title,data_json=excluded.data_json,sha256=excluded.sha256,state=excluded.state,last_error=excluded.last_error",params![path.to_string_lossy(),run,path.parent().ok_or("JSON sem pasta.")?.to_string_lossy(),title,data,sha,state,error]).map_err(err)?;
    Ok(())
}
fn put(
    report: &mut Inspection,
    key: &str,
    label: &str,
    value: Value,
    source: &str,
    estimated: bool,
) {
    report.fields.retain(|f| f.key != key);
    report.fields.push(Field {
        key: key.into(),
        label: label.into(),
        value,
        source: source.into(),
        estimated,
    });
}
fn warning(report: &mut Inspection, text: &str) {
    if !report.warnings.iter().any(|s| s == text) {
        report.warnings.push(text.into());
    }
}
pub(super) fn enrich(conn: &Connection, id: i64, report: &mut Inspection) -> Result<bool> {
    let old = serde_json::to_string(report).map_err(err)?;
    let mut stmt=conn.prepare("SELECT t.data_json,t.sha256,MIN(t.path) FROM source_files f JOIN takeout_sidecars t ON t.run_id=f.last_run_id AND t.title=f.filename AND t.directory=substr(f.path,1,length(f.path)-length(f.filename)-1) WHERE f.content_id=?1 AND f.state='observed' AND t.state='indexed' GROUP BY t.sha256 ORDER BY t.sha256 LIMIT 2").map_err(err)?;
    let candidates = stmt
        .query_map([id], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })
        .map_err(err)?
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(err)?;
    if candidates.is_empty() {
        return Ok(false);
    }
    let sha = &candidates[0].1;
    if candidates.iter().any(|(_, s, _)| s != sha) {
        warning(report,"Há JSONs Takeout diferentes para este conteúdo. As informações foram mantidas separadas, sem escolher uma data automaticamente.");
        return Ok(old != serde_json::to_string(report).map_err(err)?);
    }
    let data: Value = serde_json::from_str(&candidates[0].0).map_err(err)?;
    let source = format!(
        "Google Takeout · {}",
        Path::new(&candidates[0].2)
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
    );
    put(
        report,
        "takeoutReceipt",
        "JSON Takeout conferido",
        sha.clone().into(),
        &source,
        false,
    );
    if let Some(timestamp) = data.pointer("/photoTakenTime/timestamp").and_then(|v| {
        v.as_str()
            .and_then(|s| s.parse::<i64>().ok())
            .or_else(|| v.as_i64())
    }) {
        if let Some(date) = chrono::DateTime::<Utc>::from_timestamp(timestamp, 0)
            .filter(|d| d.year() >= 1900 && d.year() <= 2200)
        {
            let value = date.to_rfc3339();
            put(
                report,
                "takeoutCapturedAt",
                "Data no Google Fotos (UTC)",
                value.clone().into(),
                &format!("{source} · photoTakenTime.timestamp"),
                false,
            );
            if !report
                .fields
                .iter()
                .any(|f| f.key == "capturedAt" && !f.estimated)
            {
                put(
                    report,
                    "capturedAt",
                    "Data de captura",
                    value.into(),
                    &format!("{source} · photoTakenTime.timestamp"),
                    false,
                );
            } else {
                let existing = report
                    .fields
                    .iter()
                    .find(|f| f.key == "capturedAt")
                    .and_then(|f| f.value.as_str());
                if existing.is_some_and(|s| {
                    chrono::DateTime::parse_from_rfc3339(s)
                        .is_ok_and(|t| (t.timestamp() - timestamp).abs() > 1)
                }) {
                    warning(report,"A data do Google Fotos difere da data já registrada. A data selecionada foi preservada; confira as duas informações.");
                }
            }
        }
    }
    for name in ["geoDataExif", "geoData"] {
        let coordinates = data
            .get(name)
            .and_then(|g| Some((g.get("latitude")?.as_f64()?, g.get("longitude")?.as_f64()?)));
        if let Some((lat, lon)) = coordinates.filter(|(lat, lon)| {
            (-90.0..=90.0).contains(lat)
                && (-180.0..=180.0).contains(lon)
                && (*lat != 0.0 || *lon != 0.0)
        }) {
            put(
                report,
                "takeoutLatitude",
                "Latitude no Google Fotos",
                lat.into(),
                &format!("{source} · {name}"),
                false,
            );
            put(
                report,
                "takeoutLongitude",
                "Longitude no Google Fotos",
                lon.into(),
                &format!("{source} · {name}"),
                false,
            );
            let has = report.fields.iter().any(|f| f.key == "latitude")
                && report.fields.iter().any(|f| f.key == "longitude");
            if !has {
                put(
                    report,
                    "latitude",
                    "Latitude",
                    lat.into(),
                    &format!("{source} · {name}"),
                    false,
                );
                put(
                    report,
                    "longitude",
                    "Longitude",
                    lon.into(),
                    &format!("{source} · {name}"),
                    false,
                );
            }
            break;
        }
    }
    if let Some(text) = data
        .get("description")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
    {
        put(
            report,
            "takeoutDescription",
            "Descrição no Google Fotos",
            text.chars().take(4000).collect::<String>().into(),
            &source,
            false,
        );
    }
    Ok(old != serde_json::to_string(report).map_err(err)?)
}
