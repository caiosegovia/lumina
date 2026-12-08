use super::super::library_view::{Edit, Filter, LibraryRequest};
use super::*;
fn prepare(f: &Fixture) -> (String, Vec<Content>) {
    let (source, _) = f.source(
        "card",
        &[("first.jpg", b"first"), ("second.jpg", b"second")],
    );
    f.scan(&source);
    let contents = f.workspace.contents(None, 0, false).unwrap().items;
    let conn = f.workspace.open().unwrap();
    for (n, c) in contents.iter().enumerate() {
        let json: String = conn
            .query_row(
                "SELECT report_json FROM content_media WHERE content_id=?1",
                [c.id],
                |r| r.get(0),
            )
            .unwrap();
        let mut report: serde_json::Value = serde_json::from_str(&json).unwrap();
        report["fields"] = serde_json::json!([{"key":"capturedAt","label":"Data","value":if n==0{"2025-05-04T12:00:00"}else{"2024-05-04T12:00:00"},"source":"fixture","estimated":false},{"key":"model","label":"Modelo","value":"fixture-code","source":"fixture","estimated":false},{"key":"latitude","label":"Latitude","value":-23.0,"source":"fixture","estimated":false},{"key":"longitude","label":"Longitude","value":-46.0,"source":"fixture","estimated":false},{"key":"city","label":"Cidade","value":"Campinas","source":"fixture","estimated":false}]);
        conn.execute(
            "UPDATE content_media SET report_json=?2 WHERE content_id=?1",
            params![c.id, serde_json::to_string(&report).unwrap()],
        )
        .unwrap();
        choose(&f.workspace, c.id, "preserve");
    }
    let root = f.root.join("library-archive");
    fs::create_dir_all(&root).unwrap();
    f.workspace
        .register_archive(root.to_str().unwrap(), "Library QA")
        .unwrap();
    let plan = f.workspace.create_plan(Some(&source)).unwrap();
    f.workspace.execute_plan(&plan);
    f.workspace.start_plan(&plan, true).unwrap();
    f.workspace.execute_plan(&plan);
    assert_eq!(f.workspace.plans(Some(&source)).unwrap()[0].verified, 2);
    (source, contents)
}
fn browse(w: &Workspace, filter: Filter) -> Vec<super::super::library_view::LibraryItem> {
    w.library(LibraryRequest {
        after: 0,
        filter,
        album_id: None,
    })
    .unwrap()
    .items
}

#[test]
fn known_library_shows_pending_media_without_copy_or_preservation() {
    let f = Fixture::new();
    let (source, _) = f.source(
        "unreviewed",
        &[("new.jpg", b"new media"), ("other.jpg", b"other media")],
    );
    f.scan(&source);
    let request = || LibraryRequest {
        after: 0,
        filter: Filter::default(),
        album_id: None,
    };
    assert!(f.workspace.library(request()).unwrap().items.is_empty());
    let all = f.workspace.known_library(request(), "all").unwrap().items;
    assert_eq!(all.len(), 2);
    assert!(all
        .iter()
        .all(|i| i.archived_versions == 0 && i.pending_versions == 1));
    assert_eq!(
        f.workspace
            .known_library(request(), "sourceonly")
            .unwrap()
            .items
            .len(),
        2
    );
    assert_eq!(
        f.workspace
            .known_library(request(), "review")
            .unwrap()
            .items
            .len(),
        2
    );
    assert!(f
        .workspace
        .known_library(request(), "archived")
        .unwrap()
        .items
        .is_empty());
    let detail = f.workspace.known_library_detail(all[0].capture_id).unwrap();
    assert_eq!(detail.versions.len(), 1);
    assert!(f.workspace.library_detail(all[0].capture_id).is_err());
    assert_eq!(f.scalar("SELECT COUNT(*) FROM archive_files"), 0);
    assert_eq!(
        f.scalar("SELECT COUNT(*) FROM preservation WHERE value='preserve'"),
        0
    );
    let filtered = f
        .workspace
        .known_library(
            LibraryRequest {
                after: 0,
                filter: Filter {
                    text: "new.jpg".into(),
                    source_id: Some(source),
                    ..Default::default()
                },
                album_id: None,
            },
            "all",
        )
        .unwrap();
    assert_eq!(filtered.items.len(), 1);
    assert!(f.workspace.known_library(request(), "invalid").is_err());
}

