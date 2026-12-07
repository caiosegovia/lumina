//! Conservative sequence evidence. A suggestion never creates a burst or
//! changes preservation. Rejections are remembered by content identity.
use super::*;
use crate::source_media::Inspection;
pub(super) const SCHEMA:&str="
CREATE TABLE burst_signals(content_id INTEGER PRIMARY KEY REFERENCES contents(id),captured_ms INTEGER,camera TEXT,serial TEXT,burst_uuid TEXT,frame_number INTEGER,continuous INTEGER NOT NULL DEFAULT 0);
CREATE INDEX idx_burst_signal_time ON burst_signals(camera,captured_ms,content_id);
CREATE TRIGGER burst_metadata_update AFTER UPDATE OF report_json ON content_media WHEN OLD.report_json<>NEW.report_json BEGIN DELETE FROM burst_signals WHERE content_id=NEW.content_id; END;
CREATE TABLE burst_rejections(a INTEGER NOT NULL REFERENCES contents(id),b INTEGER NOT NULL REFERENCES contents(id),created_at TEXT NOT NULL,PRIMARY KEY(a,b),CHECK(a<b));
";
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Evidence {
    pub revision: i64,
    pub status: String,
    pub reasons: Vec<String>,
    pub cautions: Vec<String>,
    pub capture_ids: Vec<i64>,
    pub can_group: bool,
}
struct Signal {
    time: Option<i64>,
    camera: Option<String>,
    serial: Option<String>,
    uuid: Option<String>,
    frame: Option<i64>,
    continuous: bool,
}
fn field<'a>(r: &'a Inspection, key: &str) -> Option<&'a str> {
    r.fields
        .iter()
        .find(|f| f.key == key && !f.estimated)
        .and_then(|f| f.value.as_str())
        .filter(|v| !v.trim().is_empty())
}
fn raw_text(r: &Inspection, key: &str) -> Option<String> {
    r.raw_exif
        .get(key)
        .and_then(|v| {
            v.as_str()
                .map(str::to_owned)
                .or_else(|| v.as_i64().map(|v| v.to_string()))
        })
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty() && s.len() <= 128)
}
fn signal(r: &Inspection) -> Signal {
    let date = field(r, "capturedAt").and_then(|v| {
        chrono::DateTime::parse_from_rfc3339(v)
            .ok()
            .map(|d| (d.timestamp_millis(), "offset"))
            .or_else(|| {
                chrono::NaiveDateTime::parse_from_str(v, "%Y-%m-%dT%H:%M:%S%.f")
                    .ok()
                    .map(|d| (d.and_utc().timestamp_millis(), "floating"))
            })
    });
    let camera = field(r, "model").zip(date).map(|(model, (_, basis))| {
        format!(
            "{}|{}|{basis}",
            field(r, "make").unwrap_or("").trim().to_lowercase(),
            model.trim().to_lowercase()
        )
    });
    let serial = raw_text(r, "ExifIFD:SerialNumber")
        .or_else(|| raw_text(r, "Sony:SerialNumber"))
        .or_else(|| raw_text(r, "Canon:SerialNumber"));
    let uuid = raw_text(r, "Apple:BurstUUID")
        .and_then(|v| Uuid::parse_str(&v).ok())
        .filter(|u| !u.is_nil())
        .map(|u| u.to_string());
    let frame = raw_text(r, "Sony:SequenceFileNumber")
        .or_else(|| raw_text(r, "Sony:SequenceNumber"))
        .and_then(|s| s.parse::<i64>().ok())
        .filter(|n| *n > 0 && *n < 65535);
    let continuous =
        raw_text(r, "Sony:ReleaseMode2").is_some_and(|s| ["1", "5"].contains(&s.as_str()));
    Signal {
        time: if ["photo", "raw"].contains(&r.family.as_str()) && r.state != "invalid" {
            date.map(|d| d.0)
        } else {
            None
        },
        camera,
        serial,
        uuid,
        frame,
        continuous,
    }
}
pub(super) fn index_metadata(conn: &Connection, id: i64) -> Result<()> {
    let json: Option<String> = conn
        .query_row(
            "SELECT report_json FROM content_media WHERE content_id=?1",
            [id],
            |r| r.get(0),
        )
        .optional()
        .map_err(err)?;
    let Some(json) = json else {
        return Ok(());
    };
    let report: Inspection = serde_json::from_str(&json).map_err(err)?;
    let s = signal(&report);
    conn.execute("INSERT INTO burst_signals VALUES(?1,?2,?3,?4,?5,?6,?7) ON CONFLICT(content_id) DO UPDATE SET captured_ms=excluded.captured_ms,camera=excluded.camera,serial=excluded.serial,burst_uuid=excluded.burst_uuid,frame_number=excluded.frame_number,continuous=excluded.continuous",params![id,s.time,s.camera,s.serial,s.uuid,s.frame,s.continuous]).map_err(err)?;
    Ok(())
}
fn read(conn: &Connection, id: i64) -> Result<Option<Signal>> {
    conn.query_row("SELECT captured_ms,camera,serial,burst_uuid,frame_number,continuous FROM burst_signals WHERE content_id=?1",[id],|r|Ok(Signal{time:r.get(0)?,camera:r.get(1)?,serial:r.get(2)?,uuid:r.get(3)?,frame:r.get(4)?,continuous:r.get(5)?})).optional().map_err(err)
}
fn assess(a: &Signal, b: &Signal, distance: Option<u32>) -> Option<String> {
    let distance = distance?;
    if distance > 18 || a.camera.is_none() || a.camera != b.camera {
        return None;
    }
    if a.serial
        .as_ref()
        .zip(b.serial.as_ref())
        .is_some_and(|(a, b)| a != b)
    {
        return None;
    }
    if a.uuid
        .as_ref()
        .zip(b.uuid.as_ref())
        .is_some_and(|(a, b)| a != b)
    {
        return None;
    }
    let (a_time, b_time) = (a.time?, b.time?);
    let elapsed = a_time.abs_diff(b_time);
    let same_uuid = a.uuid.is_some() && a.uuid == b.uuid;
    let counter = a.continuous
        && b.continuous
        && a.frame.zip(b.frame).is_some_and(|(x, y)| {
            x != y && x.abs_diff(y) <= 8 && (a_time == b_time || (x < y) == (a_time < b_time))
        });
    if elapsed > 3000 {
        return None;
    }
    if counter {
        return Some("Os metadados Sony indicam captura contínua e posições diferentes na sequência, com horários próximos e imagens semelhantes.".into());
    }
    if elapsed == 0 || distance < 2 {
        return None;
    }
    if same_uuid {
        return Some("Os arquivos compartilham o identificador Apple de burst e têm momentos diferentes, com imagens semelhantes.".into());
    }
    Some(if elapsed<1000{"Frações de segundo distinguem momentos próximos do mesmo modelo de câmera; as imagens também são semelhantes."}else{"Mesmo modelo de câmera, horários próximos e imagens semelhantes sugerem uma sequência a conferir."}.into())
}
pub(super) fn evidence(
    conn: &Connection,
    a: i64,
    b: i64,
    distance: Option<u32>,
) -> Result<Evidence> {
    let rejected: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM burst_rejections WHERE a=?1 AND b=?2)",
            params![a.min(b), a.max(b)],
            |r| r.get(0),
        )
        .map_err(err)?;
    let capture_ids = vec![groups::capture_id(conn, a)?, groups::capture_id(conn, b)?];
    let has_burst: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM burst_members WHERE capture_id IN(?1,?2))",
            params![capture_ids[0], capture_ids[1]],
            |r| r.get(0),
        )
        .map_err(err)?;
    let reason = if capture_ids[0] == capture_ids[1] {
        None
    } else {
        read(conn, a)?
            .zip(read(conn, b)?)
            .and_then(|(a, b)| assess(&a, &b, distance))
    };
    Ok(Evidence{can_group:!rejected&&reason.is_some()&&!has_burst,capture_ids,revision:review::revision(conn)?,status:if rejected{"rejected"}else if reason.is_some(){"suggested"}else{"uncertain"}.into(),reasons:if rejected{vec!["Você dispensou este par como sugestão de burst. A correção é lembrada nas próximas análises.".into()]}else{reason.into_iter().collect()},cautions:vec!["Um modelo igual não identifica sozinho o mesmo aparelho. Relógios, edições e metadados copiados podem produzir indícios parecidos.".into(),"Capturas de uma sequência continuam distintas. Confirme o agrupamento e a capa manualmente; esta análise não altera arquivos nem preservação.".into()]})
}
pub(super) fn candidates(conn: &Connection, id: i64, after: i64) -> Result<Vec<i64>> {
    let mut stmt=conn.prepare("SELECT b.content_id FROM burst_signals a JOIN burst_signals b ON b.camera=a.camera AND b.captured_ms BETWEEN a.captured_ms-3000 AND a.captured_ms+3000 WHERE a.content_id=?1 AND a.camera IS NOT NULL AND b.content_id<>?1 AND b.content_id>?2 ORDER BY b.content_id LIMIT 51").map_err(err)?;
    let rows = stmt
        .query_map(params![id, after], |r| r.get(0))
        .map_err(err)?
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(err)?;
    Ok(rows)
}
impl Workspace {
    pub fn burst_evidence(&self, a: i64, b: i64) -> Result<Evidence> {
        if a == b {
            return Err("Escolha duas versões diferentes.".into());
        }
        let mut conn = self.open()?;
        let tx = conn.transaction().map_err(err)?;
        for id in [a, b] {
            review::content(&tx, id)?;
            index_metadata(&tx, id)?;
        }
        let hash = |id| {
            tx.query_row(
                "SELECT hash FROM review_visual WHERE content_id=?1",
                [id],
                |r| r.get::<_, i64>(0),
            )
            .optional()
            .map_err(err)
        };
        evidence(
            &tx,
            a,
            b,
            hash(a)?
                .zip(hash(b)?)
                .map(|(a, b)| (a as u64 ^ b as u64).count_ones()),
        )
    }
    pub fn dismiss_burst_suggestion(
        &self,
        a: i64,
        b: i64,
        expected: i64,
        rejected: bool,
    ) -> Result<i64> {
        if a == b {
            return Err("Escolha dois conteúdos diferentes.".into());
        }
        let mut conn = self.open()?;
        let tx = conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(err)?;
        review::check_revision(&tx, expected)?;
        review::content(&tx, a)?;
        review::content(&tx, b)?;
        let (a, b) = (a.min(b), a.max(b));
        let old: bool = tx
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM burst_rejections WHERE a=?1 AND b=?2)",
                params![a, b],
                |r| r.get(0),
            )
            .map_err(err)?;
        if old == rejected {
            return Ok(expected);
        }
        let captures = std::collections::BTreeSet::from([
            groups::capture_id(&tx, a)?,
            groups::capture_id(&tx, b)?,
        ])
        .into_iter()
        .collect::<Vec<_>>();
        let mut before = groups::organization_snapshot(&tx, &captures)?;
        before.burst_rejections.push((a, b, old));
        restore_rejection(&tx, a, b, rejected)?;
        let event = review::record(
            &tx,
            "burst_suggestion",
            a,
            Some(b),
            None,
            Some(if rejected {
                "Sugestão de burst dispensada"
            } else {
                "Sugestão de burst reconsiderada"
            }),
        )?;
        groups::save_snapshot(&tx, event, &before)?;
        tx.commit().map_err(err)?;
        Ok(event)
    }
}
pub(super) fn restore_rejection(conn: &Connection, a: i64, b: i64, rejected: bool) -> Result<()> {
    conn.execute(
        "DELETE FROM burst_rejections WHERE a=?1 AND b=?2",
        params![a, b],
    )
    .map_err(err)?;
    if rejected {
        conn.execute(
            "INSERT INTO burst_rejections VALUES(?1,?2,?3)",
            params![a, b, now()],
        )
        .map_err(err)?;
    }
    Ok(())
}
#[tauri::command]
pub async fn global_burst_evidence(
    left: i64,
    right: i64,
    state: tauri::State<'_, Shared>,
) -> Result<Evidence> {
    let w = state.inner().clone();
    blocking(move || w.burst_evidence(left, right)).await
}
#[tauri::command]
pub async fn dismiss_global_burst_suggestion(
    left: i64,
    right: i64,
    expected_revision: i64,
    rejected: bool,
    state: tauri::State<'_, Shared>,
) -> Result<i64> {
    let w = state.inner().clone();
    blocking(move || w.dismiss_burst_suggestion(left, right, expected_revision, rejected)).await
}

