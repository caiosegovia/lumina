//! Version exceptions belong to byte identity, independent of group membership.
use super::*;
pub(super) const SCHEMA:&str="
CREATE TABLE version_tags(content_id INTEGER NOT NULL REFERENCES contents(id),tag_id INTEGER NOT NULL REFERENCES library_tags(id),included INTEGER NOT NULL CHECK(included IN(0,1)),PRIMARY KEY(content_id,tag_id));
CREATE INDEX idx_version_tag_filter ON version_tags(tag_id,included,content_id);
CREATE TABLE version_albums(content_id INTEGER NOT NULL REFERENCES contents(id),album_id TEXT NOT NULL REFERENCES library_albums(id),included INTEGER NOT NULL CHECK(included IN(0,1)),PRIMARY KEY(content_id,album_id));
CREATE INDEX idx_version_album_filter ON version_albums(album_id,included,content_id);
";
// Static identifiers only. Used inside the library's preserved-version EXISTS.
pub(super) const TAG_MATCH:&str="(?4 IS NULL OR EXISTS(SELECT 1 FROM subtree tag WHERE COALESCE((SELECT included FROM version_tags v WHERE v.content_id=m.content_id AND v.tag_id=tag.id),EXISTS(SELECT 1 FROM library_capture_tags t WHERE t.capture_id=g.id AND t.tag_id=tag.id))))";
pub(super) const ALBUM_MATCH:&str="(?6 IS NULL OR COALESCE((SELECT included FROM version_albums v WHERE v.content_id=m.content_id AND v.album_id=?6),EXISTS(SELECT 1 FROM library_album_captures a WHERE a.capture_id=g.id AND a.album_id=?6)))";
pub(super) fn differs(conn: &Connection, a: i64, b: i64) -> Result<bool> {
    let ca = groups::capture_id(conn, a)?;
    let cb = groups::capture_id(conn, b)?;
    let tags:bool=conn.query_row("SELECT EXISTS(SELECT 1 FROM (SELECT tag_id FROM version_tags WHERE content_id IN(?1,?2) UNION SELECT tag_id FROM library_capture_tags WHERE capture_id IN(?3,?4)) keys WHERE COALESCE((SELECT included FROM version_tags WHERE content_id=?1 AND tag_id=keys.tag_id),EXISTS(SELECT 1 FROM library_capture_tags WHERE capture_id=?3 AND tag_id=keys.tag_id))<>COALESCE((SELECT included FROM version_tags WHERE content_id=?2 AND tag_id=keys.tag_id),EXISTS(SELECT 1 FROM library_capture_tags WHERE capture_id=?4 AND tag_id=keys.tag_id)))",params![a,b,ca,cb],|r|r.get(0)).map_err(err)?;
    let albums:bool=conn.query_row("SELECT EXISTS(SELECT 1 FROM (SELECT album_id FROM version_albums WHERE content_id IN(?1,?2) UNION SELECT album_id FROM library_album_captures WHERE capture_id IN(?3,?4)) keys WHERE COALESCE((SELECT included FROM version_albums WHERE content_id=?1 AND album_id=keys.album_id),EXISTS(SELECT 1 FROM library_album_captures WHERE capture_id=?3 AND album_id=keys.album_id))<>COALESCE((SELECT included FROM version_albums WHERE content_id=?2 AND album_id=keys.album_id),EXISTS(SELECT 1 FROM library_album_captures WHERE capture_id=?4 AND album_id=keys.album_id)))",params![a,b,ca,cb],|r|r.get(0)).map_err(err)?;
    Ok(tags || albums)
}
#[derive(Serialize, Deserialize)]
pub(super) struct Saved {
    pub content_id: i64,
    pub tags: Vec<(i64, bool)>,
    pub albums: Vec<(String, bool)>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Assignment<T> {
    pub id: T,
    pub inherited: bool,
    pub exception: Option<bool>,
    pub effective: bool,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct State {
    pub revision: i64,
    pub content_id: i64,
    pub capture_id: i64,
    pub tags: Vec<Assignment<i64>>,
    pub albums: Vec<Assignment<String>>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Change {
    pub expected_revision: i64,
    pub content_id: i64,
    pub kind: String,
    pub tag_id: Option<i64>,
    pub album_id: Option<String>,
    pub mode: String,
}
pub(super) fn saved(conn: &Connection, id: i64) -> Result<Saved> {
    let mut s = conn
        .prepare("SELECT tag_id,included FROM version_tags WHERE content_id=?1 ORDER BY tag_id")
        .map_err(err)?;
    let tags = s
        .query_map([id], |r| Ok((r.get(0)?, r.get(1)?)))
        .map_err(err)?
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(err)?;
    let mut s = conn
        .prepare(
            "SELECT album_id,included FROM version_albums WHERE content_id=?1 ORDER BY album_id",
        )
        .map_err(err)?;
    let albums = s
        .query_map([id], |r| Ok((r.get(0)?, r.get(1)?)))
        .map_err(err)?
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(err)?;
    Ok(Saved {
        content_id: id,
        tags,
        albums,
    })
}
pub(super) fn restore(conn: &Connection, s: &Saved) -> Result<()> {
    conn.execute(
        "DELETE FROM version_tags WHERE content_id=?1",
        [s.content_id],
    )
    .map_err(err)?;
    conn.execute(
        "DELETE FROM version_albums WHERE content_id=?1",
        [s.content_id],
    )
    .map_err(err)?;
    for (id, included) in &s.tags {
        conn.execute(
            "INSERT INTO version_tags VALUES(?1,?2,?3)",
            params![s.content_id, id, included],
        )
        .map_err(err)?;
    }
    for (id, included) in &s.albums {
        conn.execute(
            "INSERT INTO version_albums VALUES(?1,?2,?3)",
            params![s.content_id, id, included],
        )
        .map_err(err)?;
    }
    Ok(())
}
impl Workspace {
    pub fn version_organization(&self, id: i64) -> Result<State> {
        let mut conn = self.open()?;
        let tx = conn.transaction().map_err(err)?;
        review::content(&tx, id)?;
        let capture = groups::capture_id(&tx, id)?;
        let mut stmt=tx.prepare("SELECT tag_id,EXISTS(SELECT 1 FROM library_capture_tags c WHERE c.capture_id=?2 AND c.tag_id=tags.tag_id),(SELECT included FROM version_tags v WHERE v.content_id=?1 AND v.tag_id=tags.tag_id) FROM (SELECT tag_id FROM version_tags WHERE content_id=?1 UNION SELECT tag_id FROM library_capture_tags WHERE capture_id=?2) tags ORDER BY tag_id").map_err(err)?;
        let tags = stmt
            .query_map(params![id, capture], |r| {
                let inherited: bool = r.get(1)?;
                let exception: Option<bool> = r.get(2)?;
                Ok(Assignment {
                    id: r.get(0)?,
                    inherited,
                    exception,
                    effective: exception.unwrap_or(inherited),
                })
            })
            .map_err(err)?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(err)?;
        let mut stmt=tx.prepare("SELECT album_id,EXISTS(SELECT 1 FROM library_album_captures c WHERE c.capture_id=?2 AND c.album_id=albums.album_id),(SELECT included FROM version_albums v WHERE v.content_id=?1 AND v.album_id=albums.album_id) FROM (SELECT album_id FROM version_albums WHERE content_id=?1 UNION SELECT album_id FROM library_album_captures WHERE capture_id=?2) albums ORDER BY album_id").map_err(err)?;
        let albums = stmt
            .query_map(params![id, capture], |r| {
                let inherited: bool = r.get(1)?;
                let exception: Option<bool> = r.get(2)?;
                Ok(Assignment {
                    id: r.get(0)?,
                    inherited,
                    exception,
                    effective: exception.unwrap_or(inherited),
                })
            })
            .map_err(err)?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(err)?;
        Ok(State {
            revision: review::revision(&tx)?,
            content_id: id,
            capture_id: capture,
            tags,
            albums,
        })
    }
    pub fn edit_version_organization(&self, c: Change) -> Result<i64> {
        let mut conn = self.open()?;
        let tx = conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(err)?;
        review::check_revision(&tx, c.expected_revision)?;
        review::content(&tx, c.content_id)?;
        let included = match c.mode.as_str() {
            "include" => Some(true),
            "exclude" => Some(false),
            "inherit" => None,
            _ => return Err("Escolha incluir, remover ou herdar da captura.".into()),
        };
        let capture = groups::capture_id(&tx, c.content_id)?;
        let mut before = groups::organization_snapshot(&tx, &[capture])?;
        before.version_organization.push(saved(&tx, c.content_id)?);
        let old = match (c.kind.as_str(), c.tag_id, c.album_id.as_deref()) {
            ("tag", Some(tag), None) => {
                if !tx
                    .query_row(
                        "SELECT EXISTS(SELECT 1 FROM library_tags WHERE id=?1)",
                        [tag],
                        |r| r.get::<_, bool>(0),
                    )
                    .map_err(err)?
                {
                    return Err("Tag não encontrada.".into());
                }
                let old: Option<bool> = tx
                    .query_row(
                        "SELECT included FROM version_tags WHERE content_id=?1 AND tag_id=?2",
                        params![c.content_id, tag],
                        |r| r.get(0),
                    )
                    .optional()
                    .map_err(err)?;
                tx.execute(
                    "DELETE FROM version_tags WHERE content_id=?1 AND tag_id=?2",
                    params![c.content_id, tag],
                )
                .map_err(err)?;
                if let Some(value) = included {
                    tx.execute(
                        "INSERT INTO version_tags VALUES(?1,?2,?3)",
                        params![c.content_id, tag, value],
                    )
                    .map_err(err)?;
                }
                old
            }
            ("album", None, Some(album)) => {
                let smart: bool = tx
                    .query_row(
                        "SELECT rules_json IS NOT NULL FROM library_albums WHERE id=?1",
                        [album],
                        |r| r.get(0),
                    )
                    .optional()
                    .map_err(err)?
                    .ok_or("Álbum não encontrado.")?;
                if smart {
                    return Err(
                        "Coleções por filtros seguem a busca. Escolha um álbum manual.".into(),
                    );
                }
                let old: Option<bool> = tx
                    .query_row(
                        "SELECT included FROM version_albums WHERE content_id=?1 AND album_id=?2",
                        params![c.content_id, album],
                        |r| r.get(0),
                    )
                    .optional()
                    .map_err(err)?;
                tx.execute(
                    "DELETE FROM version_albums WHERE content_id=?1 AND album_id=?2",
                    params![c.content_id, album],
                )
                .map_err(err)?;
                if let Some(value) = included {
                    tx.execute(
                        "INSERT INTO version_albums VALUES(?1,?2,?3)",
                        params![c.content_id, album, value],
                    )
                    .map_err(err)?;
                }
                old
            }
            _ => return Err("Escolha uma tag ou um álbum para esta versão.".into()),
        };
        if old == included {
            return Ok(c.expected_revision);
        }
        retirements::clear(&tx, c.content_id)?;
        let value =
            serde_json::json!({"kind":c.kind,"tagId":c.tag_id,"albumId":c.album_id,"mode":c.mode})
                .to_string();
        let event = review::record(
            &tx,
            "version_organization",
            c.content_id,
            None,
            None,
            Some(&value),
        )?;
        groups::save_snapshot(&tx, event, &before)?;
        tx.commit().map_err(err)?;
        Ok(event)
    }
}
#[tauri::command]
pub async fn global_version_organization(
    content_id: i64,
    state: tauri::State<'_, Shared>,
) -> Result<State> {
    let w = state.inner().clone();
    blocking(move || w.version_organization(content_id)).await
}
#[tauri::command]
pub async fn edit_global_version_organization(
    change: Change,
    state: tauri::State<'_, Shared>,
) -> Result<i64> {
    let w = state.inner().clone();
    blocking(move || w.edit_version_organization(change)).await
}
