use super::*;
use crate::global_catalog::version_organization::Change;
fn change(
    w: &Workspace,
    id: i64,
    tag: Option<i64>,
    album: Option<String>,
    mode: &str,
) -> Result<i64> {
    w.edit_version_organization(Change {
        expected_revision: w.library_options()?.revision,
        content_id: id,
        kind: if tag.is_some() { "tag" } else { "album" }.into(),
        tag_id: tag,
        album_id: album,
        mode: mode.into(),
    })
}
#[test]
fn version_organization_inheritance_exceptions_reset_and_undo_are_independent() {
    let f = Fixture::new();
    let (_, items) = prepare(&f);
    let (a, b) = (items[0].id, items[1].id);
    relate(&f.workspace, a, b, "linked");
    let capture = f.workspace.capture(a, 0, 0).unwrap().id;
    let tag = f.workspace.save_tag(None, None, "Shared").unwrap();
    edit(&f.workspace, vec![capture], "add_tag", Some(tag), None);
    for id in [a, b] {
        assert!(f.workspace.version_organization(id).unwrap().tags[0].effective);
    }
    let rev = change(&f.workspace, b, Some(tag), None, "exclude").unwrap();
    assert!(!f.workspace.version_organization(b).unwrap().tags[0].effective);
    assert!(f.workspace.version_organization(a).unwrap().tags[0].effective);
    f.workspace.undo_review(a, rev).unwrap();
    assert!(f.workspace.version_organization(b).unwrap().tags[0]
        .exception
        .is_none());
    change(&f.workspace, b, Some(tag), None, "include").unwrap();
    edit(&f.workspace, vec![capture], "remove_tag", Some(tag), None);
    assert!(f.workspace.version_organization(b).unwrap().tags[0].effective);
    assert!(f.workspace.version_organization(a).unwrap().tags.is_empty());
    change(&f.workspace, b, Some(tag), None, "inherit").unwrap();
    assert!(f.workspace.version_organization(b).unwrap().tags.is_empty());
}
#[test]
fn version_organization_filters_require_one_kept_version_to_match_tag_album_and_date() {
    let f = Fixture::new();
    let (_, items) = prepare(&f);
    let (a, b) = (items[0].id, items[1].id);
    relate(&f.workspace, a, b, "linked");
    let parent = f.workspace.save_tag(None, None, "Parent").unwrap();
    let tag = f.workspace.save_tag(None, Some(parent), "Child").unwrap();
    let album = f.workspace.save_album("Manual", None).unwrap();
    change(&f.workspace, a, Some(tag), None, "include").unwrap();
    change(&f.workspace, b, None, Some(album.clone()), "include").unwrap();
    let filter = Filter {
        tag_id: Some(parent),
        ..Default::default()
    };
    assert_eq!(browse(&f.workspace, filter.clone()).len(), 1);
    let find = |filter: Filter| {
        f.workspace
            .library(LibraryRequest {
                after: 0,
                filter,
                album_id: Some(album.clone()),
            })
            .unwrap()
            .items
            .len()
    };
    assert_eq!(
        find(filter.clone()),
        0,
        "Different versions cannot satisfy separate halves of a filter"
    );
    change(&f.workspace, a, None, Some(album.clone()), "include").unwrap();
    assert_eq!(find(filter.clone()), 1);
    assert!(browse(
        &f.workspace,
        Filter {
            from: Some("2026-01-01".into()),
            ..filter.clone()
        }
    )
    .is_empty());
    choose(&f.workspace, a, "exclude");
    assert!(browse(&f.workspace, filter).is_empty());
}
#[test]
fn version_organization_survives_split_merge_and_rejects_stale_and_smart_album_edits() {
    let f = Fixture::new();
    let (_, items) = prepare(&f);
    let (a, b) = (items[0].id, items[1].id);
    let tag = f.workspace.save_tag(None, None, "Version").unwrap();
    change(&f.workspace, b, Some(tag), None, "include").unwrap();
    relate(&f.workspace, a, b, "linked");
    assert!(f.workspace.version_organization(b).unwrap().tags[0].effective);
    let rev = f.workspace.library_options().unwrap().revision;
    f.workspace
        .organize(groups::OrganizationChange {
            expected_revision: rev,
            content_id: b,
            action: "split".into(),
            capture_ids: vec![],
        })
        .unwrap();
    assert!(f.workspace.version_organization(b).unwrap().tags[0].effective);
    assert!(f.workspace.version_organization(a).unwrap().tags.is_empty());
    assert!(f
        .workspace
        .edit_version_organization(Change {
            expected_revision: rev,
            content_id: a,
            kind: "tag".into(),
            tag_id: Some(tag),
            album_id: None,
            mode: "include".into()
        })
        .is_err());
    let smart = f
        .workspace
        .save_album("Automatic", Some(Filter::default()))
        .unwrap();
    assert!(change(&f.workspace, a, None, Some(smart), "include").is_err());
    let rev = f.workspace.library_options().unwrap().revision;
    assert_eq!(
        change(&f.workspace, b, Some(tag), None, "include").unwrap(),
        rev
    );
}
#[test]
fn version_organization_and_burst_corrections_round_trip_in_backup_and_restore() {
    let f = Fixture::new();
    let (_, items) = prepare(&f);
    let (a, b) = (items[0].id, items[1].id);
    let tag = f.workspace.save_tag(None, None, "Version").unwrap();
    let album = f.workspace.save_album("Manual", None).unwrap();
    change(&f.workspace, b, Some(tag), None, "include").unwrap();
    change(&f.workspace, b, None, Some(album), "exclude").unwrap();
    let rev = f.workspace.library_options().unwrap().revision;
    f.workspace
        .dismiss_burst_suggestion(a, b, rev, true)
        .unwrap();
    let backup = f.workspace.create_catalog_backup(None).unwrap();
    let text = fs::read_to_string(Path::new(&backup.path).join("organization.ndjson")).unwrap();
    for table in ["version_tags", "version_albums", "burst_rejections"] {
        assert!(text.contains(table));
    }
    change(&f.workspace, b, Some(tag), None, "inherit").unwrap();
    let preview = f.workspace.prepare_catalog_restore(&backup.path).unwrap();
    f.workspace.approve_catalog_restore(&preview.id).unwrap();
    let profile = f.root.join("profile");
    drop(f.workspace);
    let w = Workspace::new(&profile);
    let state = w.version_organization(b).unwrap();
    assert_eq!(state.tags[0].exception, Some(true));
    assert_eq!(state.albums[0].exception, Some(false));
    assert_eq!(w.burst_evidence(a, b).unwrap().status, "rejected");
}
#[test]
fn schema_sixteen_migration_preserves_assignments_and_rolls_back_on_conflict() {
    let f = Fixture::new();
    let a = review_content(&f, "migration");
    let tag = f.workspace.save_tag(None, None, "Shared").unwrap();
    let capture = f.workspace.capture(a, 0, 0).unwrap().id;
    edit(&f.workspace, vec![capture], "add_tag", Some(tag), None);
    let down="DROP TABLE version_tags;DROP TABLE version_albums;DROP TRIGGER burst_metadata_update;DROP TABLE burst_signals;DROP TABLE burst_rejections;PRAGMA user_version=15;";
    let conn = f.workspace.open().unwrap();
    conn.execute_batch(down).unwrap();
    drop(conn);
    assert!(f.workspace.status().is_ok());
    assert!(f.workspace.version_organization(a).unwrap().tags[0].effective);
    let conn = f.workspace.open().unwrap();
    conn.execute_batch(down).unwrap();
    conn.execute_batch("CREATE TABLE burst_signals(broken TEXT)")
        .unwrap();
    assert!(f.workspace.status().is_err());
    assert_eq!(
        conn.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        15
    );
    assert!(!conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE name='version_tags')",
            [],
            |r| r.get::<_, bool>(0)
        )
        .unwrap());
}
