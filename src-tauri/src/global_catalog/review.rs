//! Review is catalog data, never a filesystem operation. Visual candidates and
//! explicit pair relations remain distinct from SHA-256 content identity.
use super::*;
use rusqlite::TransactionBehavior;

pub(super) const SCHEMA: &str = "
CREATE TABLE review_clock(id INTEGER PRIMARY KEY CHECK(id=1),revision INTEGER NOT NULL);
INSERT INTO review_clock VALUES(1,0);
CREATE TABLE preservation(content_id INTEGER PRIMARY KEY REFERENCES contents(id),value TEXT NOT NULL CHECK(value IN('preserve','exclude','pending')));
CREATE TABLE review_relations(a INTEGER NOT NULL REFERENCES contents(id),b INTEGER NOT NULL REFERENCES contents(id),value TEXT NOT NULL CHECK(value IN('linked','separate')),PRIMARY KEY(a,b),CHECK(a<b));
CREATE INDEX idx_review_relations_b ON review_relations(b,a);
CREATE TABLE review_events(id INTEGER PRIMARY KEY,kind TEXT NOT NULL,content_id INTEGER NOT NULL REFERENCES contents(id),other_id INTEGER REFERENCES contents(id),old_value TEXT,new_value TEXT,created_at TEXT NOT NULL);
CREATE INDEX idx_review_events_content ON review_events(content_id,id);
CREATE INDEX idx_review_events_other ON review_events(other_id,id);
CREATE TABLE review_visual(content_id INTEGER PRIMARY KEY REFERENCES contents(id),hash INTEGER NOT NULL,version INTEGER NOT NULL);
CREATE TABLE review_visual_bands(band INTEGER NOT NULL,value INTEGER NOT NULL,content_id INTEGER NOT NULL REFERENCES review_visual(content_id) ON DELETE CASCADE,PRIMARY KEY(band,value,content_id));
CREATE INDEX idx_review_visual_content ON review_visual_bands(content_id);
";
const VISUAL_VERSION: i64 = 1;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Related {
    pub content: Content,
    pub decision: String,
    pub relation: Option<String>,
    pub distance: Option<u32>,
    pub reasons: Vec<String>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Review {
    pub revision: i64,
    pub decision: String,
    pub related: Page<Related>,
    pub indexed: i64,
    pub eligible: i64,
    pub can_undo: bool,
    pub comparison_relation: Option<String>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Event {
    pub id: i64,
    pub kind: String,
    pub content_id: i64,
    pub other_id: Option<i64>,
    pub old_value: Option<String>,
    pub new_value: Option<String>,
    pub created_at: String,
    pub content_name: String,
    pub other_name: Option<String>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Change {
    pub expected_revision: i64,
    pub content_id: i64,
    pub decision: Option<String>,
    pub other_id: Option<i64>,
    pub relation: Option<String>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IndexPage {
    pub processed: usize,
    pub skipped: usize,
    pub next: Option<i64>,
}

pub(super) fn decision(conn: &Connection, id: i64) -> Result<String> {
    Ok(conn
        .query_row(
            "SELECT value FROM preservation WHERE content_id=?1",
            [id],
            |r| r.get(0),
        )
        .optional()
        .map_err(err)?
        .unwrap_or_else(|| "pending".into()))
}
pub(super) fn content(conn: &Connection, id: i64) -> Result<Content> {
    conn.query_row("SELECT c.id,c.sha256,c.bytes,COALESCE(c.original_name,(SELECT filename FROM source_files WHERE content_id=c.id ORDER BY (state='observed') DESC,id LIMIT 1),'Arquivo sem local'),(SELECT COUNT(*) FROM source_files WHERE content_id=c.id AND state='observed'),m.family,m.state,m.preview_state,COALESCE((SELECT value FROM preservation WHERE content_id=c.id),'pending') FROM contents c LEFT JOIN content_media m ON m.content_id=c.id WHERE c.id=?1", [id], |r| Ok(Content { id:r.get(0)?,sha256:r.get(1)?,bytes:r.get(2)?,filename:r.get(3)?,copies:r.get(4)?,family:r.get(5)?,media_state:r.get(6)?,preview_state:r.get(7)?,decision:r.get(8)? })).map_err(err)
}
pub(super) fn revision(conn: &Connection) -> Result<i64> {
    conn.query_row("SELECT revision FROM review_clock WHERE id=1", [], |r| {
        r.get(0)
    })
    .map_err(err)
}

fn metadata_evidence(conn: &Connection, a: i64, b: i64) -> Result<Vec<String>> {
    let read = |id| -> Result<Option<crate::source_media::Inspection>> {
        let json: Option<String> = conn
            .query_row(
                "SELECT report_json FROM content_media WHERE content_id=?1",
                [id],
                |r| r.get(0),
            )
            .optional()
            .map_err(err)?;
        Ok(json.and_then(|value| serde_json::from_str(&value).ok()))
    };
    let (Some(a), Some(b)) = (read(a)?, read(b)?) else {
        return Ok(vec![]);
    };
    let field = |report: &crate::source_media::Inspection, key: &str| {
        report
            .fields
            .iter()
            .find(|f| f.key == key)
            .map(|f| (f.value.clone(), f.estimated))
    };
    let mut reasons = vec![];
    if let (Some((aw, _)), Some((ah, _)), Some((bw, _)), Some((bh, _))) = (
        field(&a, "width"),
        field(&a, "height"),
        field(&b, "width"),
        field(&b, "height"),
    ) {
        reasons.push(format!("Dimensões informadas: {aw} × {ah} e {bw} × {bh} px. Mais pixels não garantem mais detalhes."));
    }
    if let (Some((av, false)), Some((bv, false))) =
        (field(&a, "capturedAt"), field(&b, "capturedAt"))
    {
        reasons.push(if av==bv {"Os metadados informam a mesma data/hora de captura; uma sequência também pode ter horários iguais."} else {"As datas/horários de captura informados diferem. Confira se são outra captura ou metadados alterados."}.into());
    }
    if field(&a, "software").is_some() || field(&b, "software").is_some() {
        reasons.push("Há identificação de software nos metadados. Confira os campos e as mudanças visíveis; isso sozinho não prova uma edição relevante.".into());
    }
    Ok(reasons)
}
pub(super) fn check_revision(conn: &Connection, expected: i64) -> Result<()> {
    if revision(conn)? != expected {
        return Err(
            "A revisão mudou em outra ação. Atualize os resultados e confira antes de aprovar."
                .into(),
        );
    }
    Ok(())
}
fn relation(conn: &Connection, a: i64, b: i64) -> Result<Option<String>> {
    conn.query_row(
        "SELECT value FROM review_relations WHERE a=?1 AND b=?2",
        params![a.min(b), a.max(b)],
        |r| r.get(0),
    )
    .optional()
    .map_err(err)
}
fn write_value(
    conn: &Connection,
    kind: &str,
    id: i64,
    other: Option<i64>,
    value: Option<&str>,
) -> Result<()> {
    if kind == "decision" {
        conn.execute("DELETE FROM preservation WHERE content_id=?1", [id])
            .map_err(err)?;
        if let Some(value) = value {
            conn.execute("INSERT INTO preservation VALUES(?1,?2)", params![id, value])
                .map_err(err)?;
        }
    } else {
        let other = other.ok_or("Relação sem segundo conteúdo")?;
        let (a, b) = (id.min(other), id.max(other));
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
    Ok(())
}
pub(super) fn record(
    conn: &Connection,
    kind: &str,
    id: i64,
    other: Option<i64>,
    old: Option<&str>,
    new: Option<&str>,
) -> Result<i64> {
    // Metadata edits also advance the clock without creating review events.
    // Reserve an event ID beyond both clocks; reusing an old revision could
    // otherwise accept a stale approval after an interleaved metadata change.
    let next:i64=conn.query_row("SELECT MAX(revision,COALESCE((SELECT MAX(id) FROM review_events),0))+1 FROM review_clock WHERE id=1",[],|r|r.get(0)).map_err(err)?;
    conn.execute("INSERT INTO review_events(id,kind,content_id,other_id,old_value,new_value,created_at)VALUES(?1,?2,?3,?4,?5,?6,?7)", params![next,kind,id,other,old,new,now()]).map_err(err)?;
    let id = conn.last_insert_rowid();
    conn.execute("UPDATE review_clock SET revision=?1 WHERE id=1", [id])
        .map_err(err)?;
    Ok(id)
}

impl Workspace {
    pub fn change_review(&self, change: Change) -> Result<i64> {
        let mut conn = self.open()?;
        let tx = conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(err)?;
        check_revision(&tx, change.expected_revision)?;
        content(&tx, change.content_id)?;
        let (kind, old, new) = match (&change.decision, change.other_id, &change.relation) {
            (Some(value), None, None) if ["preserve","exclude","pending"].contains(&value.as_str()) => {
                let old = tx.query_row("SELECT value FROM preservation WHERE content_id=?1", [change.content_id], |r| r.get::<_,String>(0)).optional().map_err(err)?;
                ("decision", old, Some(value.as_str()))
            }
            (None, Some(other), Some(value)) if other != change.content_id && ["linked","separate","unreviewed"].contains(&value.as_str()) => {
                content(&tx, other)?;
                ("relation", relation(&tx, change.content_id, other)?, if value == "unreviewed" {None} else {Some(value.as_str())})
            }
            _ => return Err("Escolha uma decisão de preservação ou uma relação entre dois conteúdos diferentes.".into()),
        };
        let mut snapshot = if kind == "relation" {
            groups::prepare_relation(&tx, change.content_id, change.other_id.unwrap(), new)?
        } else {
            None
        };
        if old.as_deref() == new && snapshot.is_none() {
            return Ok(change.expected_revision);
        }
        if kind == "decision" && !retirements::related(&tx, &[change.content_id])?.is_empty() {
            snapshot = Some(groups::organization_snapshot(
                &tx,
                &[groups::capture_id(&tx, change.content_id)?],
            )?);
            retirements::clear(&tx, change.content_id)?;
        }
        write_value(&tx, kind, change.content_id, change.other_id, new)?;
        let revision = record(
            &tx,
            kind,
            change.content_id,
            change.other_id,
            old.as_deref(),
            new,
        )?;
        if let Some(before) = snapshot {
            groups::save_snapshot(&tx, revision, &before)?;
        }
        tx.commit().map_err(err)?;
        Ok(revision)
    }

    pub fn undo_review(&self, content_id: i64, expected: i64) -> Result<i64> {
        let mut conn = self.open()?;
        let tx = conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(err)?;
        check_revision(&tx, expected)?;
        let event = tx.query_row("SELECT id,kind,content_id,other_id,old_value,new_value,created_at FROM review_events ORDER BY id DESC LIMIT 1", [], read_event).optional().map_err(err)?.ok_or("Não há uma decisão recente para desfazer.")?;
        let member:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM review_event_members WHERE event_id=?1 AND content_id=?2)",params![event.id,content_id],|r|r.get(0)).map_err(err)?;
        if event.content_id != content_id && event.other_id != Some(content_id) && !member {
            return Err(
                "A última escolha pertence a outro conteúdo. Abra esse conteúdo para desfazer."
                    .into(),
            );
        }
        if event.kind.starts_with("undo_")
            || ["migration", "source_area"].contains(&event.kind.as_str())
        {
            return Err("A última ação já foi desfeita. Consulte o histórico para revisar escolhas anteriores.".into());
        }
        let restored = groups::restore_snapshot(&tx, event.id)?;
        if event.kind == "decision" || event.kind == "relation" {
            write_value(
                &tx,
                &event.kind,
                event.content_id,
                event.other_id,
                event.old_value.as_deref(),
            )?;
        } else if !restored {
            return Err("Não há um estado anterior disponível para esta ação.".into());
        }
        let revision = record(
            &tx,
            &format!("undo_{}", event.kind),
            event.content_id,
            event.other_id,
            event.new_value.as_deref(),
            event.old_value.as_deref(),
        )?;
        tx.execute("INSERT INTO review_event_members SELECT ?1,content_id FROM review_event_members WHERE event_id=?2",params![revision,event.id]).map_err(err)?;
        tx.commit().map_err(err)?;
        Ok(revision)
    }

    pub fn review_history(&self, id: i64, before: i64) -> Result<Page<Event>> {
        let conn = self.open()?;
        let mut stmt = conn.prepare("SELECT id,kind,content_id,other_id,old_value,new_value,created_at FROM review_events WHERE (content_id=?1 OR other_id=?1 OR EXISTS(SELECT 1 FROM review_event_members m WHERE m.event_id=review_events.id AND m.content_id=?1)) AND id<?2 ORDER BY id DESC LIMIT 51").map_err(err)?;
        let mut items = stmt
            .query_map(
                params![id, if before <= 0 { i64::MAX } else { before }],
                read_event,
            )
            .map_err(err)?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(err)?;
        let next = if items.len() > 50 {
            items.pop();
            items.last().map(|e| e.id)
        } else {
            None
        };
        for item in &mut items {
            item.content_name = content(&conn, item.content_id)?.filename;
            item.other_name = item
                .other_id
                .map(|id| content(&conn, id).map(|c| c.filename))
                .transpose()?;
        }
        Ok(Page { items, next })
    }

    /// Process at most 50 cached image thumbnails per request. No original is
    /// re-opened, no video is declared equivalent from its poster frame.
    pub fn index_review(&self, after: i64) -> Result<IndexPage> {
        let conn = self.open()?;
        let rows = {
            let mut stmt = conn.prepare("SELECT m.content_id FROM content_media m WHERE m.content_id>?1 AND m.family IN('photo','raw') AND m.preview_state='ready' AND m.state<>'invalid' ORDER BY m.content_id LIMIT 51").map_err(err)?;
            let rows = stmt
                .query_map([after], |r| r.get::<_, i64>(0))
                .map_err(err)?
                .collect::<std::result::Result<Vec<_>, _>>()
                .map_err(err)?;
            rows
        };
        let next = if rows.len() > 50 {
            Some(rows[49])
        } else {
            None
        };
        let mut skipped = 0;
        for id in rows.iter().take(50) {
            groups::index_metadata(&conn, *id)?;
            if conn
                .query_row(
                    "SELECT 1 FROM review_visual WHERE content_id=?1 AND version=?2 AND EXISTS(SELECT 1 FROM visual_crop_hashes WHERE content_id=?1)",
                    params![id, VISUAL_VERSION],
                    |_| Ok(()),
                )
                .optional()
                .map_err(err)?
                .is_some()
            {
                continue;
            }
            let indexed = (|| {
                let path = self.cached_media_file(*id, "thumbnail")?;
                let mut reader = image::ImageReader::open(path)
                    .map_err(err)?
                    .with_guessed_format()
                    .map_err(err)?;
                let mut limits = image::Limits::default();
                limits.max_image_width = Some(2048);
                limits.max_image_height = Some(2048);
                limits.max_alloc = Some(32 * 1024 * 1024);
                reader.limits(limits);
                let image = reader.decode().map_err(err)?;
                let hash = crate::discovery::difference_hash(&image);
                self.store_visual_features(*id, hash, &photo_evidence::crop_hashes(&image))
            })();
            if indexed.is_err() {
                skipped += 1;
            }
        }
        Ok(IndexPage {
            processed: rows.len().min(50),
            skipped,
            next,
        })
    }

    #[cfg(test)]
    pub(super) fn store_visual(&self, id: i64, hash: u64) -> Result<()> {
        self.store_visual_features(id, hash, &[])
    }
    fn store_visual_features(&self, id: i64, hash: u64, crops: &[u64]) -> Result<()> {
        let mut conn = self.open()?;
        let tx = conn.transaction().map_err(err)?;
        tx.execute("DELETE FROM review_visual WHERE content_id=?1", [id])
            .map_err(err)?;
        tx.execute("DELETE FROM visual_crop_hashes WHERE content_id=?1", [id])
            .map_err(err)?;
        tx.execute(
            "INSERT INTO review_visual VALUES(?1,?2,?3)",
            params![id, hash as i64, VISUAL_VERSION],
        )
        .map_err(err)?;
        for band in 0..8 {
            tx.execute(
                "INSERT INTO review_visual_bands VALUES(?1,?2,?3)",
                params![band, ((hash >> (band * 8)) & 255) as i64, id],
            )
            .map_err(err)?;
        }
        for (variant, hash) in crops.iter().enumerate() {
            tx.execute(
                "INSERT INTO visual_crop_hashes VALUES(?1,?2,?3)",
                params![id, variant as i64, *hash as i64],
            )
            .map_err(err)?;
            for band in 0..8 {
                tx.execute(
                    "INSERT OR IGNORE INTO review_visual_bands VALUES(?1,?2,?3)",
                    params![band, ((hash >> (band * 8)) & 255) as i64, id],
                )
                .map_err(err)?;
            }
        }
        tx.commit().map_err(err)
    }

    pub fn review(&self, id: i64, after: i64, other: Option<i64>) -> Result<Review> {
        let mut conn = self.open()?;
        let tx = conn.transaction().map_err(err)?;
        content(&tx, id)?;
        let hash: Option<i64> = tx
            .query_row(
                "SELECT hash FROM review_visual WHERE content_id=?1 AND version=?2",
                params![id, VISUAL_VERSION],
                |r| r.get(0),
            )
            .optional()
            .map_err(err)?;
        // Eight indexed bands guarantee retrieval for Hamming distance <= 7.
        // Keyset pagination precedes Rust filtering, so sparse pages can be
        // empty with a next cursor; candidates are never silently truncated.
        let ids = {
            let mut stmt=tx.prepare("SELECT candidate FROM (SELECT v.content_id candidate FROM review_visual_bands v JOIN review_visual_bands anchor ON anchor.content_id=?1 AND anchor.band=v.band AND anchor.value=v.value UNION SELECT b FROM review_relations WHERE a=?1 UNION SELECT a FROM review_relations WHERE b=?1 UNION SELECT v.content_id FROM capture_members v JOIN capture_members anchor ON anchor.content_id=?1 AND anchor.capture_id=v.capture_id UNION SELECT v.content_id FROM media_signals v JOIN media_signals anchor ON anchor.content_id=?1 AND anchor.camera=v.camera AND v.captured BETWEEN anchor.captured-3 AND anchor.captured+3 WHERE v.camera IS NOT NULL) WHERE candidate<>?1 AND candidate>?2 ORDER BY candidate LIMIT 51").map_err(err)?;
            let rows = stmt
                .query_map(params![id, after], |r| r.get::<_, i64>(0))
                .map_err(err)?
                .collect::<std::result::Result<Vec<_>, _>>()
                .map_err(err)?;
            rows
        };
        let ids = ids
            .into_iter()
            .chain(video_evidence::candidates(&tx, id, after)?)
            .chain(burst_evidence::candidates(&tx, id, after)?)
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .take(51)
            .collect::<Vec<_>>();
        let next = if ids.len() > 50 { Some(ids[49]) } else { None };
        let mut items = Vec::new();
        for other in ids.into_iter().take(50) {
            let mut relation = relation(&tx, id, other)?;
            let other_hash: Option<i64> = tx
                .query_row(
                    "SELECT hash FROM review_visual WHERE content_id=?1 AND version=?2",
                    params![other, VISUAL_VERSION],
                    |r| r.get(0),
                )
                .optional()
                .map_err(err)?;
            let mut distance = hash
                .zip(other_hash)
                .map(|(a, b)| (a as u64 ^ b as u64).count_ones());
            let full_distance = distance;
            if let Some((a, b)) = hash.zip(other_hash) {
                let mut s = tx
                    .prepare(
                        "SELECT content_id,hash FROM visual_crop_hashes WHERE content_id IN(?1,?2)",
                    )
                    .map_err(err)?;
                for row in s
                    .query_map(params![id, other], |r| {
                        Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?))
                    })
                    .map_err(err)?
                {
                    let (owner, h) = row.map_err(err)?;
                    let anchor = if owner == id { b } else { a };
                    let d = (anchor as u64 ^ h as u64).count_ones();
                    distance = Some(distance.unwrap_or(d).min(d));
                }
            }
            let burst = groups::possible_burst(&tx, id, other, full_distance)?;
            let same_capture = groups::capture_id(&tx, id)? == groups::capture_id(&tx, other)?;
            if same_capture && relation.is_none() {
                relation = Some("linked".into());
            }
            let video = video_evidence::cached_report(&tx, id, other)?;
            let video_close = video
                .as_ref()
                .is_some_and(|r| r.classification == "possible_recompression");
            if relation.is_none()
                && !same_capture
                && !burst
                && !video_close
                && distance.is_none_or(|d| d > 7)
            {
                continue;
            }
            let mut reasons = vec![];
            if let Some(video) = video {
                reasons.push(video.label);
                reasons.extend(video.reasons);
                reasons.extend(video.cautions);
            }
            if burst {
                let e = burst_evidence::evidence(&tx, id, other, full_distance)?;
                reasons.push(
                    "Possível burst: capturas distintas de uma sequência, a confirmar.".into(),
                );
                reasons.extend(e.reasons);
                reasons.extend(e.cautions);
            }
            if same_capture {
                reasons.push("Estas versões estão agrupadas na mesma captura.".into());
            }
            if let Some(ref value) = relation {
                reasons.push(
                    if value == "linked" {
                        "Você vinculou estas versões."
                    } else {
                        "Você marcou como capturas diferentes. Esta correção será mantida."
                    }
                    .into(),
                );
            }
            if distance.is_some_and(|d| d <= 7) {
                reasons.push("As prévias são visualmente próximas. Confira se são versões ou capturas diferentes.".into());
            }
            if distance.is_some_and(|d| d <= 7) && distance != full_distance {
                reasons.push("Uma região de uma prévia se aproxima da outra: possível recorte. Isso exige comparação e pode representar uma edição relevante.".into());
            }
            reasons.extend(metadata_evidence(&tx, id, other)?);
            reasons.push("Tamanho, resolução e semelhança isolados não provam superioridade nem autorizam descarte.".into());
            items.push(Related {
                content: content(&tx, other)?,
                decision: decision(&tx, other)?,
                relation,
                distance,
                reasons,
            });
        }
        let eligible=tx.query_row("SELECT COUNT(*) FROM content_media WHERE family IN('photo','raw') AND preview_state='ready' AND state<>'invalid'",[],|r|r.get(0)).map_err(err)?;
        let indexed = tx
            .query_row(
                "SELECT COUNT(*) FROM review_visual WHERE version=?1",
                [VISUAL_VERSION],
                |r| r.get(0),
            )
            .map_err(err)?;
        let can_undo = can_undo(&tx, id)?;
        Ok(Review {
            revision: revision(&tx)?,
            decision: decision(&tx, id)?,
            related: Page { items, next },
            indexed,
            eligible,
            can_undo,
            comparison_relation: if let Some(other) = other {
                relation(&tx, id, other)?.or(
                    if groups::capture_id(&tx, id)? == groups::capture_id(&tx, other)? {
                        Some("linked".into())
                    } else {
                        None
                    },
                )
            } else {
                None
            },
        })
    }
}
pub(super) fn can_undo(conn: &Connection, id: i64) -> Result<bool> {
    let value = conn
        .query_row(
        "SELECT kind NOT LIKE 'undo_%' AND kind NOT IN('migration','source_area') AND (content_id=?1 OR COALESCE(other_id,-1)=?1 OR EXISTS(SELECT 1 FROM review_event_members m WHERE m.event_id=review_events.id AND m.content_id=?1)) FROM review_events ORDER BY id DESC LIMIT 1",
        [id],
        |r| r.get(0),
        )
        .optional()
        .map_err(err)?
        .unwrap_or(false);
    Ok(value)
}
fn read_event(r: &rusqlite::Row<'_>) -> rusqlite::Result<Event> {
    Ok(Event {
        id: r.get(0)?,
        kind: r.get(1)?,
        content_id: r.get(2)?,
        other_id: r.get(3)?,
        old_value: r.get(4)?,
        new_value: r.get(5)?,
        created_at: r.get(6)?,
        content_name: String::new(),
        other_name: None,
    })
}

#[tauri::command]
pub async fn global_review(
    content_id: i64,
    after: i64,
    other_id: Option<i64>,
    state: tauri::State<'_, Shared>,
) -> Result<Review> {
    let w = state.inner().clone();
    blocking(move || w.review(content_id, after, other_id)).await
}
#[tauri::command]
pub async fn change_global_review(change: Change, state: tauri::State<'_, Shared>) -> Result<i64> {
    let w = state.inner().clone();
    blocking(move || w.change_review(change)).await
}
#[tauri::command]
pub async fn undo_global_review(
    content_id: i64,
    expected_revision: i64,
    state: tauri::State<'_, Shared>,
) -> Result<i64> {
    let w = state.inner().clone();
    blocking(move || w.undo_review(content_id, expected_revision)).await
}
#[tauri::command]
pub async fn index_global_review(after: i64, state: tauri::State<'_, Shared>) -> Result<IndexPage> {
    let w = state.inner().clone();
    blocking(move || w.index_review(after)).await
}
#[tauri::command]
pub async fn global_review_history(
    content_id: i64,
    before: i64,
    state: tauri::State<'_, Shared>,
) -> Result<Page<Event>> {
    let w = state.inner().clone();
    blocking(move || w.review_history(content_id, before)).await
}
