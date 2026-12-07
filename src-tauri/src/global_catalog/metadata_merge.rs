//! Reconciled values are catalog overlays with frozen donor provenance. Encoding,
//! dimensions, software and other version-specific attributes are never merged.
use super::*;
use crate::source_media::{Field, Inspection};
use rusqlite::TransactionBehavior;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
pub(super) const SOURCE_PREFIX: &str = "Reunido da versão #";
const KEYS: &[&str] = &[
    "capturedAt",
    "make",
    "model",
    "location",
    "altitude",
    "iso",
    "aperture",
    "exposure",
    "focalLength",
    "city",
    "region",
    "country",
];
#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Entry {
    donor_id: i64,
    donor_sha256: String,
    donor_name: String,
    fields: Vec<Field>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Offer {
    pub key: String,
    pub label: String,
    pub current: Option<Value>,
    pub value: Value,
    pub sources: Vec<Field>,
    pub conflict: bool,
    pub suggested: bool,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Proposal {
    pub revision: i64,
    pub target: Content,
    pub donor: Content,
    pub fields: Vec<Offer>,
    pub signature: String,
    pub manual_fields: Vec<String>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Change {
    pub expected_revision: i64,
    pub target: i64,
    pub donor: i64,
    pub fields: Vec<String>,
    pub signature: String,
}
fn fields(report: &Inspection, key: &str) -> Vec<Field> {
    if key == "location" {
        ["latitude", "longitude"]
            .into_iter()
            .filter_map(|key| report.fields.iter().find(|f| f.key == key).cloned())
            .collect()
    } else {
        report
            .fields
            .iter()
            .find(|f| f.key == key)
            .cloned()
            .into_iter()
            .collect()
    }
}
fn value(fields: &[Field], key: &str) -> Option<Value> {
    if key == "location" {
        if fields.is_empty() {
            None
        } else {
            Some(
                serde_json::json!({"latitude":fields.iter().find(|f|f.key=="latitude").map(|f|&f.value),"longitude":fields.iter().find(|f|f.key=="longitude").map(|f|&f.value)}),
            )
        }
    } else {
        fields.first().map(|f| f.value.clone())
    }
}
fn valid(key: &str, fields: &[Field]) -> bool {
    if !KEYS.contains(&key)
        || fields
            .iter()
            .any(|f| f.estimated || f.source.len() > 4096 || f.label.len() > 200)
    {
        return false;
    }
    if key == "location" {
        return fields.len() == 2
            && fields
                .iter()
                .filter(|f| {
                    f.key == "latitude"
                        && f.value
                            .as_f64()
                            .is_some_and(|v| v.is_finite() && (-90.0..=90.0).contains(&v))
                })
                .count()
                == 1
            && fields
                .iter()
                .filter(|f| {
                    f.key == "longitude"
                        && f.value
                            .as_f64()
                            .is_some_and(|v| v.is_finite() && (-180.0..=180.0).contains(&v))
                })
                .count()
                == 1;
    }
    if fields.len() != 1 || fields[0].key != key {
        return false;
    }
    let v = &fields[0].value;
    match key {
        "altitude" => v.as_f64().is_some_and(|v| v.is_finite()),
        "iso" | "aperture" | "exposure" | "focalLength" => {
            v.as_f64().is_some_and(|v| v.is_finite() && v > 0.0)
        }
        "capturedAt" => v.as_str().is_some_and(|s| {
            s.len() <= 40
                && (chrono::DateTime::parse_from_rfc3339(s).is_ok()
                    || chrono::NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M:%S%.f").is_ok())
        }),
        _ => v
            .as_str()
            .is_some_and(|s| !s.trim().is_empty() && s.len() <= 1000),
    }
}
pub(super) fn apply(value: &Value, report: &mut Inspection) -> Result<()> {
    let entries: BTreeMap<String, Entry> = serde_json::from_value(value.clone()).map_err(err)?;
    if entries.len() > KEYS.len() {
        return Err("Conjunto de metadados reunidos inválido.".into());
    }
    for (key, entry) in entries {
        if !valid(&key, &entry.fields)
            || entry.donor_id <= 0
            || entry.donor_sha256.len() != 64
            || !entry.donor_sha256.bytes().all(|b| b.is_ascii_hexdigit())
            || entry.donor_name.len() > 1000
        {
            return Err("Origem dos metadados reunidos inválida.".into());
        }
        for mut field in entry.fields {
            report.fields.retain(|f| f.key != field.key);
            field.source = format!(
                "{SOURCE_PREFIX}{} ({}, SHA-256 {}); {}",
                entry.donor_id, entry.donor_name, entry.donor_sha256, field.source
            );
            report.fields.push(field);
        }
    }
    Ok(())
}
fn proposal(conn: &Connection, target: i64, donor: i64) -> Result<Proposal> {
    if target == donor || groups::capture_id(conn, target)? != groups::capture_id(conn, donor)? {
        return Err(
            "Vincule primeiro as versões à mesma captura. Um burst mantém capturas distintas."
                .into(),
        );
    }
    let a = version_proposals::report(conn, target)?
        .ok_or("Leia os metadados da versão de destino primeiro.")?;
    let b = version_proposals::report(conn, donor)?
        .ok_or("Leia os metadados da versão de origem primeiro.")?;
    let manual_fields = {
        let mut s=conn.prepare("SELECT field FROM metadata_overrides WHERE content_id=?1 AND field<>'reconciled' ORDER BY field").map_err(err)?;
        let rows = s
            .query_map([target], |r| r.get::<_, String>(0))
            .map_err(err)?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(err)?;
        rows
    };
    let mut p = Proposal {
        revision: review::revision(conn)?,
        target: review::content(conn, target)?,
        donor: review::content(conn, donor)?,
        fields: vec![],
        signature: String::new(),
        manual_fields,
    };
    for key in KEYS {
        // Explicit target adjustments take precedence. Ask the user to remove
        // those adjustments instead of storing a hidden, ineffective merge.
        if p.manual_fields.iter().any(|f| f == key) {
            continue;
        }
        let offered = fields(&b, key);
        if !valid(key, &offered) {
            continue;
        }
        let previous = fields(&a, key);
        let current = value(&previous, key);
        let offered_value = value(&offered, key).ok_or("Oferta inválida")?;
        let trusted = previous.iter().any(|f| !f.estimated);
        if current.as_ref() == Some(&offered_value) && trusted {
            continue;
        }
        let label = if *key == "location" {
            "Localização (GPS)".into()
        } else {
            offered[0].label.clone()
        };
        p.fields.push(Offer {
            key: (*key).into(),
            label,
            current,
            value: offered_value,
            sources: offered,
            conflict: trusted,
            suggested: !trusted,
        });
    }
    p.signature = format!(
        "{:x}",
        Sha256::digest(serde_json::to_vec(&(&p, &a, &b)).map_err(err)?)
    );
    Ok(p)
}
fn write_overlay(conn: &Connection, target: i64, new: Option<&str>, kind: &str) -> Result<i64> {
    let old: Option<String> = conn
        .query_row(
            "SELECT value_json FROM metadata_overrides WHERE content_id=?1 AND field='reconciled'",
            [target],
            |r| r.get(0),
        )
        .optional()
        .map_err(err)?;
    let json: String = conn
        .query_row(
            "SELECT report_json FROM content_media WHERE content_id=?1",
            [target],
            |r| r.get(0),
        )
        .map_err(err)?;
    let mut report: Inspection = serde_json::from_str(&json).map_err(err)?;
    metadata_edits::restore_base(conn, target, &mut report)?;
    if let Some(new) = new {
        conn.execute("INSERT INTO metadata_overrides VALUES(?1,'reconciled',?2,?3) ON CONFLICT(content_id,field) DO UPDATE SET value_json=excluded.value_json,updated_at=excluded.updated_at",params![target,new,now()]).map_err(err)?;
    } else {
        conn.execute(
            "DELETE FROM metadata_overrides WHERE content_id=?1 AND field='reconciled'",
            [target],
        )
        .map_err(err)?;
    }
    takeout::enrich(conn, target, &mut report)?;
    metadata_edits::apply(conn, target, &mut report)?;
    conn.execute(
        "UPDATE content_media SET report_json=?2 WHERE content_id=?1",
        params![target, serde_json::to_string(&report).map_err(err)?],
    )
    .map_err(err)?;
    conn.execute("DELETE FROM media_signals WHERE content_id=?1", [target])
        .map_err(err)?;
    groups::index_metadata(conn, target)?;
    conn.execute("INSERT INTO metadata_history(content_id,field,old_json,new_json,created_at) VALUES(?1,?2,?3,?4,?5)",params![target,kind,old,new,now()]).map_err(err)?;
    conn.execute_batch("UPDATE review_clock SET revision=revision+1;UPDATE archive_generation SET revision=revision+1;").map_err(err)?;
    review::revision(conn)
}
impl Workspace {
    pub fn metadata_merge_proposal(&self, target: i64, donor: i64) -> Result<Proposal> {
        let mut conn = self.open()?;
        let tx = conn.transaction().map_err(err)?;
        proposal(&tx, target, donor)
    }
    pub fn merge_metadata(&self, change: Change) -> Result<i64> {
        {
            let _work = self.work_slot()?;
        }
        let _media = self.media_gate.lock().map_err(err)?;
        let mut conn = self.open()?;
        let tx = conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(err)?;
        review::check_revision(&tx, change.expected_revision)?;
        let p = proposal(&tx, change.target, change.donor)?;
        if p.signature != change.signature {
            return Err("Os metadados mudaram. Atualize a proposta antes de reunir.".into());
        }
        let keys: BTreeSet<_> = change.fields.iter().collect();
        if keys.is_empty() || keys.len() != change.fields.len() || keys.len() > KEYS.len() {
            return Err("Selecione campos diferentes para reunir.".into());
        }
        let old:Option<String>=tx.query_row("SELECT value_json FROM metadata_overrides WHERE content_id=?1 AND field='reconciled'",[change.target],|r|r.get(0)).optional().map_err(err)?;
        let mut entries: BTreeMap<String, Entry> = old
            .as_deref()
            .map(serde_json::from_str)
            .transpose()
            .map_err(err)?
            .unwrap_or_default();
        for key in keys {
            let offer = p
                .fields
                .iter()
                .find(|f| &f.key == key)
                .ok_or("Um campo não está disponível nesta proposta. Atualize os metadados.")?;
            entries.insert(
                key.clone(),
                Entry {
                    donor_id: p.donor.id,
                    donor_sha256: p.donor.sha256.clone(),
                    donor_name: p.donor.filename.clone(),
                    fields: offer.sources.clone(),
                },
            );
        }
        let new = serde_json::to_string(&entries).map_err(err)?;
        let revision = write_overlay(&tx, change.target, Some(&new), "reconciled")?;
        tx.commit().map_err(err)?;
        Ok(revision)
    }
    pub fn undo_metadata_merge(&self, target: i64, expected: i64) -> Result<i64> {
        {
            let _work = self.work_slot()?;
        }
        let _media = self.media_gate.lock().map_err(err)?;
        let mut conn = self.open()?;
        let tx = conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(err)?;
        review::check_revision(&tx, expected)?;
        let latest:Option<(String,Option<String>)>=tx.query_row("SELECT field,old_json FROM metadata_history WHERE content_id=?1 ORDER BY id DESC LIMIT 1",[target],|r|Ok((r.get(0)?,r.get(1)?))).optional().map_err(err)?;
        let Some((_, previous)) = latest.filter(|v| v.0 == "reconciled") else {
            return Err("A última alteração de metadados deste arquivo não é uma conciliação disponível para desfazer.".into());
        };
        let revision = write_overlay(&tx, target, previous.as_deref(), "reconciled_undo")?;
        tx.commit().map_err(err)?;
        Ok(revision)
    }
}
#[tauri::command]
pub async fn global_metadata_merge_proposal(
    target: i64,
    donor: i64,
    state: tauri::State<'_, Shared>,
) -> Result<Proposal> {
    let w = state.inner().clone();
    blocking(move || w.metadata_merge_proposal(target, donor)).await
}
#[tauri::command]
pub async fn merge_global_metadata(change: Change, state: tauri::State<'_, Shared>) -> Result<i64> {
    let w = state.inner().clone();
    blocking(move || w.merge_metadata(change)).await
}
#[tauri::command]
pub async fn undo_global_metadata_merge(
    target: i64,
    expected_revision: i64,
    state: tauri::State<'_, Shared>,
) -> Result<i64> {
    let w = state.inner().clone();
    blocking(move || w.undo_metadata_merge(target, expected_revision)).await
}