#[test]
fn known_library_copy_state_does_not_hide_uncopied_versions_or_rewrite_legacy_contract() {
    let f = Fixture::new();
    let (_, originals) = prepare(&f);
    let (source, _) = f.source("new-source", &[("third.jpg", b"third uncopied")]);
    f.scan(&source);
    let third = f.workspace.contents(Some(&source), 0, false).unwrap().items[0].id;
    relate(&f.workspace, originals[0].id, third, "linked");
    let request = || LibraryRequest {
        after: 0,
        filter: Filter::default(),
        album_id: None,
    };
    let all = f.workspace.known_library(request(), "all").unwrap().items;
    assert_eq!(all.len(), 2);
    let mixed = all.iter().find(|i| i.versions == 2).unwrap();
    assert_eq!(mixed.archived_versions, 1);
    assert_eq!(
        f.workspace
            .known_library_detail(mixed.capture_id)
            .unwrap()
            .versions
            .len(),
        2
    );
    assert_eq!(
        f.workspace
            .library_detail(mixed.capture_id)
            .unwrap()
            .versions
            .len(),
        1
    );
    assert_eq!(
        f.workspace
            .known_library(request(), "archived")
            .unwrap()
            .items
            .len(),
        2
    );
    assert_eq!(
        f.workspace
            .known_library(request(), "review")
            .unwrap()
            .items
            .len(),
        1
    );
    assert_eq!(f.scalar("SELECT COUNT(*) FROM archive_files"), 2);
}
fn edit(
    w: &Workspace,
    captures: Vec<i64>,
    action: &str,
    tag: Option<i64>,
    album: Option<String>,
) -> i64 {
    w.edit_library(Edit {
        expected_revision: w.library_options().unwrap().revision,
        capture_ids: captures,
        action: action.into(),
        tag_id: tag,
        album_id: album,
    })
    .unwrap()
}
#[test]
fn library_contains_only_centralized_preserved_versions_one_entry_per_capture() {
    let f = Fixture::new();
    let (_, items) = prepare(&f);
    assert_eq!(browse(&f.workspace, Filter::default()).len(), 2);
    relate(&f.workspace, items[0].id, items[1].id, "linked");
    let found = browse(&f.workspace, Filter::default());
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].versions, 2);
    choose(&f.workspace, items[1].id, "exclude");
    assert_eq!(browse(&f.workspace, Filter::default())[0].versions, 1);
    assert_eq!(f.scalar("SELECT COUNT(*) FROM archive_files"), 2);
    let (source, _) = f.source("later", &[("third.jpg", b"third")]);
    f.scan(&source);
    let third = f.workspace.contents(Some(&source), 0, false).unwrap().items[0].id;
    choose(&f.workspace, third, "preserve");
    assert_eq!(browse(&f.workspace, Filter::default()).len(), 1);
}
#[test]
fn geography_counts_captures_and_bounds_filter_smart_collections() {
    let f = Fixture::new();
    let (source, items) = prepare(&f);
    let world = super::super::geography::Bounds::default();
    let view = f.workspace.library_geography(Some(&source), world).unwrap();
    assert_eq!((view.located, view.unlocated), (2, 0));
    assert_eq!(view.clusters.iter().map(|c| c.captures).sum::<i64>(), 2);
    assert_eq!(view.periods.len(), 2);
    let bounds = view.clusters[0].bounds.clone();
    let filter = Filter {
        bounds: Some(bounds),
        ..Default::default()
    };
    assert_eq!(browse(&f.workspace, filter.clone()).len(), 2);
    let album = f.workspace.save_album("GPS region", Some(filter)).unwrap();
    assert_eq!(
        f.workspace
            .library(LibraryRequest {
                after: 0,
                filter: Filter::default(),
                album_id: Some(album)
            })
            .unwrap()
            .items
            .len(),
        2
    );
    let elsewhere = super::super::geography::Bounds {
        south: 10.,
        north: 20.,
        west: 10.,
        east: 20.,
    };
    assert!(browse(
        &f.workspace,
        Filter {
            bounds: Some(elsewhere),
            ..Default::default()
        }
    )
    .is_empty());
    relate(&f.workspace, items[0].id, items[1].id, "linked");
    let view = f
        .workspace
        .library_geography(None, Default::default())
        .unwrap();
    assert_eq!(
        view.located, 1,
        "Versions must never double-count a capture"
    );
    let invalid = super::super::geography::Bounds {
        south: 0.,
        north: 0.,
        west: 10.,
        east: 20.,
    };
    assert!(f.workspace.library_geography(None, invalid).is_err());
}
#[test]
fn geography_uses_preserved_preferred_version_and_falls_back_when_excluded() {
    let f = Fixture::new();
    let (_, items) = prepare(&f);
    relate(&f.workspace, items[0].id, items[1].id, "linked");
    let conn = f.workspace.open().unwrap();
    conn.execute(
        "UPDATE content_search SET latitude=10,longitude=20 WHERE content_id=?1",
        [items[1].id],
    )
    .unwrap();
    conn.execute(
        "UPDATE capture_groups SET preferred=?1 WHERE id=(SELECT capture_id FROM capture_members WHERE content_id=?1)",
        [items[1].id],
    )
    .unwrap();
    let view = f
        .workspace
        .library_geography(None, Default::default())
        .unwrap();
    assert_eq!(view.located, 1);
    assert_eq!(
        (view.clusters[0].latitude, view.clusters[0].longitude),
        (10., 20.)
    );
    let preferred_region = view.clusters[0].bounds.clone();
    let other_region = super::super::geography::Bounds {
        south: -24.,
        north: -22.,
        west: -47.,
        east: -45.,
    };
    assert!(
        browse(
            &f.workspace,
            Filter {
                bounds: Some(other_region),
                ..Default::default()
            }
        )
        .is_empty(),
        "The map must not find a capture through the GPS of another preserved version"
    );
    assert_eq!(
        browse(
            &f.workspace,
            Filter {
                bounds: Some(preferred_region.clone()),
                ..Default::default()
            }
        )
        .len(),
        1
    );

    let (later, _) = f.source("later-card", &[("copy.jpg", b"reduced")]);
    // The source contains the first version only; the preferred version came
    // from the earlier source. Both map and list retain capture-level scope.
    let first_bytes = fs::read(f.root.join("card").join(&items[0].filename)).unwrap();
    fs::write(f.root.join("later-card/copy.jpg"), first_bytes).unwrap();
    f.scan(&later);
    let scoped = f
        .workspace
        .library_geography(Some(&later), Default::default())
        .unwrap();
    assert_eq!(scoped.located, 1);
    assert_eq!(
        browse(
            &f.workspace,
            Filter {
                source_id: Some(later),
                bounds: Some(preferred_region),
                ..Default::default()
            }
        )
        .len(),
        1
    );

    choose(&f.workspace, items[1].id, "exclude");
    let view = f
        .workspace
        .library_geography(None, Default::default())
        .unwrap();
    assert_eq!(view.located, 1);
    assert_eq!(
        (view.clusters[0].latitude, view.clusters[0].longitude),
        (-23., -46.)
    );

    conn.execute(
        "UPDATE content_search SET latitude=NULL,longitude=NULL WHERE content_id=?1",
        [items[0].id],
    )
    .unwrap();
    let view = f
        .workspace
        .library_geography(None, Default::default())
        .unwrap();
    assert_eq!((view.located, view.unlocated), (0, 1));
    assert!(
        view.clusters.is_empty(),
        "GPS in an excluded version must not locate the capture"
    );
}
#[test]
fn indexed_search_dates_gps_and_manual_device_alias_keep_raw_metadata() {
    let f = Fixture::new();
    let (_, items) = prepare(&f);
    assert_eq!(
        browse(
            &f.workspace,
            Filter {
                text: "irst".into(),
                ..Default::default()
            }
        )
        .len(),
        1
    );
    assert_eq!(
        browse(
            &f.workspace,
            Filter {
                text: "Campinas".into(),
                ..Default::default()
            }
        )
        .len(),
        2
    );
    assert_eq!(
        browse(
            &f.workspace,
            Filter {
                from: Some("2025-01-01".into()),
                through: Some("2025-12-31".into()),
                has_gps: true,
                ..Default::default()
            }
        )
        .len(),
        1
    );
    f.workspace
        .set_device_alias("fixture-code", "DJI nome manual")
        .unwrap();
    assert_eq!(
        browse(
            &f.workspace,
            Filter {
                text: "nome manual".into(),
                ..Default::default()
            }
        )
        .len(),
        2
    );
    assert_eq!(
        browse(&f.workspace, Filter::default())[0].camera.as_deref(),
        Some("DJI nome manual")
    );
    let conn = f.workspace.open().unwrap();
    let model: String = conn
        .query_row(
            "SELECT model FROM content_search WHERE content_id=?1",
            [items[0].id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(model, "fixture-code");
    assert!(f
        .workspace
        .library(LibraryRequest {
            after: 0,
            filter: Filter {
                from: Some("2026-99-99".into()),
                ..Default::default()
            },
            album_id: None
        })
        .is_err());
}
#[test]
fn hierarchical_tags_smart_collections_and_atomic_undo_work_together() {
    let f = Fixture::new();
    let (_, items) = prepare(&f);
    let a = f.workspace.capture(items[0].id, 0, 0).unwrap().id;
    let b = f.workspace.capture(items[1].id, 0, 0).unwrap().id;
    let parent = f.workspace.save_tag(None, None, "Animais").unwrap();
    let child = f
        .workspace
        .save_tag(None, Some(parent), "Pássaros")
        .unwrap();
    assert!(f
        .workspace
        .save_tag(Some(parent), Some(child), "Animais")
        .is_err());
    edit(&f.workspace, vec![a], "add_tag", Some(child), None);
    assert_eq!(
        browse(
            &f.workspace,
            Filter {
                tag_id: Some(parent),
                ..Default::default()
            }
        )
        .len(),
        1
    );
    let smart = f
        .workspace
        .save_album(
            "Pássaros",
            Some(Filter {
                tag_id: Some(parent),
                ..Default::default()
            }),
        )
        .unwrap();
    let query = |w: &Workspace| {
        w.library(LibraryRequest {
            after: 0,
            filter: Filter::default(),
            album_id: Some(smart.clone()),
        })
        .unwrap()
        .items
        .len()
    };
    assert_eq!(query(&f.workspace), 1);
    let revision = edit(&f.workspace, vec![b], "add_tag", Some(child), None);
    assert_eq!(query(&f.workspace), 2);
    f.workspace.undo_review(items[1].id, revision).unwrap();
    assert_eq!(query(&f.workspace), 1);
    let manual = f.workspace.save_album("Viagem", None).unwrap();
    edit(
        &f.workspace,
        vec![a, b],
        "add_album",
        None,
        Some(manual.clone()),
    );
    assert_eq!(
        f.workspace
            .library(LibraryRequest {
                after: 0,
                filter: Filter::default(),
                album_id: Some(manual)
            })
            .unwrap()
            .items
            .len(),
        2
    );
}
#[test]
fn favorites_and_tags_follow_merge_and_split_without_invalidating_copy_choices() {
    let f = Fixture::new();
    let (source, items) = prepare(&f);
    let a = f.workspace.capture(items[0].id, 0, 0).unwrap().id;
    let b = f.workspace.capture(items[1].id, 0, 0).unwrap().id;
    let tag = f.workspace.save_tag(None, None, "Paisagem").unwrap();
    edit(&f.workspace, vec![b], "add_tag", Some(tag), None);
    edit(&f.workspace, vec![a], "favorite", None, None);
    let plan = f.workspace.create_plan(Some(&source)).unwrap();
    f.workspace.execute_plan(&plan);
    edit(&f.workspace, vec![a], "unfavorite", None, None);
    f.workspace.start_plan(&plan, true).unwrap();
    f.workspace.execute_plan(&plan);
    assert_eq!(
        f.workspace.plans(Some(&source)).unwrap()[0].state,
        "completed"
    );
    relate(&f.workspace, items[0].id, items[1].id, "linked");
    let detail = f.workspace.library_detail(a).unwrap();
    assert_eq!(detail.item.tags, vec![tag]);
    let rev = f
        .workspace
        .organize(groups::OrganizationChange {
            expected_revision: detail.revision,
            content_id: items[1].id,
            action: "split".into(),
            capture_ids: vec![],
        })
        .unwrap();
    assert_eq!(
        browse(
            &f.workspace,
            Filter {
                tag_id: Some(tag),
                ..Default::default()
            }
        )
        .len(),
        2
    );
    f.workspace.undo_review(items[0].id, rev).unwrap();
    assert_eq!(
        browse(
            &f.workspace,
            Filter {
                tag_id: Some(tag),
                ..Default::default()
            }
        )
        .len(),
        1
    );
}
#[test]
fn reused_source_path_keeps_the_original_filename_searchable_in_the_archive() {
    let f = Fixture::new();
    let (source, items) = prepare(&f);
    let root = PathBuf::from(&f.workspace.sources().unwrap()[0].path);
    fs::write(root.join("first.jpg"), b"new capture on reused card").unwrap();
    f.scan(&source);
    let found = browse(
        &f.workspace,
        Filter {
            text: "first.jpg".into(),
            ..Default::default()
        },
    );
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].preferred.id, items[0].id);
    assert_eq!(found[0].preferred.filename, "first.jpg");
}
#[test]
fn v5_migration_keeps_media_and_builds_search_without_modifying_decisions() {
    let f = Fixture::new();
    let (_, items) = prepare(&f);
    let clock = f.workspace.library_options().unwrap().revision;
    let conn = f.workspace.open().unwrap();
    conn.execute_batch(DROP_LIBRARY).unwrap();
    conn.execute_batch("PRAGMA user_version=5").unwrap();
    f.workspace.status().unwrap();
    assert_eq!(f.scalar("PRAGMA user_version"), i64::from(SCHEMA_VERSION));
    assert_eq!(f.workspace.library_options().unwrap().revision, clock);
    assert_eq!(
        browse(
            &f.workspace,
            Filter {
                text: "Campinas".into(),
                ..Default::default()
            }
        )
        .len(),
        2
    );
    assert_eq!(
        f.workspace.review(items[0].id, 0, None).unwrap().decision,
        "preserve"
    );
}

#[path = "version_organization_tests.rs"]
mod version_organization_cases;