#[cfg(test)]
mod tests {
    use super::*;
    fn s(time: i64) -> Signal {
        Signal {
            time: Some(time),
            camera: Some("camera|floating".into()),
            serial: None,
            uuid: None,
            frame: None,
            continuous: false,
        }
    }
    #[test]
    fn subsecond_evidence_requires_distinct_moments_and_respects_body_and_burst_identity() {
        let a = s(1000);
        assert!(assess(&a, &s(1200), Some(3)).is_some());
        assert!(assess(&a, &s(1000), Some(3)).is_none());
        assert!(assess(&a, &s(1200), Some(0)).is_none());
        let mut b = s(1200);
        b.serial = Some("body2".into());
        let mut a = a;
        a.serial = Some("body1".into());
        assert!(assess(&a, &b, Some(3)).is_none());
        a.serial = None;
        b.serial = None;
        a.uuid = Some("burst1".into());
        b.uuid = Some("burst2".into());
        assert!(assess(&a, &b, Some(3)).is_none());
    }
    #[test]
    fn equal_times_need_different_continuous_sequence_positions() {
        let mut a = s(1000);
        let mut b = s(1000);
        a.frame = Some(1);
        b.frame = Some(2);
        assert!(assess(&a, &b, Some(5)).is_none());
        a.continuous = true;
        b.continuous = true;
        assert!(assess(&a, &b, Some(5)).is_some());
        b.frame = a.frame;
        assert!(assess(&a, &b, Some(5)).is_none());
    }
}
