use super::review::{check_revision, content, record, revision};
use super::*;
use rusqlite::TransactionBehavior;

// One preserved, centralized version per capture, shared by the list and map.
// Keep the ordering's preferred reference inside the subquery for SQLite.
pub(super) const PREFERRED_CONTENTS: &str = "SELECT g.id,(
 SELECT m.content_id FROM capture_members m
 JOIN archive_files a ON a.content_id=m.content_id
 JOIN preservation p ON p.content_id=m.content_id AND p.value='preserve'
 JOIN capture_groups candidate ON candidate.id=m.capture_id
 WHERE m.capture_id=g.id
 ORDER BY (m.content_id=candidate.preferred) DESC,m.content_id LIMIT 1
) AS content_id FROM capture_groups g";

// Read model for the known library: no copy or preservation prerequisite.
const KNOWN_CONTENTS: &str = "SELECT g.id,(
 SELECT m.content_id FROM capture_members m JOIN capture_groups candidate ON candidate.id=m.capture_id
 WHERE m.capture_id=g.id ORDER BY (m.content_id=candidate.preferred) DESC,m.content_id LIMIT 1
) AS content_id FROM capture_groups g";

pub(super) const SCHEMA:&str="
ALTER TABLE contents ADD COLUMN original_name TEXT;
UPDATE contents SET original_name=(SELECT filename FROM source_files WHERE content_id=contents.id ORDER BY id LIMIT 1);
CREATE TABLE archive_generation(id INTEGER PRIMARY KEY CHECK(id=1),revision INTEGER NOT NULL);
INSERT INTO archive_generation SELECT 1,revision FROM review_clock;
CREATE TRIGGER archive_preservation_insert AFTER INSERT ON preservation BEGIN UPDATE archive_generation SET revision=revision+1 WHERE id=1; END;
CREATE TRIGGER archive_preservation_update AFTER UPDATE ON preservation WHEN OLD.value<>NEW.value BEGIN UPDATE archive_generation SET revision=revision+1 WHERE id=1; END;
CREATE TRIGGER archive_preservation_delete AFTER DELETE ON preservation BEGIN UPDATE archive_generation SET revision=revision+1 WHERE id=1; END;
CREATE TRIGGER archive_area_update AFTER UPDATE OF area ON source_roots WHEN OLD.area<>NEW.area BEGIN UPDATE archive_generation SET revision=revision+1 WHERE id=1; END;
CREATE TABLE library_tags(id INTEGER PRIMARY KEY,parent_id INTEGER REFERENCES library_tags(id),name TEXT NOT NULL,normalized TEXT NOT NULL,CHECK(id<>parent_id));
CREATE UNIQUE INDEX idx_library_tag_name ON library_tags(COALESCE(parent_id,0),normalized);
CREATE TABLE library_capture_tags(capture_id INTEGER NOT NULL REFERENCES capture_groups(id),tag_id INTEGER NOT NULL REFERENCES library_tags(id),PRIMARY KEY(capture_id,tag_id));
CREATE INDEX idx_library_tag_captures ON library_capture_tags(tag_id,capture_id);
CREATE TABLE library_favorites(capture_id INTEGER PRIMARY KEY REFERENCES capture_groups(id));
CREATE TABLE library_albums(id TEXT PRIMARY KEY,name TEXT NOT NULL,rules_json TEXT);
CREATE TABLE library_album_captures(album_id TEXT NOT NULL REFERENCES library_albums(id),capture_id INTEGER NOT NULL REFERENCES capture_groups(id),PRIMARY KEY(album_id,capture_id));
CREATE TABLE device_aliases(raw_model TEXT PRIMARY KEY,display_name TEXT NOT NULL,source TEXT NOT NULL DEFAULT 'manual');
CREATE TABLE content_search(content_id INTEGER PRIMARY KEY REFERENCES contents(id),captured TEXT,model TEXT,latitude REAL,longitude REAL,city TEXT,region TEXT,country TEXT,search_text TEXT NOT NULL DEFAULT '');
CREATE INDEX idx_content_search_date ON content_search(substr(captured,1,10),content_id);
CREATE INDEX idx_content_search_camera ON content_search(model,content_id);
CREATE INDEX idx_content_search_gps ON content_search(latitude,longitude,content_id);
CREATE VIRTUAL TABLE content_fts USING fts5(search_text,content='content_search',content_rowid='content_id',tokenize='trigram');
CREATE TRIGGER content_search_insert AFTER INSERT ON content_search BEGIN INSERT INTO content_fts(rowid,search_text)VALUES(NEW.content_id,NEW.search_text); END;
CREATE TRIGGER content_search_update AFTER UPDATE OF search_text ON content_search BEGIN INSERT INTO content_fts(content_fts,rowid,search_text)VALUES('delete',OLD.content_id,OLD.search_text); INSERT INTO content_fts(rowid,search_text)VALUES(NEW.content_id,NEW.search_text); END;
CREATE TRIGGER content_search_delete AFTER DELETE ON content_search BEGIN INSERT INTO content_fts(content_fts,rowid,search_text)VALUES('delete',OLD.content_id,OLD.search_text); END;
INSERT INTO content_search(content_id)SELECT id FROM contents;
CREATE TRIGGER new_content_search AFTER INSERT ON contents BEGIN INSERT INTO content_search(content_id)VALUES(NEW.id); END;
CREATE VIRTUAL TABLE source_fts USING fts5(filename,relative_path,content='source_files',content_rowid='id',tokenize='trigram');
INSERT INTO source_fts(source_fts)VALUES('rebuild');
CREATE TRIGGER source_name_insert AFTER INSERT ON source_files WHEN (SELECT original_name FROM contents WHERE id=NEW.content_id) IS NULL BEGIN UPDATE contents SET original_name=NEW.filename WHERE id=NEW.content_id; END;
CREATE TRIGGER source_name_update AFTER UPDATE OF content_id ON source_files WHEN (SELECT original_name FROM contents WHERE id=NEW.content_id) IS NULL BEGIN UPDATE contents SET original_name=NEW.filename WHERE id=NEW.content_id; END;
CREATE TRIGGER source_search_insert AFTER INSERT ON source_files BEGIN INSERT INTO source_fts(rowid,filename,relative_path)VALUES(NEW.id,NEW.filename,NEW.relative_path); END;
CREATE TRIGGER source_search_update AFTER UPDATE OF filename,relative_path ON source_files WHEN OLD.filename<>NEW.filename OR OLD.relative_path<>NEW.relative_path BEGIN INSERT INTO source_fts(source_fts,rowid,filename,relative_path)VALUES('delete',OLD.id,OLD.filename,OLD.relative_path); INSERT INTO source_fts(rowid,filename,relative_path)VALUES(NEW.id,NEW.filename,NEW.relative_path); END;
CREATE TRIGGER source_search_delete AFTER DELETE ON source_files BEGIN INSERT INTO source_fts(source_fts,rowid,filename,relative_path)VALUES('delete',OLD.id,OLD.filename,OLD.relative_path); END;
CREATE TRIGGER content_name_update AFTER UPDATE OF original_name ON contents BEGIN UPDATE content_search SET search_text=COALESCE(NEW.original_name,'')||' '||COALESCE(model,'')||' '||COALESCE(city,'')||' '||COALESCE(region,'')||' '||COALESCE(country,'') WHERE content_id=NEW.id; END;
CREATE TRIGGER media_search_insert AFTER INSERT ON content_media BEGIN
 UPDATE content_search SET captured=(SELECT json_extract(value,'$.value') FROM json_each(NEW.report_json,'$.fields') WHERE json_extract(value,'$.key')='capturedAt'),model=(SELECT json_extract(value,'$.value') FROM json_each(NEW.report_json,'$.fields') WHERE json_extract(value,'$.key')='model'),latitude=(SELECT json_extract(value,'$.value') FROM json_each(NEW.report_json,'$.fields') WHERE json_extract(value,'$.key')='latitude'),longitude=(SELECT json_extract(value,'$.value') FROM json_each(NEW.report_json,'$.fields') WHERE json_extract(value,'$.key')='longitude'),city=(SELECT json_extract(value,'$.value') FROM json_each(NEW.report_json,'$.fields') WHERE json_extract(value,'$.key')='city'),region=(SELECT json_extract(value,'$.value') FROM json_each(NEW.report_json,'$.fields') WHERE json_extract(value,'$.key')='region'),country=(SELECT json_extract(value,'$.value') FROM json_each(NEW.report_json,'$.fields') WHERE json_extract(value,'$.key')='country') WHERE content_id=NEW.content_id;
 UPDATE content_search SET search_text=COALESCE((SELECT original_name FROM contents WHERE id=NEW.content_id),'')||' '||COALESCE(model,'')||' '||COALESCE(city,'')||' '||COALESCE(region,'')||' '||COALESCE(country,'') WHERE content_id=NEW.content_id;
