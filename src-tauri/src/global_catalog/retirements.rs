//! An explicit approved substitution is different from binary identity. Never
//! infer a retirement from "exclude", a visual score, or a chain of versions.
use super::*;
pub(super) const SCHEMA:&str="
CREATE TABLE version_retirements(previous_id INTEGER PRIMARY KEY REFERENCES contents(id),preferred_id INTEGER NOT NULL REFERENCES contents(id),event_id INTEGER NOT NULL REFERENCES review_events(id),approved_at TEXT NOT NULL,CHECK(previous_id<>preferred_id));
CREATE INDEX idx_retirement_preferred ON version_retirements(preferred_id,previous_id);
CREATE TRIGGER retirement_insert AFTER INSERT ON version_retirements BEGIN UPDATE archive_generation SET revision=revision+1 WHERE id=1; END;
CREATE TRIGGER retirement_update AFTER UPDATE ON version_retirements BEGIN UPDATE archive_generation SET revision=revision+1 WHERE id=1; END;
CREATE TRIGGER retirement_delete AFTER DELETE ON version_retirements BEGIN UPDATE archive_generation SET revision=revision+1 WHERE id=1; END;
CREATE TRIGGER retirement_members AFTER UPDATE OF capture_id ON capture_members WHEN EXISTS(SELECT 1 FROM version_retirements WHERE previous_id=NEW.content_id OR preferred_id=NEW.content_id) BEGIN UPDATE archive_generation SET revision=revision+1 WHERE id=1; END;
CREATE TRIGGER retirement_metadata AFTER UPDATE OF report_json ON content_media WHEN OLD.report_json<>NEW.report_json AND EXISTS(SELECT 1 FROM version_retirements WHERE previous_id=NEW.content_id OR preferred_id=NEW.content_id) BEGIN UPDATE archive_generation SET revision=revision+1 WHERE id=1; END;
ALTER TABLE cleanup_entries ADD COLUMN replacement_id INTEGER REFERENCES contents(id);
ALTER TABLE cleanup_entries ADD COLUMN approval_id INTEGER REFERENCES review_events(id);
";
#[derive(Serialize, Deserialize, Clone)]
pub(super) struct Retirement {
    pub previous: i64,
    pub preferred: i64,
    pub event: i64,
    pub approved_at: String,
}
pub(super) fn get(conn: &Connection, id: i64) -> Result<Option<Retirement>> {
    conn.query_row("SELECT previous_id,preferred_id,event_id,approved_at FROM version_retirements WHERE previous_id=?1",[id],|r|Ok(Retirement{previous:r.get(0)?,preferred:r.get(1)?,event:r.get(2)?,approved_at:r.get(3)?})).optional().map_err(err)
}
pub(super) fn related(conn: &Connection, ids: &[i64]) -> Result<Vec<Retirement>> {
    let mut found = std::collections::BTreeMap::new();
    for id in ids {
        let mut s=conn.prepare("SELECT previous_id,preferred_id,event_id,approved_at FROM version_retirements WHERE previous_id=?1 OR preferred_id=?1").map_err(err)?;
        for row in s
            .query_map([id], |r| {
                Ok(Retirement {
                    previous: r.get(0)?,
                    preferred: r.get(1)?,
                    event: r.get(2)?,
                    approved_at: r.get(3)?,
                })
            })
            .map_err(err)?
        {
            let row = row.map_err(err)?;
            found.insert(row.previous, row);
        }
    }
    Ok(found.into_values().collect())
}
pub(super) fn clear(conn: &Connection, id: i64) -> Result<()> {
    conn.execute(
        "DELETE FROM version_retirements WHERE previous_id=?1 OR preferred_id=?1",
        [id],
    )
    .map_err(err)?;
    Ok(())
}
pub(super) fn store(conn: &Connection, r: &Retirement) -> Result<()> {
    conn.execute("INSERT INTO version_retirements VALUES(?1,?2,?3,?4) ON CONFLICT(previous_id) DO UPDATE SET preferred_id=excluded.preferred_id,event_id=excluded.event_id,approved_at=excluded.approved_at",params![r.previous,r.preferred,r.event,r.approved_at]).map_err(err)?;
    Ok(())
}
pub(super) fn approve(conn: &Connection, previous: i64, preferred: i64, event: i64) -> Result<()> {
    store(
        conn,
        &Retirement {
            previous,
            preferred,
            event,
            approved_at: now(),
        },
    )
}
pub(super) fn valid(conn: &Connection, r: &Retirement) -> Result<bool> {
    if review::decision(conn, r.previous)? != "exclude"
        || review::decision(conn, r.preferred)? != "preserve"
    {
        return Ok(false);
    }
    let p = version_proposals::assess_retired(conn, r.previous, r.preferred)?;
    Ok(p.can_replace && p.previous == Some(r.previous) && p.preferred == Some(r.preferred))
}
