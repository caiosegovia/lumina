//! Effective catalog fields are separate from embedded/Takeout evidence.
use super::*;
use crate::source_media::{Field, Inspection};
use serde_json::Value;
pub(super) const SCHEMA:&str="
CREATE TABLE metadata_bases(content_id INTEGER PRIMARY KEY REFERENCES contents(id),report_json TEXT NOT NULL);
CREATE TABLE metadata_overrides(content_id INTEGER NOT NULL REFERENCES contents(id),field TEXT NOT NULL,value_json TEXT NOT NULL,updated_at TEXT NOT NULL,PRIMARY KEY(content_id,field));
CREATE TABLE metadata_history(id INTEGER PRIMARY KEY,content_id INTEGER NOT NULL REFERENCES contents(id),field TEXT NOT NULL,old_json TEXT,new_json TEXT,created_at TEXT NOT NULL);
CREATE INDEX idx_metadata_history ON metadata_history(content_id,id DESC);
CREATE INDEX IF NOT EXISTS idx_takeout_run ON takeout_sidecars(run_id,state);
CREATE INDEX IF NOT EXISTS idx_source_takeout ON source_files(last_run_id,filename,path);
";
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Override {
    pub field: String,
    pub value: Value,
    pub updated_at: String,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Event {
    pub id: i64,
    pub field: String,
    pub before: Option<Value>,
    pub after: Option<Value>,
    pub created_at: String,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct State {
    pub revision: i64,
    pub overrides: Vec<Override>,
    pub history: Vec<Event>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Change {
    pub expected_revision: i64,
    pub content_id: i64,
    pub field: String,
    pub value: Option<Value>,
}
const MANUAL: &str = "Ajuste manual no catálogo";
fn validate(field: &str, value: &Value) -> Result<()> {
    match field {
        "capturedAt" => {
            use chrono::Datelike;
            let text = value
                .as_str()
                .filter(|s| s.len() <= 40)
                .ok_or("Informe uma data de captura.")?;
            let year = chrono::DateTime::parse_from_rfc3339(text)
                .map(|d| d.year())
                .or_else(|_| {
                    chrono::NaiveDateTime::parse_from_str(text, "%Y-%m-%dT%H:%M:%S%.f")
                        .map(|d| d.year())
                })
                .map_err(|_| "Use ano-mês-diaThora:minuto:segundo, com fuso quando conhecido.")?;
            if !(1900..=2200).contains(&year) {
                return Err("A data precisa estar entre 1900 e 2200.".into());
            }
        }
        "location" => {
            let lat = value
                .get("latitude")
                .and_then(Value::as_f64)
                .ok_or("Informe latitude e longitude.")?;
            let lon = value
                .get("longitude")
                .and_then(Value::as_f64)
                .ok_or("Informe latitude e longitude.")?;
            if !(-90.0..=90.0).contains(&lat) || !(-180.0..=180.0).contains(&lon) {
                return Err("Latitude ou longitude fora do intervalo válido.".into());
            }
            if value.as_object().is_none_or(|v| v.len() != 2) {
                return Err("Informe somente latitude e longitude para este ajuste.".into());
            }
        }
        _ => return Err("Campo de metadados não disponível para ajuste.".into()),
    }
    Ok(())
}
pub(super) fn restore_base(conn: &Connection, id: i64, report: &mut Inspection) -> Result<()> {
    if report
        .fields
        .iter()
        .any(|f| f.source == MANUAL || f.source.starts_with(super::metadata_merge::SOURCE_PREFIX))
    {
        let base: Option<String> = conn
            .query_row(
                "SELECT report_json FROM metadata_bases WHERE content_id=?1",
                [id],
                |r| r.get(0),
            )
            .optional()
            .map_err(err)?;
        if let Some(base) = base {
            *report = serde_json::from_str(&base).map_err(err)?;
        }
    }
    Ok(())
}
pub(super) fn apply(conn: &Connection, id: i64, report: &mut Inspection) -> Result<()> {
    let mut stmt = conn
        .prepare(
            "SELECT field,value_json FROM metadata_overrides WHERE content_id=?1 ORDER BY (field='reconciled') DESC,field",
        )
        .map_err(err)?;
    let rows = stmt
        .query_map([id], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        })
        .map_err(err)?
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(err)?;
    if rows.is_empty() {
        return Ok(());
    }
    let base = serde_json::to_string(report).map_err(err)?;
    conn.execute("INSERT INTO metadata_bases VALUES(?1,?2)ON CONFLICT(content_id)DO UPDATE SET report_json=excluded.report_json WHERE report_json<>excluded.report_json",params![id,base]).map_err(err)?;
    for (field, json) in rows {
        let value: Value = serde_json::from_str(&json).map_err(err)?;
        if field == "reconciled" {
            super::metadata_merge::apply(&value, report)?;
            continue;
        }
        validate(&field, &value)?;
        let values = if field == "location" {
            vec![
                ("latitude", "Latitude", value["latitude"].clone()),
                ("longitude", "Longitude", value["longitude"].clone()),
            ]
        } else {
            vec![("capturedAt", "Data de captura", value)]
        };
        for (key, label, value) in values {
            report.fields.retain(|f| f.key != key);
            report.fields.push(Field {
                key: key.into(),
                label: label.into(),
                value,
                source: MANUAL.into(),
                estimated: false,
            });
        }
    }
    Ok(())
}
impl Workspace {
    pub fn metadata_state(&self, id: i64) -> Result<State> {
        let conn = self.open()?;
        review::content(&conn, id)?;
        let mut stmt=conn.prepare("SELECT field,value_json,updated_at FROM metadata_overrides WHERE content_id=?1 ORDER BY field").map_err(err)?;
        let rows = stmt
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
        let overrides = rows
            .into_iter()
            .map(|(field, json, updated_at)| {
                Ok(Override {
                    field,
                    value: serde_json::from_str(&json).map_err(err)?,
                    updated_at,
                })
            })
            .collect::<Result<Vec<_>>>()?;
        let mut stmt=conn.prepare("SELECT id,field,old_json,new_json,created_at FROM metadata_history WHERE content_id=?1 ORDER BY id DESC LIMIT 20").map_err(err)?;
        let rows = stmt
            .query_map([id], |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get::<_, Option<String>>(2)?,
                    r.get::<_, Option<String>>(3)?,
                    r.get(4)?,
                ))
            })
            .map_err(err)?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(err)?;
        let history = rows
            .into_iter()
            .map(|(id, field, before, after, created_at)| {
                Ok(Event {
                    id,
                    field,
                    before: before
                        .map(|s| serde_json::from_str(&s).map_err(err))
                        .transpose()?,
                    after: after
                        .map(|s| serde_json::from_str(&s).map_err(err))
                        .transpose()?,
                    created_at,
                })
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(State {
            revision: review::revision(&conn)?,
            overrides,
            history,
        })
    }
    pub fn change_metadata(&self, change: Change) -> Result<State> {
        {
            let _guard = self.work_slot()?;
        }
        if !["capturedAt", "location", "reconciled"].contains(&change.field.as_str())
            || (change.field == "reconciled" && change.value.is_some())
        {
            return Err("Campo não disponível para ajuste.".into());
        }
        if let Some(value) = &change.value {
            validate(&change.field, value)?;
        }
        self.inspect_content(change.content_id, &CancellationToken::default())?;
        let _media = self.media_gate.lock().map_err(err)?;
        let mut conn = self.open()?;
        let tx = conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(err)?;
        review::check_revision(&tx, change.expected_revision)?;
        let json: String = tx
            .query_row(
                "SELECT report_json FROM content_media WHERE content_id=?1",
                [change.content_id],
                |r| r.get(0),
            )
            .map_err(err)?;
        let mut report: Inspection = serde_json::from_str(&json).map_err(err)?;
        restore_base(&tx, change.content_id, &mut report)?;
        let old: Option<String> = tx
            .query_row(
                "SELECT value_json FROM metadata_overrides WHERE content_id=?1 AND field=?2",
                params![change.content_id, change.field],
                |r| r.get(0),
            )
            .optional()
            .map_err(err)?;
        let new = change
            .value
            .as_ref()
            .map(serde_json::to_string)
            .transpose()
            .map_err(err)?;
        if old == new {
            drop(tx);
            return self.metadata_state(change.content_id);
        }
        if let Some(new) = &new {
            tx.execute("INSERT INTO metadata_overrides VALUES(?1,?2,?3,?4)ON CONFLICT(content_id,field)DO UPDATE SET value_json=excluded.value_json,updated_at=excluded.updated_at",params![change.content_id,change.field,new,now()]).map_err(err)?;
        } else {
            tx.execute(
                "DELETE FROM metadata_overrides WHERE content_id=?1 AND field=?2",
                params![change.content_id, change.field],
            )
            .map_err(err)?;
        }
        super::takeout::enrich(&tx, change.content_id, &mut report)?;
        apply(&tx, change.content_id, &mut report)?;
        tx.execute(
            "UPDATE content_media SET report_json=?2 WHERE content_id=?1",
            params![
                change.content_id,
                serde_json::to_string(&report).map_err(err)?
            ],
        )
        .map_err(err)?;
        tx.execute("INSERT INTO metadata_history(content_id,field,old_json,new_json,created_at)VALUES(?1,?2,?3,?4,?5)",params![change.content_id,change.field,old,new,now()]).map_err(err)?;
        tx.execute(
            "DELETE FROM media_signals WHERE content_id=?1",
            [change.content_id],
        )
        .map_err(err)?;
        groups::index_metadata(&tx, change.content_id)?;
        tx.execute_batch("UPDATE review_clock SET revision=revision+1;UPDATE archive_generation SET revision=revision+1;").map_err(err)?;
        tx.commit().map_err(err)?;
        self.metadata_state(change.content_id)
    }
}
#[tauri::command]
pub async fn global_metadata_state(
    content_id: i64,
    state: tauri::State<'_, Shared>,
) -> Result<State> {
    let w = state.inner().clone();
    blocking(move || w.metadata_state(content_id)).await
}
#[tauri::command]
pub async fn change_global_metadata(
    change: Change,
    state: tauri::State<'_, Shared>,
) -> Result<State> {
    let w = state.inner().clone();
    blocking(move || w.change_metadata(change)).await
}