END;
CREATE TRIGGER media_search_update AFTER UPDATE OF report_json ON content_media BEGIN
 UPDATE content_search SET captured=(SELECT json_extract(value,'$.value') FROM json_each(NEW.report_json,'$.fields') WHERE json_extract(value,'$.key')='capturedAt'),model=(SELECT json_extract(value,'$.value') FROM json_each(NEW.report_json,'$.fields') WHERE json_extract(value,'$.key')='model'),latitude=(SELECT json_extract(value,'$.value') FROM json_each(NEW.report_json,'$.fields') WHERE json_extract(value,'$.key')='latitude'),longitude=(SELECT json_extract(value,'$.value') FROM json_each(NEW.report_json,'$.fields') WHERE json_extract(value,'$.key')='longitude'),city=(SELECT json_extract(value,'$.value') FROM json_each(NEW.report_json,'$.fields') WHERE json_extract(value,'$.key')='city'),region=(SELECT json_extract(value,'$.value') FROM json_each(NEW.report_json,'$.fields') WHERE json_extract(value,'$.key')='region'),country=(SELECT json_extract(value,'$.value') FROM json_each(NEW.report_json,'$.fields') WHERE json_extract(value,'$.key')='country') WHERE content_id=NEW.content_id;
 UPDATE content_search SET search_text=COALESCE((SELECT original_name FROM contents WHERE id=NEW.content_id),'')||' '||COALESCE(model,'')||' '||COALESCE(city,'')||' '||COALESCE(region,'')||' '||COALESCE(country,'') WHERE content_id=NEW.content_id;
