use super::review::{check_revision, content, decision, record, revision};
use super::*;
use rusqlite::TransactionBehavior;

pub(super) const SCHEMA:&str="
CREATE TABLE capture_groups(id INTEGER PRIMARY KEY AUTOINCREMENT,preferred INTEGER REFERENCES contents(id));
CREATE TABLE capture_members(content_id INTEGER PRIMARY KEY REFERENCES contents(id),capture_id INTEGER NOT NULL REFERENCES capture_groups(id));
CREATE INDEX idx_capture_members_group ON capture_members(capture_id,content_id);
INSERT INTO capture_groups(id,preferred) SELECT id,id FROM contents;
INSERT INTO capture_members SELECT id,id FROM contents;
CREATE TRIGGER new_content_capture AFTER INSERT ON contents BEGIN
 INSERT INTO capture_groups(preferred) VALUES(NEW.id);
 INSERT INTO capture_members VALUES(NEW.id,last_insert_rowid());
END;
CREATE TABLE burst_groups(id TEXT PRIMARY KEY,preferred INTEGER REFERENCES capture_groups(id));
CREATE TABLE burst_members(capture_id INTEGER PRIMARY KEY REFERENCES capture_groups(id),burst_id TEXT NOT NULL REFERENCES burst_groups(id));
CREATE INDEX idx_burst_members ON burst_members(burst_id,capture_id);
CREATE TABLE review_snapshots(event_id INTEGER PRIMARY KEY REFERENCES review_events(id),before_json TEXT NOT NULL);
CREATE TABLE review_event_members(event_id INTEGER NOT NULL REFERENCES review_events(id),content_id INTEGER NOT NULL REFERENCES contents(id),PRIMARY KEY(event_id,content_id));
CREATE INDEX idx_review_event_content ON review_event_members(content_id,event_id);
CREATE TABLE media_signals(content_id INTEGER PRIMARY KEY REFERENCES contents(id),captured INTEGER,camera TEXT);
CREATE INDEX idx_media_signals_time ON media_signals(camera,captured,content_id);
";
const LIMIT: usize = 500;
#[derive(Serialize, Deserialize, Default)]
pub(super) struct Snapshot {
    captures: Vec<CaptureState>,
    bursts: Vec<BurstState>,
    pub(super) decisions: Vec<(i64, Option<String>)>,
    relations: Vec<(i64, i64, Option<String>)>,
    #[serde(default)]
    pub(super) version_organization: Vec<super::version_organization::Saved>,
    #[serde(default)]
    pub(super) burst_rejections: Vec<(i64, i64, bool)>,
    #[serde(default)]
    pub(super) retirements: Vec<super::retirements::Retirement>,
    #[serde(default)]
    pub(super) retirement_scope: Vec<i64>,
}
#[derive(Serialize, Deserialize)]
struct CaptureState {
    id: i64,
    preferred: Option<i64>,
    members: Vec<i64>,
    #[serde(default)]
    organization: Option<super::library_view::CaptureOrganization>,
}
#[derive(Serialize, Deserialize)]
struct BurstState {
    id: String,
    preferred: Option<i64>,
    members: Vec<i64>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CaptureSummary {
    pub id: i64,
    pub preferred: Content,
    pub versions: i64,
    pub copies: i64,
    pub pending: i64,
    pub preserved: i64,
    pub burst: Option<String>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CaptureDetail {
    pub revision: i64,
    pub id: i64,
    pub preferred: i64,
    pub members: Page<Content>,
    pub burst: Option<BurstDetail>,
    pub legacy_conflicts: i64,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BurstDetail {
    pub id: String,
    pub preferred: i64,
    pub captures: Page<CaptureSummary>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OrganizationChange {
    pub expected_revision: i64,
    pub content_id: i64,
    pub action: String,
    pub capture_ids: Vec<i64>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchPreview {
    pub revision: i64,
    pub captures: usize,
    pub contents: usize,
    pub bytes: i64,
    pub previously_preserved: usize,
    pub previously_excluded: usize,
    pub examples: Vec<String>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BatchChange {
    pub expected_revision: i64,
    pub capture_ids: Vec<i64>,
    pub decision: String,
}

pub(super) fn capture_id(conn: &Connection, id: i64) -> Result<i64> {
    conn.query_row(
        "SELECT capture_id FROM capture_members WHERE content_id=?1",
        [id],
        |r| r.get(0),
    )
    .map_err(err)
}
fn capture_state(conn: &Connection, id: i64) -> Result<CaptureState> {
    let preferred = conn
        .query_row(
            "SELECT preferred FROM capture_groups WHERE id=?1",
            [id],
            |r| r.get(0),
        )
        .map_err(err)?;
    let mut stmt=conn.prepare("SELECT content_id FROM capture_members WHERE capture_id=?1 ORDER BY content_id LIMIT 501").map_err(err)?;
    let members = stmt
        .query_map([id], |r| r.get(0))
        .map_err(err)?
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(err)?;
    if members.len() > LIMIT {
        return Err("Este grupo ultrapassa o limite de 500 versões por ação. Separe a revisão em grupos menores.".into());
    }
    Ok(CaptureState {
        id,
        preferred,
        members,
        organization: Some(super::library_view::organization(conn, id)?),
    })
}
fn burst_state(conn: &Connection, id: &str) -> Result<BurstState> {
    let preferred = conn
        .query_row(
            "SELECT preferred FROM burst_groups WHERE id=?1",
            [id],
            |r| r.get(0),
        )
        .map_err(err)?;
    let mut stmt = conn
        .prepare(
            "SELECT capture_id FROM burst_members WHERE burst_id=?1 ORDER BY capture_id LIMIT 501",
        )
        .map_err(err)?;
    let members = stmt
        .query_map([id], |r| r.get(0))
        .map_err(err)?
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(err)?;
    if members.len() > LIMIT {
        return Err("Este burst excede o limite de revisão por ação.".into());
    }
    Ok(BurstState {
        id: id.into(),
        preferred,
        members,
    })
}
fn burst_id(conn: &Connection, capture: i64) -> Result<Option<String>> {
    conn.query_row(
        "SELECT burst_id FROM burst_members WHERE capture_id=?1",
        [capture],
        |r| r.get(0),
    )
    .optional()
    .map_err(err)
}
fn old_decision(conn: &Connection, id: i64) -> Result<Option<String>> {
    conn.query_row(
        "SELECT value FROM preservation WHERE content_id=?1",
        [id],
        |r| r.get(0),
    )
    .optional()
    .map_err(err)
}
fn old_relation(conn: &Connection, a: i64, b: i64) -> Result<Option<String>> {
    conn.query_row(
        "SELECT value FROM review_relations WHERE a=?1 AND b=?2",
        params![a.min(b), a.max(b)],
        |r| r.get(0),
    )
    .optional()
    .map_err(err)
}

pub(super) fn prepare_relation(
    conn: &Connection,
    a: i64,
    b: i64,
    value: Option<&str>,
) -> Result<Option<Snapshot>> {
    let (ca, cb) = (capture_id(conn, a)?, capture_id(conn, b)?);
    if value == Some("linked") && ca != cb {
        if burst_id(conn, ca)?.is_some() || burst_id(conn, cb)?.is_some() {
            return Err(
                "GROUP_CONFLICT: retire as capturas do burst antes de vinculá-las como versões."
                    .into(),
            );
        }
        let negative:bool=conn.query_row("SELECT EXISTS(SELECT 1 FROM review_relations r JOIN capture_members x ON x.content_id=r.a JOIN capture_members y ON y.content_id=r.b WHERE r.value='separate' AND ((x.capture_id=?1 AND y.capture_id=?2) OR (x.capture_id=?2 AND y.capture_id=?1)))",params![ca,cb],|r|r.get(0)).map_err(err)?;
        if negative {
            return Err("GROUP_CONFLICT: existe uma separação manual entre estas capturas. Reconsidere essa separação antes de vincular o conjunto.".into());
        }
        let before = Snapshot {
            captures: vec![capture_state(conn, ca)?, capture_state(conn, cb)?],
            ..Default::default()
        };
        if before
            .captures
            .iter()
            .map(|c| c.members.len())
            .sum::<usize>()
            > LIMIT
        {
            return Err("O vínculo ultrapassaria 500 versões na mesma captura.".into());
        }
        conn.execute(
            "UPDATE capture_members SET capture_id=?1 WHERE capture_id=?2",
            params![ca, cb],
        )
        .map_err(err)?;
        super::library_view::merge_organization(conn, ca, cb)?;
        super::library_view::restore_organization(conn, cb, &Default::default())?;
        conn.execute("UPDATE capture_groups SET preferred=NULL WHERE id=?1", [cb])
            .map_err(err)?;
        return Ok(Some(before));
    }
    if value != Some("linked") && ca == cb {
        return split(conn, b, value == Some("separate")).map(Some);
    }
    Ok(None)
}
fn split(conn: &Connection, id: i64, separate: bool) -> Result<Snapshot> {
    let group = capture_state(conn, capture_id(conn, id)?)?;
    if group.members.len() < 2 {
        return Err("Esta captura já tem uma única versão.".into());
    }
    if burst_id(conn, group.id)?.is_some() {
        return Err("Desagrupe o burst antes de separar uma versão em outra captura.".into());
    }
    conn.execute("INSERT INTO capture_groups(preferred)VALUES(NULL)", [])
        .map_err(err)?;
    let new_id = conn.last_insert_rowid();
    let mut before = Snapshot {
        captures: vec![CaptureState {
            id: new_id,
            preferred: None,
            members: vec![],
            organization: Some(Default::default()),
        }],
        ..Default::default()
    };
    for other in &group.members {
        if *other == id {
            continue;
        }
        before.relations.push((
            id.min(*other),
            id.max(*other),
            old_relation(conn, id, *other)?,
        ));
        conn.execute(
            "DELETE FROM review_relations WHERE a=?1 AND b=?2",
            params![id.min(*other), id.max(*other)],
        )
        .map_err(err)?;
        if separate {
            conn.execute(
                "INSERT INTO review_relations VALUES(?1,?2,'separate')",
                params![id.min(*other), id.max(*other)],
            )
            .map_err(err)?;
        }
    }
    conn.execute(
        "UPDATE capture_members SET capture_id=?1 WHERE content_id=?2",
        params![new_id, id],
    )
    .map_err(err)?;
    super::library_view::merge_organization(conn, new_id, group.id)?;
    conn.execute(
        "UPDATE capture_groups SET preferred=?1 WHERE id=?2",
        params![id, new_id],
    )
    .map_err(err)?;
    if group.preferred == Some(id) {
        conn.execute("UPDATE capture_groups SET preferred=(SELECT MIN(content_id) FROM capture_members WHERE capture_id=?1) WHERE id=?1",[group.id]).map_err(err)?;
    }
    before.captures.push(group);
    Ok(before)
}
pub(super) fn save_snapshot(conn: &Connection, event: i64, before: &Snapshot) -> Result<()> {
    conn.execute(
        "INSERT INTO review_snapshots VALUES(?1,?2)",
        params![event, serde_json::to_string(before).map_err(err)?],
    )
    .map_err(err)?;
    let mut ids = std::collections::BTreeSet::new();
    for c in &before.captures {
        ids.extend(c.members.iter().copied());
    }
    for (id, _) in &before.decisions {
        ids.insert(*id);
    }
    for b in &before.bursts {
        for capture in &b.members {
            ids.extend(capture_state(conn, *capture)?.members);
        }
    }
    for id in ids {
        conn.execute(
            "INSERT OR IGNORE INTO review_event_members VALUES(?1,?2)",
            params![event, id],
        )
        .map_err(err)?;
    }
    Ok(())
}
pub(super) fn restore_snapshot(conn: &Connection, event: i64) -> Result<bool> {
    let json: Option<String> = conn
        .query_row(
            "SELECT before_json FROM review_snapshots WHERE event_id=?1",
            [event],
            |r| r.get(0),
        )
        .optional()
        .map_err(err)?;
    let Some(json) = json else { return Ok(false) };
    let before: Snapshot = serde_json::from_str(&json).map_err(err)?;
    for c in &before.captures {
        conn.execute("DELETE FROM capture_members WHERE capture_id=?1", [c.id])
            .map_err(err)?;
    }
    for c in before.captures {
        if let Some(ref organization) = c.organization {
            super::library_view::restore_organization(conn, c.id, organization)?;
        }
        conn.execute(
            "UPDATE capture_groups SET preferred=?2 WHERE id=?1",
            params![c.id, c.preferred],
        )
        .map_err(err)?;
        for id in c.members {
            conn.execute(
                "INSERT INTO capture_members VALUES(?1,?2)",
                params![id, c.id],
            )
            .map_err(err)?;
        }
    }
    for b in &before.bursts {
        conn.execute("DELETE FROM burst_members WHERE burst_id=?1", [&b.id])
            .map_err(err)?;
    }
    for b in before.bursts {
        conn.execute(
            "UPDATE burst_groups SET preferred=?2 WHERE id=?1",
            params![b.id, b.preferred],
        )
        .map_err(err)?;
        for id in b.members {
            conn.execute("INSERT INTO burst_members VALUES(?1,?2)", params![id, b.id])
                .map_err(err)?;
        }
    }
    for (id, value) in before.decisions {
        conn.execute("DELETE FROM preservation WHERE content_id=?1", [id])
            .map_err(err)?;
        if let Some(value) = value {
            conn.execute("INSERT INTO preservation VALUES(?1,?2)", params![id, value])
                .map_err(err)?;
        }
    }
    for (a, b, value) in before.relations {
        conn.execute(
            "DELETE FROM review_relations WHERE a=?1 AND b=?2",
            params![a, b],
        )
        .map_err(err)?;
        if let Some(value) = value {
            conn.execute(
                "INSERT INTO review_relations VALUES(?1,?2,?3)",
                params![a, b, value],
            )
            .map_err(err)?;
        }
    }
    for state in &before.version_organization {
        super::version_organization::restore(conn, state)?;
    }
    for (a, b, rejected) in before.burst_rejections {
        super::burst_evidence::restore_rejection(conn, a, b, rejected)?;
    }
    for id in before.retirement_scope {
        super::retirements::clear(conn, id)?;
    }
    for r in before.retirements {
        super::retirements::store(conn, &r)?;
    }
    Ok(true)
}
pub(super) fn migrate(conn: &Connection) -> Result<()> {
    let mut after = (0, 0);
    loop {
        let pairs = {
            let mut s=conn.prepare("SELECT a,b FROM review_relations WHERE value='linked' AND (a,b)>(?1,?2) ORDER BY a,b LIMIT 50").map_err(err)?;
            let rows = s
                .query_map(params![after.0, after.1], |r| {
                    Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?))
                })
                .map_err(err)?
                .collect::<std::result::Result<Vec<_>, _>>()
                .map_err(err)?;
            rows
        };
        if pairs.is_empty() {
            break;
        }
        for (a, b) in pairs {
            after = (a, b);
            if let Err(error) = prepare_relation(conn, a, b, Some("linked")) {
                if !error.starts_with("GROUP_CONFLICT:") {
                    return Err(error);
                }
            }
        }
    }
    let first: Option<i64> = conn
        .query_row("SELECT MIN(id) FROM contents", [], |r| r.get(0))
        .map_err(err)?;
    if let Some(first) = first {
        record(
            conn,
            "migration",
            first,
            None,
            None,
            Some("Agrupamento de capturas atualizado"),
        )?;
    }
    Ok(())
}

pub(super) fn index_metadata(conn: &Connection, id: i64) -> Result<()> {
    super::burst_evidence::index_metadata(conn, id)?;
    if conn
        .query_row(
            "SELECT 1 FROM media_signals WHERE content_id=?1",
            [id],
            |_| Ok(()),
        )
        .optional()
        .map_err(err)?
        .is_some()
    {
        return Ok(());
    }
    let json: String = conn
        .query_row(
            "SELECT report_json FROM content_media WHERE content_id=?1",
            [id],
            |r| r.get(0),
        )
        .map_err(err)?;
    let report: crate::source_media::Inspection = serde_json::from_str(&json).map_err(err)?;
    let text = |key: &str| {
        report
            .fields
            .iter()
            .find(|f| f.key == key && !f.estimated)
            .and_then(|f| f.value.as_str())
            .map(|v| {
                v.split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ")
                    .to_lowercase()
            })
    };
    let date = text("capturedAt");
    let parsed = date.as_deref().and_then(|v| {
        chrono::DateTime::parse_from_rfc3339(v)
            .ok()
            .map(|d| (d.timestamp(), "offset"))
            .or_else(|| {
                chrono::NaiveDateTime::parse_from_str(v, "%Y-%m-%dt%H:%M:%S")
                    .ok()
                    .map(|d| (d.and_utc().timestamp(), "floating"))
            })
    });
    let camera = text("model")
        .filter(|s| !s.is_empty())
        .zip(parsed)
        .map(|(model, (_, basis))| format!("{}|{model}|{basis}", text("make").unwrap_or_default()));
    conn.execute(
        "INSERT INTO media_signals VALUES(?1,?2,?3)",
        params![id, parsed.map(|p| p.0), camera],
    )
    .map_err(err)?;
    Ok(())
}
pub(super) fn possible_burst(
    conn: &Connection,
    a: i64,
    b: i64,
    distance: Option<u32>,
) -> Result<bool> {
    Ok(super::burst_evidence::evidence(conn, a, b, distance)?.status == "suggested")
}
fn summary(conn: &Connection, id: i64) -> Result<CaptureSummary> {
    let (preferred,versions,copies,pending,preserved):(i64,i64,i64,i64,i64)=conn.query_row("SELECT g.preferred,COUNT(*),COALESCE(SUM((SELECT COUNT(*) FROM source_files f WHERE f.content_id=m.content_id AND f.state='observed')),0),SUM(COALESCE(p.value,'pending')='pending'),SUM(p.value='preserve') FROM capture_groups g JOIN capture_members m ON m.capture_id=g.id LEFT JOIN preservation p ON p.content_id=m.content_id WHERE g.id=?1 GROUP BY g.id",[id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get::<_,Option<i64>>(4)?.unwrap_or(0)))).map_err(err)?;
    Ok(CaptureSummary {
        id,
        preferred: content(conn, preferred)?,
        versions,
        copies,
        pending,
        preserved,
        burst: burst_id(conn, id)?,
    })
}
fn selected_contents(conn: &Connection, captures: &[i64]) -> Result<Vec<i64>> {
    if captures.is_empty() || captures.len() > 200 {
        return Err("Selecione de 1 a 200 capturas para uma ação.".into());
    }
    let mut ids = std::collections::BTreeSet::new();
    let mut groups = std::collections::BTreeSet::new();
    for id in captures {
        if !groups.insert(id) {
            return Err("Há capturas repetidas na seleção.".into());
        }
        let group = capture_state(conn, *id)?;
        if group.members.is_empty() {
            return Err("Uma captura selecionada foi reorganizada. Atualize a seleção.".into());
        }
        ids.extend(group.members);
        if ids.len() > LIMIT {
            return Err(
                "A seleção ultrapassa 500 versões. Divida a revisão em lotes menores.".into(),
            );
        }
    }
    Ok(ids.into_iter().collect())
}
pub(super) fn organization_snapshot(conn: &Connection, ids: &[i64]) -> Result<Snapshot> {
    let scope = selected_contents(conn, ids)?;
    Ok(Snapshot {
        captures: ids
            .iter()
            .map(|id| capture_state(conn, *id))
            .collect::<Result<Vec<_>>>()?,
        retirements: super::retirements::related(conn, &scope)?,
        retirement_scope: scope,
        ..Default::default()
    })
}
impl Workspace {
    pub fn captures(
        &self,
        source: Option<&str>,
        after: i64,
        lane: &str,
    ) -> Result<Page<CaptureSummary>> {
        if !["all", "pending", "copies", "versions", "bursts"].contains(&lane) {
            return Err("Fila de revisão inválida.".into());
        }
        let mut conn = self.open()?;
        let tx = conn.transaction().map_err(err)?;
        let ids = {
            let mut s=tx.prepare("SELECT g.id FROM capture_groups g WHERE g.id>?1 AND EXISTS(SELECT 1 FROM capture_members m JOIN source_files f ON f.content_id=m.content_id WHERE m.capture_id=g.id AND f.state='observed' AND (?2 IS NULL OR f.source_id=?2)) AND (?3='all' OR (?3='pending' AND EXISTS(SELECT 1 FROM capture_members m LEFT JOIN preservation p ON p.content_id=m.content_id WHERE m.capture_id=g.id AND COALESCE(p.value,'pending')='pending')) OR (?3='copies' AND EXISTS(SELECT 1 FROM capture_members m JOIN source_files f ON f.content_id=m.content_id AND f.state='observed' WHERE m.capture_id=g.id GROUP BY m.content_id HAVING COUNT(*)>1)) OR (?3='versions' AND (SELECT COUNT(*) FROM capture_members WHERE capture_id=g.id)>1) OR (?3='bursts' AND EXISTS(SELECT 1 FROM burst_members WHERE capture_id=g.id))) ORDER BY g.id LIMIT 51").map_err(err)?;
            let rows = s
                .query_map(params![after, source, lane], |r| r.get::<_, i64>(0))
                .map_err(err)?
                .collect::<std::result::Result<Vec<_>, _>>()
                .map_err(err)?;
            rows
        };
        let next = if ids.len() > 50 { Some(ids[49]) } else { None };
        let items = ids
            .into_iter()
            .take(50)
            .map(|id| summary(&tx, id))
            .collect::<Result<Vec<_>>>()?;
        Ok(Page { items, next })
    }
    pub fn capture(&self, content_id: i64, after: i64, burst_after: i64) -> Result<CaptureDetail> {
        let mut conn = self.open()?;
        let tx = conn.transaction().map_err(err)?;
        let id = capture_id(&tx, content_id)?;
        let preferred = tx
            .query_row(
                "SELECT preferred FROM capture_groups WHERE id=?1",
                [id],
                |r| r.get(0),
            )
            .map_err(err)?;
        let ids = {
            let mut s=tx.prepare("SELECT content_id FROM capture_members WHERE capture_id=?1 AND content_id>?2 ORDER BY content_id LIMIT 51").map_err(err)?;
            let rows = s
                .query_map(params![id, after], |r| r.get::<_, i64>(0))
                .map_err(err)?
                .collect::<std::result::Result<Vec<_>, _>>()
                .map_err(err)?;
            rows
        };
        let next = if ids.len() > 50 { Some(ids[49]) } else { None };
        let members = Page {
            items: ids
                .into_iter()
                .take(50)
                .map(|i| content(&tx, i))
                .collect::<Result<Vec<_>>>()?,
            next,
        };
        let burst = if let Some(burst) = burst_id(&tx, id)? {
            let state = burst_state(&tx, &burst)?;
            let ids: Vec<_> = state
                .members
                .into_iter()
                .filter(|i| *i > burst_after)
                .take(51)
                .collect();
            let next = if ids.len() > 50 { Some(ids[49]) } else { None };
            Some(BurstDetail {
                id: burst,
                preferred: state.preferred.ok_or("Burst sem capa")?,
                captures: Page {
                    items: ids
                        .into_iter()
                        .take(50)
                        .map(|i| summary(&tx, i))
                        .collect::<Result<Vec<_>>>()?,
                    next,
                },
            })
        } else {
            None
        };
        let legacy_conflicts=tx.query_row("SELECT COUNT(*) FROM review_relations r JOIN capture_members a ON a.content_id=r.a JOIN capture_members b ON b.content_id=r.b WHERE r.value='linked' AND a.capture_id<>b.capture_id AND (a.capture_id=?1 OR b.capture_id=?1)",[id],|r|r.get(0)).map_err(err)?;
        Ok(CaptureDetail {
            revision: revision(&tx)?,
            id,
            preferred,
            members,
            burst,
            legacy_conflicts,
        })
    }
    pub fn batch_preview(&self, captures: &[i64]) -> Result<BatchPreview> {
        let mut conn = self.open()?;
        let tx = conn.transaction().map_err(err)?;
        let ids = selected_contents(&tx, captures)?;
        let mut result = BatchPreview {
            revision: revision(&tx)?,
            captures: captures.len(),
            contents: ids.len(),
            bytes: 0,
            previously_preserved: 0,
            previously_excluded: 0,
            examples: vec![],
        };
        for id in ids {
            let c = content(&tx, id)?;
            result.bytes += c.bytes;
            if result.examples.len() < 10 {
                result.examples.push(c.filename);
            }
            match decision(&tx, id)?.as_str() {
                "preserve" => result.previously_preserved += 1,
                "exclude" => result.previously_excluded += 1,
                _ => {}
            }
        }
        Ok(result)
    }
    pub fn batch_change(&self, change: BatchChange) -> Result<i64> {
        if !["preserve", "exclude", "pending"].contains(&change.decision.as_str()) {
            return Err("Escolha de preservação inválida.".into());
        }
        let mut conn = self.open()?;
        let tx = conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(err)?;
        check_revision(&tx, change.expected_revision)?;
        let ids = selected_contents(&tx, &change.capture_ids)?;
        let mut before = Snapshot {
            retirements: super::retirements::related(&tx, &ids)?,
            retirement_scope: ids.clone(),
            ..Default::default()
        };
        for id in &ids {
            before.decisions.push((*id, old_decision(&tx, *id)?));
            super::retirements::clear(&tx, *id)?;
            tx.execute("INSERT INTO preservation VALUES(?1,?2) ON CONFLICT(content_id) DO UPDATE SET value=excluded.value",params![id,change.decision]).map_err(err)?;
        }
        let event = record(
            &tx,
            "batch_decision",
            ids[0],
            None,
            None,
            Some(&change.decision),
        )?;
        save_snapshot(&tx, event, &before)?;
        tx.commit().map_err(err)?;
        Ok(event)
    }
    pub fn organize(&self, change: OrganizationChange) -> Result<i64> {
        let mut conn = self.open()?;
        let tx = conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(err)?;
        check_revision(&tx, change.expected_revision)?;
        let capture = capture_id(&tx, change.content_id)?;
        let before = match change.action.as_str() {
            "cover" => {
                let state = capture_state(&tx, capture)?;
                tx.execute(
                    "UPDATE capture_groups SET preferred=?1 WHERE id=?2",
                    params![change.content_id, capture],
                )
                .map_err(err)?;
                Snapshot {
                    captures: vec![state],
                    ..Default::default()
                }
            }
            "split" => split(&tx, change.content_id, true)?,
            "burst" => {
                if change.capture_ids.len() < 2 {
                    return Err(
                        "Selecione ao menos duas capturas diferentes para formar um burst.".into(),
                    );
                }
                selected_contents(&tx, &change.capture_ids)?;
                let mut before = Snapshot::default();
                for id in &change.capture_ids {
                    if burst_id(&tx, *id)?.is_some() {
                        return Err("Uma captura já pertence a um burst. Desagrupe-o antes de montar outro.".into());
                    }
                    let state = capture_state(&tx, *id)?;
                    let has_preserved:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM capture_members m JOIN preservation p ON p.content_id=m.content_id AND p.value='preserve' WHERE m.capture_id=?1)",[id],|r|r.get(0)).map_err(err)?;
                    if !has_preserved {
                        let preferred = state.preferred.ok_or("Captura sem capa")?;
                        if decision(&tx, preferred)? == "exclude" {
                            return Err("Uma capa foi marcada para não incluir. Revise a preservação dessa captura antes de formar o burst.".into());
                        }
                        before
                            .decisions
                            .push((preferred, old_decision(&tx, preferred)?));
                        tx.execute("INSERT INTO preservation VALUES(?1,'preserve') ON CONFLICT(content_id) DO UPDATE SET value='preserve'",[preferred]).map_err(err)?;
                    }
                }
                let burst = Uuid::new_v4().to_string();
                tx.execute("INSERT INTO burst_groups VALUES(?1,NULL)", [&burst])
                    .map_err(err)?;
                before.bursts.push(BurstState {
                    id: burst.clone(),
                    preferred: None,
                    members: vec![],
                });
                // All selected captures stay distinct. No best-frame culling occurs.
                tx.execute(
                    "UPDATE burst_groups SET preferred=?2 WHERE id=?1",
                    params![burst, change.capture_ids[0]],
                )
                .map_err(err)?;
                for id in &change.capture_ids {
                    tx.execute(
                        "INSERT INTO burst_members VALUES(?1,?2)",
                        params![id, burst],
                    )
                    .map_err(err)?;
                }
                before
            }
            "dissolve_burst" | "burst_cover" => {
                let burst =
                    burst_id(&tx, capture)?.ok_or("Esta captura não pertence a um burst.")?;
                let state = burst_state(&tx, &burst)?;
                if change.action == "burst_cover" {
                    tx.execute(
                        "UPDATE burst_groups SET preferred=?2 WHERE id=?1",
                        params![burst, capture],
                    )
                    .map_err(err)?;
                } else {
                    tx.execute("DELETE FROM burst_members WHERE burst_id=?1", [&burst])
                        .map_err(err)?;
                    tx.execute(
                        "UPDATE burst_groups SET preferred=NULL WHERE id=?1",
                        [&burst],
                    )
                    .map_err(err)?;
                }
                Snapshot {
                    bursts: vec![state],
                    ..Default::default()
                }
            }
            _ => return Err("Ação de organização inválida.".into()),
        };
        let event = record(
            &tx,
            &change.action,
            change.content_id,
            None,
            None,
            Some(match change.action.as_str() {
                "cover" => "Capa da captura alterada",
                "split" => "Versão separada em outra captura",
                "burst" => "Burst formado; capturas preservadas",
                "burst_cover" => "Capa do burst alterada",
                _ => "Burst desagrupado",
            }),
        )?;
        save_snapshot(&tx, event, &before)?;
        if change.action == "burst" {
            for capture in &change.capture_ids {
                for id in capture_state(&tx, *capture)?.members {
                    tx.execute(
                        "INSERT OR IGNORE INTO review_event_members VALUES(?1,?2)",
                        params![event, id],
                    )
                    .map_err(err)?;
                }
            }
        }
        tx.commit().map_err(err)?;
        Ok(event)
    }
}

#[tauri::command]
pub async fn list_global_captures(
    source_id: Option<String>,
    after: i64,
    lane: String,
    state: tauri::State<'_, Shared>,
) -> Result<Page<CaptureSummary>> {
    let w = state.inner().clone();
    blocking(move || w.captures(source_id.as_deref(), after, &lane)).await
}
#[tauri::command]
pub async fn global_capture(
    content_id: i64,
    after: i64,
    burst_after: i64,
    state: tauri::State<'_, Shared>,
) -> Result<CaptureDetail> {
    let w = state.inner().clone();
    blocking(move || w.capture(content_id, after, burst_after)).await
}
#[tauri::command]
pub async fn preview_global_batch(
    capture_ids: Vec<i64>,
    state: tauri::State<'_, Shared>,
) -> Result<BatchPreview> {
    let w = state.inner().clone();
    blocking(move || w.batch_preview(&capture_ids)).await
}
#[tauri::command]
pub async fn change_global_batch(
    change: BatchChange,
    state: tauri::State<'_, Shared>,
) -> Result<i64> {
    let w = state.inner().clone();
    blocking(move || w.batch_change(change)).await
}
#[tauri::command]
pub async fn organize_global_capture(
    change: OrganizationChange,
    state: tauri::State<'_, Shared>,
) -> Result<i64> {
    let w = state.inner().clone();
    blocking(move || w.organize(change)).await
}