END;
UPDATE content_media SET report_json=report_json;
UPDATE content_search SET search_text=COALESCE((SELECT original_name FROM contents WHERE id=content_search.content_id),'')||' '||COALESCE(model,'')||' '||COALESCE(city,'')||' '||COALESCE(region,'')||' '||COALESCE(country,'');
";

pub(super) fn archive_revision(conn: &Connection) -> Result<i64> {
    conn.query_row(
        "SELECT revision FROM archive_generation WHERE id=1",
        [],
        |r| r.get(0),
    )
    .map_err(err)
}
pub(super) fn migrate(conn: &Connection) -> Result<()> {
    let mut after = 0;
    loop {
        let rows = {
            let mut s=conn.prepare("SELECT c.id,(SELECT path FROM file_observations WHERE content_id=c.id ORDER BY id LIMIT 1) FROM contents c WHERE c.id>?1 AND c.original_name IS NULL ORDER BY c.id LIMIT 50").map_err(err)?;
            let rows = s
                .query_map([after], |r| {
                    Ok((r.get::<_, i64>(0)?, r.get::<_, Option<String>>(1)?))
                })
                .map_err(err)?
                .collect::<std::result::Result<Vec<_>, _>>()
                .map_err(err)?;
            rows
        };
        if rows.is_empty() {
            break;
        }
        for (id, path) in rows {
            after = id;
            if let Some(path) = path {
                if let Some(name) = Path::new(&path).file_name().and_then(|v| v.to_str()) {
                    conn.execute(
                        "UPDATE contents SET original_name=?2 WHERE id=?1",
                        params![id, name],
                    )
                    .map_err(err)?;
                }
            }
        }
    }
    Ok(())
}
#[derive(Serialize, Deserialize, Default)]
pub(super) struct CaptureOrganization {
    tags: Vec<i64>,
    favorite: bool,
    albums: Vec<String>,
}
pub(super) fn organization(conn: &Connection, id: i64) -> Result<CaptureOrganization> {
    let tags = {
        let mut s = conn
            .prepare("SELECT tag_id FROM library_capture_tags WHERE capture_id=?1 ORDER BY tag_id")
            .map_err(err)?;
        let rows = s
            .query_map([id], |r| r.get(0))
            .map_err(err)?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(err)?;
        rows
    };
    let albums = {
        let mut s = conn
            .prepare(
                "SELECT album_id FROM library_album_captures WHERE capture_id=?1 ORDER BY album_id",
            )
            .map_err(err)?;
        let rows = s
            .query_map([id], |r| r.get(0))
            .map_err(err)?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(err)?;
        rows
    };
    let favorite = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM library_favorites WHERE capture_id=?1)",
            [id],
            |r| r.get(0),
        )
        .map_err(err)?;
    Ok(CaptureOrganization {
        tags,
        favorite,
        albums,
    })
}
pub(super) fn restore_organization(
    conn: &Connection,
    id: i64,
    state: &CaptureOrganization,
) -> Result<()> {
    conn.execute("DELETE FROM library_capture_tags WHERE capture_id=?1", [id])
        .map_err(err)?;
    conn.execute(
        "DELETE FROM library_album_captures WHERE capture_id=?1",
        [id],
    )
    .map_err(err)?;
    conn.execute("DELETE FROM library_favorites WHERE capture_id=?1", [id])
        .map_err(err)?;
    for tag in &state.tags {
        conn.execute(
            "INSERT INTO library_capture_tags VALUES(?1,?2)",
            params![id, tag],
        )
        .map_err(err)?;
    }
    for album in &state.albums {
        conn.execute(
            "INSERT INTO library_album_captures VALUES(?1,?2)",
            params![album, id],
        )
        .map_err(err)?;
    }
    if state.favorite {
        conn.execute("INSERT INTO library_favorites VALUES(?1)", [id])
            .map_err(err)?;
    }
    Ok(())
}
pub(super) fn merge_organization(conn: &Connection, into: i64, from: i64) -> Result<()> {
    conn.execute("INSERT OR IGNORE INTO library_capture_tags SELECT ?1,tag_id FROM library_capture_tags WHERE capture_id=?2",params![into,from]).map_err(err)?;
    conn.execute("INSERT OR IGNORE INTO library_album_captures SELECT album_id,?1 FROM library_album_captures WHERE capture_id=?2",params![into,from]).map_err(err)?;
    conn.execute("INSERT OR IGNORE INTO library_favorites SELECT ?1 FROM library_favorites WHERE capture_id=?2",params![into,from]).map_err(err)?;
    Ok(())
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Tag {
    pub id: i64,
    pub parent_id: Option<i64>,
    pub name: String,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Album {
    pub id: String,
    pub name: String,
    pub smart: bool,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Device {
    pub model: String,
    pub display_name: String,
    pub source: Option<String>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Options {
    pub revision: i64,
    pub tags: Vec<Tag>,
    pub albums: Vec<Album>,
    pub devices: Vec<Device>,
}
#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct Filter {
    pub text: String,
    pub from: Option<String>,
    pub through: Option<String>,
    pub tag_id: Option<i64>,
    pub favorites: bool,
    pub has_gps: bool,
    pub camera: Option<String>,
    pub source_id: Option<String>,
    pub bounds: Option<geography::Bounds>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LibraryRequest {
    pub after: i64,
    pub filter: Filter,
    pub album_id: Option<String>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryItem {
    pub capture_id: i64,
    pub preferred: Content,
    pub versions: i64,
    pub archived_versions: i64,
    pub pending_versions: i64,
    pub favorite: bool,
    pub tags: Vec<i64>,
    pub burst: Option<String>,
    pub captured: Option<String>,
    pub camera: Option<String>,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryDetail {
    pub revision: i64,
    pub can_undo: bool,
    pub item: LibraryItem,
    pub versions: Vec<Content>,
    pub albums: Vec<String>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Edit {
    pub expected_revision: i64,
    pub capture_ids: Vec<i64>,
    pub action: String,
    pub tag_id: Option<i64>,
    pub album_id: Option<String>,
}
fn validate_filter(filter: &Filter) -> Result<()> {
    if let Some(bounds) = &filter.bounds {
        bounds.validate()?;
    }
    if filter.text.chars().count() > 200 {
        return Err("Use até 200 caracteres na busca.".into());
    }
    for date in [&filter.from, &filter.through].into_iter().flatten() {
        chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d")
            .map_err(|_| "Informe uma data válida.".to_owned())?;
    }
    if filter
        .from
        .as_ref()
        .zip(filter.through.as_ref())
        .is_some_and(|(a, b)| a > b)
    {
        return Err("O início do período deve vir antes do fim.".into());
    }
    Ok(())
}
fn library_item(conn: &Connection, id: i64, known: bool) -> Result<LibraryItem> {
    let preferred_contents = if known {
        KNOWN_CONTENTS
    } else {
        PREFERRED_CONTENTS
    };
    let preferred: i64 = conn
        .query_row(
            &format!("SELECT content_id FROM ({preferred_contents}) WHERE id=?1"),
            [id],
            |r| r.get(0),
        )
        .map_err(err)?;
    let versions=conn.query_row("SELECT COUNT(*) FROM capture_members m JOIN archive_files a ON a.content_id=m.content_id JOIN preservation p ON p.content_id=m.content_id AND p.value='preserve' WHERE m.capture_id=?1",[id],|r|r.get(0)).map_err(err)?;
    let versions = if known {
        conn.query_row(
            "SELECT COUNT(*) FROM capture_members WHERE capture_id=?1",
            [id],
            |r| r.get(0),
        )
        .map_err(err)?
    } else {
        versions
    };
    let archived_versions = conn.query_row("SELECT COUNT(*) FROM capture_members m WHERE m.capture_id=?1 AND EXISTS(SELECT 1 FROM archive_files a WHERE a.content_id=m.content_id)", [id], |r|r.get(0)).map_err(err)?;
    let pending_versions = conn.query_row("SELECT COUNT(*) FROM capture_members m LEFT JOIN preservation p ON p.content_id=m.content_id WHERE m.capture_id=?1 AND COALESCE(p.value,'pending')='pending'", [id], |r|r.get(0)).map_err(err)?;
    let (captured,camera,latitude,longitude)=conn.query_row("SELECT s.captured,COALESCE(d.display_name,s.model),s.latitude,s.longitude FROM content_search s LEFT JOIN device_aliases d ON d.raw_model=s.model WHERE s.content_id=?1",[preferred],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?))).map_err(err)?;
    let organization = organization(conn, id)?;
    let burst = conn
        .query_row(
            "SELECT burst_id FROM burst_members WHERE capture_id=?1",
            [id],
            |r| r.get(0),
        )
        .optional()
        .map_err(err)?;
    Ok(LibraryItem {
        capture_id: id,
        preferred: content(conn, preferred)?,
        versions,
        archived_versions,
        pending_versions,
        favorite: organization.favorite,
        tags: organization.tags,
        burst,
        captured,
        camera,
        latitude,
        longitude,
    })
}
impl Workspace {
    pub fn library_options(&self) -> Result<Options> {
        let conn = self.open()?;
        let tags = {
            let mut s = conn
                .prepare(
                    "SELECT id,parent_id,name FROM library_tags ORDER BY normalized,id LIMIT 5000",
                )
                .map_err(err)?;
            let rows = s
                .query_map([], |r| {
                    Ok(Tag {
                        id: r.get(0)?,
                        parent_id: r.get(1)?,
                        name: r.get(2)?,
                    })
                })
                .map_err(err)?
                .collect::<std::result::Result<Vec<_>, _>>()
                .map_err(err)?;
            rows
        };
        let albums = {
            let mut s=conn.prepare("SELECT id,name,rules_json IS NOT NULL FROM library_albums ORDER BY name,id LIMIT 500").map_err(err)?;
            let rows = s
                .query_map([], |r| {
                    Ok(Album {
                        id: r.get(0)?,
                        name: r.get(1)?,
                        smart: r.get(2)?,
                    })
                })
                .map_err(err)?
                .collect::<std::result::Result<Vec<_>, _>>()
                .map_err(err)?;
            rows
        };
        let devices = {
            let mut s=conn.prepare("SELECT DISTINCT s.model,COALESCE(d.display_name,s.model),d.source FROM content_search s LEFT JOIN device_aliases d ON d.raw_model=s.model WHERE s.model IS NOT NULL ORDER BY s.model LIMIT 500").map_err(err)?;
            let rows = s
                .query_map([], |r| {
                    Ok(Device {
                        model: r.get(0)?,
                        display_name: r.get(1)?,
                        source: r.get(2)?,
                    })
                })
                .map_err(err)?
                .collect::<std::result::Result<Vec<_>, _>>()
                .map_err(err)?;
            rows
        };
        Ok(Options {
            revision: revision(&conn)?,
            tags,
            albums,
            devices,
        })
    }
    pub fn library(&self, request: LibraryRequest) -> Result<Page<LibraryItem>> {
        self.library_query(request, None)
    }
    pub fn known_library(&self, request: LibraryRequest, scope: &str) -> Result<Page<LibraryItem>> {
        if !["all", "archived", "sourceonly", "review"].contains(&scope) {
            return Err("Filtro de biblioteca inválido.".into());
        }
        self.library_query(request, Some(scope))
    }
    fn library_query(
        &self,
        request: LibraryRequest,
        scope: Option<&str>,
    ) -> Result<Page<LibraryItem>> {
        let mut conn = self.open()?;
        let tx = conn.transaction().map_err(err)?;
        let mut filter = request.filter;
        let mut album = request.album_id;
        if let Some(ref id) = album {
            let rules: Option<String> = tx
                .query_row(
                    "SELECT rules_json FROM library_albums WHERE id=?1",
                    [id],
                    |r| r.get(0),
                )
                .map_err(err)?;
            if let Some(rules) = rules {
                filter = serde_json::from_str(&rules).map_err(err)?;
                album = None;
            }
        }
        validate_filter(&filter)?;
        let text = filter.text.trim();
        let fts = if text.chars().count() >= 3 {
            Some(format!("\"{}\"", text.replace('"', "\"\"")))
        } else {
            None
        };
        let like = format!(
            "%{}%",
            text.replace('\\', "\\\\")
                .replace('%', "\\%")
                .replace('_', "\\_")
        );
        let tag_match = super::version_organization::TAG_MATCH;
        let album_match = super::version_organization::ALBUM_MATCH;
        let known = scope.is_some();
        let preferred_contents = if known {
            KNOWN_CONTENTS
        } else {
            PREFERRED_CONTENTS
        };
        let archive_join = if known {
            ""
        } else {
            "JOIN archive_files a ON a.content_id=m.content_id JOIN preservation p ON p.content_id=m.content_id AND p.value='preserve'"
        };
        let source_join = if known {
            ""
        } else {
            "JOIN archive_files sa ON sa.content_id=scoped.content_id JOIN preservation sp ON sp.content_id=scoped.content_id AND sp.value='preserve'"
        };
        // Scope applies to the capture; media state is never inferred from a cached thumbnail.
        let scope_sql = match scope {
            Some("archived") => "AND EXISTS(SELECT 1 FROM capture_members sm JOIN archive_files af ON af.content_id=sm.content_id WHERE sm.capture_id=g.id)",
            Some("sourceonly") => "AND NOT EXISTS(SELECT 1 FROM capture_members sm JOIN archive_files af ON af.content_id=sm.content_id WHERE sm.capture_id=g.id)",
            Some("review") => "AND EXISTS(SELECT 1 FROM capture_members sm LEFT JOIN preservation sp ON sp.content_id=sm.content_id WHERE sm.capture_id=g.id AND COALESCE(sp.value,'pending')='pending')",
            _ => "",
        };
        let ids = {
            let mut stmt=tx.prepare(&format!("WITH RECURSIVE preferred AS({preferred_contents}), subtree(id) AS(SELECT id FROM library_tags WHERE id=?4 UNION ALL SELECT t.id FROM library_tags t JOIN subtree s ON t.parent_id=s.id) SELECT g.id FROM capture_groups g WHERE g.id>?1 {scope_sql} AND (?5=0 OR EXISTS(SELECT 1 FROM library_favorites f WHERE f.capture_id=g.id)) AND EXISTS(SELECT 1 FROM capture_members m {archive_join} JOIN content_search s ON s.content_id=m.content_id LEFT JOIN device_aliases d ON d.raw_model=s.model WHERE m.capture_id=g.id AND {tag_match} AND {album_match} AND (?2 IS NULL OR substr(s.captured,1,10)>=?2) AND (?3 IS NULL OR substr(s.captured,1,10)<=?3) AND (?7=0 OR (s.latitude IS NOT NULL AND s.longitude IS NOT NULL)) AND (?8 IS NULL OR s.model=?8) AND (?9 IS NULL OR EXISTS(SELECT 1 FROM capture_members scoped {source_join} JOIN source_files f ON f.content_id=scoped.content_id WHERE scoped.capture_id=g.id AND f.source_id=?9)) AND (?10='' OR (?11 IS NOT NULL AND (s.content_id IN(SELECT rowid FROM content_fts WHERE content_fts MATCH ?11) OR s.content_id IN(SELECT f.content_id FROM source_files f JOIN source_fts ON source_fts.rowid=f.id WHERE source_fts MATCH ?11))) OR (?11 IS NULL AND (s.search_text LIKE ?12 ESCAPE char(92) OR EXISTS(SELECT 1 FROM source_files f WHERE f.content_id=s.content_id AND (f.filename LIKE ?12 ESCAPE char(92) OR f.relative_path LIKE ?12 ESCAPE char(92))))) OR d.display_name LIKE ?12 ESCAPE char(92)) AND (?13 IS NULL OR (m.content_id=(SELECT content_id FROM preferred WHERE id=g.id) AND s.latitude BETWEEN ?13 AND ?14 AND s.longitude BETWEEN ?15 AND ?16))) ORDER BY g.id LIMIT 51")).map_err(err)?;
            let rows = stmt
                .query_map(
                    params![
                        request.after,
                        filter.from,
                        filter.through,
                        filter.tag_id,
                        filter.favorites,
                        album,
                        filter.has_gps,
                        filter.camera,
                        filter.source_id,
                        text,
                        fts,
                        like,
                        filter.bounds.as_ref().map(|b| b.south),
                        filter.bounds.as_ref().map(|b| b.north),
                        filter.bounds.as_ref().map(|b| b.west),
                        filter.bounds.as_ref().map(|b| b.east)
                    ],
                    |r| r.get::<_, i64>(0),
                )
                .map_err(err)?
                .collect::<std::result::Result<Vec<_>, _>>()
                .map_err(err)?;
            rows
        };
        let next = if ids.len() > 50 { Some(ids[49]) } else { None };
        let items = ids
            .into_iter()
            .take(50)
            .map(|id| library_item(&tx, id, known))
            .collect::<Result<Vec<_>>>()?;
        Ok(Page { items, next })
    }
    pub fn library_detail(&self, id: i64) -> Result<LibraryDetail> {
        self.library_detail_query(id, false)
    }
    pub fn known_library_detail(&self, id: i64) -> Result<LibraryDetail> {
        self.library_detail_query(id, true)
    }
    fn library_detail_query(&self, id: i64, known: bool) -> Result<LibraryDetail> {
        let mut conn = self.open()?;
        let tx = conn.transaction().map_err(err)?;
        let item = library_item(&tx, id, known)?;
        let ids = {
            let joins = if known {
                ""
            } else {
                "JOIN archive_files a ON a.content_id=m.content_id JOIN preservation p ON p.content_id=m.content_id AND p.value='preserve'"
            };
            let mut stmt=tx.prepare(&format!("SELECT m.content_id FROM capture_members m {joins} WHERE m.capture_id=?1 ORDER BY m.content_id LIMIT 500")).map_err(err)?;
            let rows = stmt
                .query_map([id], |r| r.get::<_, i64>(0))
                .map_err(err)?
                .collect::<std::result::Result<Vec<_>, _>>()
                .map_err(err)?;
            rows
        };
        let versions = ids
            .into_iter()
            .map(|id| content(&tx, id))
            .collect::<Result<Vec<_>>>()?;
        let albums = organization(&tx, id)?.albums;
        Ok(LibraryDetail {
            revision: revision(&tx)?,
            can_undo: super::review::can_undo(&tx, item.preferred.id)?,
            item,
            versions,
            albums,
        })
    }
    pub fn save_tag(&self, id: Option<i64>, parent: Option<i64>, name: &str) -> Result<i64> {
        let name = name.trim();
        if name.is_empty() || name.chars().count() > 80 {
            return Err("Use um nome de tag entre 1 e 80 caracteres.".into());
        }
        let mut conn = self.open()?;
        let tx = conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(err)?;
        if let Some(parent) = parent {
            let invalid:bool=tx.query_row("WITH RECURSIVE parents(id,parent_id,depth) AS(SELECT id,parent_id,1 FROM library_tags WHERE id=?1 UNION ALL SELECT t.id,t.parent_id,p.depth+1 FROM library_tags t JOIN parents p ON t.id=p.parent_id WHERE p.depth<21) SELECT NOT EXISTS(SELECT 1 FROM parents) OR EXISTS(SELECT 1 FROM parents WHERE id=?2 OR depth>20)",params![parent,id],|r|r.get(0)).map_err(err)?;
            if invalid {
                return Err("A categoria precisa existir e não pode criar um ciclo ou ultrapassar 20 níveis.".into());
            }
        }
        let result = if let Some(id) = id {
            if tx
                .execute(
                    "UPDATE library_tags SET parent_id=?2,name=?3,normalized=?4 WHERE id=?1",
                    params![id, parent, name, name.to_lowercase()],
                )
                .map_err(err)?
                == 0
            {
                return Err("Tag não encontrada.".into());
            }
            id
        } else {
            tx.execute(
                "INSERT INTO library_tags(parent_id,name,normalized)VALUES(?1,?2,?3)",
                params![parent, name, name.to_lowercase()],
            )
            .map_err(err)?;
            tx.last_insert_rowid()
        };
        tx.commit().map_err(err)?;
        Ok(result)
    }
    pub fn save_album(&self, name: &str, rules: Option<Filter>) -> Result<String> {
        if name.trim().is_empty() || name.chars().count() > 100 {
            return Err("Informe um nome de álbum com até 100 caracteres.".into());
        }
        if let Some(ref rules) = rules {
            validate_filter(rules)?;
        }
        let conn = self.open()?;
        let id = Uuid::new_v4().to_string();
        conn.execute(
            "INSERT INTO library_albums VALUES(?1,?2,?3)",
            params![
                id,
                name.trim(),
                rules
                    .map(|r| serde_json::to_string(&r))
                    .transpose()
                    .map_err(err)?
            ],
        )
        .map_err(err)?;
        Ok(id)
    }
    pub fn set_device_alias(&self, model: &str, name: &str) -> Result<()> {
        if model.is_empty()
            || model.chars().count() > 200
            || name.trim().is_empty()
            || name.chars().count() > 100
        {
            return Err("Informe o código e um nome de equipamento válido.".into());
        }
        let conn = self.open()?;
        conn.execute("INSERT INTO device_aliases(raw_model,display_name)VALUES(?1,?2)ON CONFLICT(raw_model)DO UPDATE SET display_name=excluded.display_name,source='manual'",params![model,name.trim()]).map_err(err)?;
        Ok(())
    }
    pub fn edit_library(&self, change: Edit) -> Result<i64> {
        let mut conn = self.open()?;
        let tx = conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(err)?;
        check_revision(&tx, change.expected_revision)?;
        let before = groups::organization_snapshot(&tx, &change.capture_ids)?;
        let mut anchor = None;
        for id in &change.capture_ids {
            anchor = anchor.or(tx
                .query_row(
                    "SELECT MIN(content_id) FROM capture_members WHERE capture_id=?1",
                    [id],
                    |r| r.get::<_, Option<i64>>(0),
                )
                .map_err(err)?);
            match change.action.as_str() {
                "favorite" => {
                    tx.execute("INSERT OR IGNORE INTO library_favorites VALUES(?1)", [id])
                        .map_err(err)?;
                }
                "unfavorite" => {
                    tx.execute("DELETE FROM library_favorites WHERE capture_id=?1", [id])
                        .map_err(err)?;
                }
                "add_tag" => {
                    let tag = change.tag_id.ok_or("Escolha uma tag")?;
                    tx.execute(
                        "INSERT OR IGNORE INTO library_capture_tags VALUES(?1,?2)",
                        params![id, tag],
                    )
                    .map_err(err)?;
                }
                "remove_tag" => {
                    tx.execute(
                        "DELETE FROM library_capture_tags WHERE capture_id=?1 AND tag_id=?2",
                        params![id, change.tag_id.ok_or("Escolha uma tag")?],
                    )
                    .map_err(err)?;
                }
                "add_album" => {
                    let album = change.album_id.as_deref().ok_or("Escolha um álbum")?;
                    let smart: bool = tx
                        .query_row(
                            "SELECT rules_json IS NOT NULL FROM library_albums WHERE id=?1",
                            [album],
                            |r| r.get(0),
                        )
                        .map_err(err)?;
                    if smart {
                        return Err("Coleções por filtros são atualizadas pela busca; escolha um álbum manual.".into());
                    }
                    tx.execute(
                        "INSERT OR IGNORE INTO library_album_captures VALUES(?1,?2)",
                        params![album, id],
                    )
                    .map_err(err)?;
                }
                "remove_album" => {
                    tx.execute(
                        "DELETE FROM library_album_captures WHERE album_id=?1 AND capture_id=?2",
                        params![change.album_id.as_deref().ok_or("Escolha um álbum")?, id],
                    )
                    .map_err(err)?;
                }
                _ => return Err("Ação de organização inválida.".into()),
            }
        }
        let event = record(
            &tx,
            "library_organization",
            anchor.ok_or("Selecione capturas com versões")?,
            None,
            None,
            Some(match change.action.as_str() {
                "favorite" => "Favoritos adicionados",
                "unfavorite" => "Favoritos removidos",
                "add_tag" => "Tags aplicadas",
                "remove_tag" => "Tags removidas",
                "add_album" => "Capturas incluídas no álbum",
                _ => "Capturas removidas do álbum",
            }),
        )?;
        groups::save_snapshot(&tx, event, &before)?;
        tx.commit().map_err(err)?;
        Ok(event)
    }
}
#[tauri::command]
pub async fn global_library_options(state: tauri::State<'_, Shared>) -> Result<Options> {
    let w = state.inner().clone();
    blocking(move || w.library_options()).await
}
#[tauri::command]
pub async fn list_global_library(
    request: LibraryRequest,
    state: tauri::State<'_, Shared>,
) -> Result<Page<LibraryItem>> {
    let w = state.inner().clone();
    blocking(move || w.library(request)).await
}
#[tauri::command]
pub async fn global_library_detail(
    capture_id: i64,
    state: tauri::State<'_, Shared>,
) -> Result<LibraryDetail> {
    let w = state.inner().clone();
    blocking(move || w.library_detail(capture_id)).await
}
#[tauri::command]
pub async fn save_global_tag(
    id: Option<i64>,
    parent_id: Option<i64>,
    name: String,
    state: tauri::State<'_, Shared>,
) -> Result<i64> {
    let w = state.inner().clone();
    blocking(move || w.save_tag(id, parent_id, &name)).await
}
#[tauri::command]
pub async fn save_global_album(
    name: String,
    rules: Option<Filter>,
    state: tauri::State<'_, Shared>,
) -> Result<String> {
    let w = state.inner().clone();
    blocking(move || w.save_album(&name, rules)).await
}
#[tauri::command]
pub async fn set_global_device_alias(
    model: String,
    name: String,
    state: tauri::State<'_, Shared>,
) -> Result<()> {
    let w = state.inner().clone();
    blocking(move || w.set_device_alias(&model, &name)).await
}
#[tauri::command]
pub async fn edit_global_library(change: Edit, state: tauri::State<'_, Shared>) -> Result<i64> {
    let w = state.inner().clone();
    blocking(move || w.edit_library(change)).await
}

#[tauri::command]
pub async fn list_known_library(
    request: LibraryRequest,
    scope: String,
    state: tauri::State<'_, Shared>,
) -> Result<Page<LibraryItem>> {
    let w = state.inner().clone();
    blocking(move || w.known_library(request, &scope)).await
}
#[tauri::command]
pub async fn known_library_detail(
    capture_id: i64,
    state: tauri::State<'_, Shared>,
) -> Result<LibraryDetail> {
    let w = state.inner().clone();
    blocking(move || w.known_library_detail(capture_id)).await
}
