use super::*;
#[path = "adoption_tests.rs"]
mod adoption_cases;
#[path = "archive_tests.rs"]
mod archive_cases;
#[path = "backup_tests.rs"]
mod backup_cases;
#[path = "backup_service_tests.rs"]
mod backup_service_cases;
#[path = "burst_evidence_tests.rs"]
mod burst_evidence_cases;
#[path = "continuation_tests.rs"]
mod continuation_cases;
#[path = "curation_queue_tests.rs"]
mod curation_queue_cases;
#[path = "drive_transfer_tests.rs"]
mod drive_cases;
#[path = "library_tests.rs"]
mod library_cases;
#[path = "maintenance_tests.rs"]
mod maintenance_cases;
#[path = "version_proposals_tests.rs"]
mod version_proposals_cases;
#[path = "video_job_tests.rs"]
mod video_job_cases;
const DROP_LIBRARY: &str="DROP TABLE version_tags;DROP TABLE version_albums;DROP TRIGGER burst_metadata_update;DROP TABLE burst_signals;DROP TABLE burst_rejections;DROP TABLE video_job_items;DROP TABLE video_jobs;DROP TABLE video_profiles;DROP TABLE catalog_backup_files;DROP TABLE catalog_backup_runs;DROP TABLE catalog_backup_settings;DROP TABLE visual_crop_hashes;DROP TABLE visual_pair_evidence;DROP TRIGGER retirement_members;DROP TRIGGER retirement_metadata;DROP TRIGGER retirement_insert;DROP TRIGGER retirement_update;DROP TRIGGER retirement_delete;DROP TABLE version_retirements;ALTER TABLE cleanup_entries DROP COLUMN replacement_id;ALTER TABLE cleanup_entries DROP COLUMN approval_id;DROP TABLE task_notice_attempts;DROP TABLE task_notices;DROP TABLE integrity_items;DROP TABLE integrity_runs;DROP TABLE integrity_receipts;DROP TABLE maintenance_settings;DROP INDEX idx_recovery_completed;DROP TABLE adoption_items;DROP TABLE adoption_runs;DROP TABLE metadata_history;DROP TABLE metadata_overrides;DROP TABLE metadata_bases;DROP TABLE takeout_sidecars;DROP TABLE discovery_tasks;DROP TABLE discovery_runs;DROP TABLE cleanup_proofs;DROP TABLE cleanup_entries;DROP TABLE cleanup_runs;DROP TABLE recovery_items; DROP TABLE recovery_runs; DROP TABLE drive_run_items; DROP TABLE drive_runs; DROP TABLE drive_files; DROP TABLE drive_folders; DROP TRIGGER new_content_search; DROP TRIGGER source_name_insert; DROP TRIGGER source_name_update; DROP TRIGGER source_search_insert; DROP TRIGGER source_search_update; DROP TRIGGER source_search_delete; DROP TRIGGER content_name_update; DROP TRIGGER media_search_insert; DROP TRIGGER media_search_update; DROP TRIGGER content_search_insert; DROP TRIGGER content_search_update; DROP TRIGGER content_search_delete; DROP TABLE source_fts; DROP TABLE content_fts; DROP TABLE content_search; DROP TABLE library_capture_tags; DROP TABLE library_favorites; DROP TABLE library_album_captures; DROP TABLE library_albums; DROP TABLE library_tags; DROP TABLE device_aliases; DROP TRIGGER archive_preservation_insert; DROP TRIGGER archive_preservation_update; DROP TRIGGER archive_preservation_delete; DROP TRIGGER archive_area_update; DROP TABLE archive_generation; ALTER TABLE contents DROP COLUMN original_name;";
#[path = "groups_tests.rs"]
mod group_cases;
const DROP_ARCHIVE: &str="DROP TABLE archive_plan_items; DROP TABLE archive_plans; DROP TABLE archive_files; DROP TABLE archive_volumes; ALTER TABLE source_roots DROP COLUMN area;";

const DROP_GROUPS:&str="DROP TRIGGER new_content_capture; DROP TABLE media_signals; DROP TABLE review_event_members; DROP TABLE review_snapshots; DROP TABLE burst_members; DROP TABLE burst_groups; DROP TABLE capture_members; DROP TABLE capture_groups;";
const DROP_REVIEW: &str = "DROP TABLE review_visual_bands; DROP TABLE review_visual; DROP TABLE review_events; DROP TABLE review_relations; DROP TABLE preservation; DROP TABLE review_clock;";

fn choose(w: &Workspace, id: i64, value: &str) -> i64 {
    w.change_review(review::Change {
        expected_revision: w.review(id, 0, None).unwrap().revision,
        content_id: id,
        decision: Some(value.into()),
        other_id: None,
        relation: None,
    })
    .unwrap()
}

#[test]
fn shutdown_cancels_work_and_login_and_rejects_new_jobs_without_erasing_history() {
    let f = Fixture::new();
    let (source, _) = f.source("card", &[("one.jpg", b"one")]);
    let id = f.workspace.prepare_run(&source, None).unwrap();
    assert!(f.workspace.has_work());
    let auth_cancel = CancellationToken::default();
    f.workspace.drive_auth.lock().unwrap().attempt = Some(drive_auth::Attempt {
        id: "pending-login".into(),
        cancel: auth_cancel.clone(),
    });
    f.workspace.request_stop();
    assert!(auth_cancel.is_cancelled());
    f.workspace.execute(&id);
    assert!(!f.workspace.has_work());
    assert_eq!(
        f.workspace.sources().unwrap()[0]
            .run
            .as_ref()
            .unwrap()
            .state,
        "paused"
    );
    assert!(f
        .workspace
        .prepare_run(&source, None)
        .unwrap_err()
        .contains("encerrando"));
    assert!(f
        .workspace
        .create_plan(Some(&source))
        .unwrap_err()
        .contains("encerrando"));
    assert!(f
        .workspace
        .create_drive_run(Some(&source))
        .unwrap_err()
        .contains("encerrando"));
    assert!(f
        .workspace
        .create_recovery(f.root.to_str().unwrap(), drive_recovery::Filter::default())
        .unwrap_err()
        .contains("encerrando"));
    assert!(f
        .workspace
        .begin_drive_login()
        .err()
        .unwrap()
        .contains("encerrando"));
    assert_eq!(f.scalar("SELECT COUNT(*) FROM inventory_runs"), 1);
}
fn relate(w: &Workspace, a: i64, b: i64, value: &str) -> i64 {
    w.change_review(review::Change {
        expected_revision: w.review(a, 0, None).unwrap().revision,
        content_id: a,
        decision: None,
        other_id: Some(b),
        relation: Some(value.into()),
    })
    .unwrap()
}
fn review_content(f: &Fixture, value: &str) -> i64 {
    let conn = f.workspace.open().unwrap();
    conn.execute(
        "INSERT INTO contents(sha256,bytes,first_seen_at)VALUES(?1,10,'now')",
        [value],
    )
    .unwrap();
    conn.last_insert_rowid()
}

#[test]
fn review_decisions_are_global_by_bytes_persistent_and_revision_checked() {
    let f = Fixture::new();
    let (a, _) = f.source("a", &[("original.jpg", b"same")]);
    let (b, _) = f.source("b", &[("renamed.jpg", b"same"), ("other.jpg", b"other")]);
    f.scan(&a);
    f.scan(&b);
    let id = f.workspace.contents(Some(&a), 0, false).unwrap().items[0].id;
    assert_eq!(f.workspace.review(id, 0, None).unwrap().decision, "pending");
    let revision = choose(&f.workspace, id, "exclude");
    f.scan(&a);
    assert_eq!(
        f.workspace
            .contents(Some(&b), 0, false)
            .unwrap()
            .items
            .iter()
            .find(|c| c.id == id)
            .unwrap()
            .copies,
        2
    );
    assert_eq!(f.workspace.review(id, 0, None).unwrap().decision, "exclude");
    assert!(f
        .workspace
        .change_review(review::Change {
            expected_revision: 0,
            content_id: id,
            decision: Some("preserve".into()),
            other_id: None,
            relation: None
        })
        .is_err());
    assert_eq!(f.scalar("SELECT COUNT(*) FROM review_events"), 1);
    assert!(f
        .workspace
        .change_review(review::Change {
            expected_revision: revision,
            content_id: id,
            decision: Some("delete".into()),
            other_id: None,
            relation: None
        })
        .is_err());
    let other = f
        .workspace
        .contents(None, 0, false)
        .unwrap()
        .items
        .into_iter()
        .find(|c| c.id != id)
        .unwrap()
        .id;
    assert_eq!(
        f.workspace.review(other, 0, None).unwrap().decision,
        "pending"
    );
    let profile = f.root.join("profile");
    drop(f.workspace);
    let reopened = Workspace::new(&profile);
    assert_eq!(reopened.review(id, 0, None).unwrap().decision, "exclude");
    assert_eq!(
        reopened.review_history(id, 0).unwrap().items[0]
            .new_value
            .as_deref(),
        Some("exclude")
    );
}

#[test]
fn explicit_relations_never_merge_bytes_or_override_separations_transitively() {
    let f = Fixture::new();
    let a = review_content(&f, "a");
    let b = review_content(&f, "b");
    let c = review_content(&f, "c");
    choose(&f.workspace, a, "preserve");
    choose(&f.workspace, b, "exclude");
    relate(&f.workspace, a, b, "separate");
    let rev = relate(&f.workspace, a, c, "linked");
    assert!(f
        .workspace
        .change_review(review::Change {
            expected_revision: rev,
            content_id: b,
            decision: None,
            other_id: Some(c),
            relation: Some("linked".into())
        })
        .unwrap_err()
        .starts_with("GROUP_CONFLICT:"));
    let review = f.workspace.review(a, 0, Some(b)).unwrap();
    assert_eq!(review.comparison_relation.as_deref(), Some("separate"));
    assert_eq!(review.related.items.len(), 2);
    assert_eq!(f.workspace.review(b, 0, None).unwrap().decision, "exclude");
    assert_eq!(f.scalar("SELECT COUNT(*) FROM contents"), 3);
    assert!(
        f.workspace.undo_review(b, rev).is_err(),
        "don't undo an unrelated selection"
    );
    let undo = f.workspace.undo_review(c, rev).unwrap();
    assert!(undo > rev);
    assert!(f
        .workspace
        .review(a, 0, Some(c))
        .unwrap()
        .comparison_relation
        .is_none());
    assert!(f.workspace.undo_review(c, rev).is_err());
    assert!(f.workspace.undo_review(c, undo).is_err());
    let rev = choose(&f.workspace, b, "preserve");
    f.workspace.undo_review(b, rev).unwrap();
    assert_eq!(f.workspace.review(b, 0, None).unwrap().decision, "exclude");
    relate(&f.workspace, a, b, "unreviewed");
    assert!(f
        .workspace
        .review(a, 0, Some(b))
        .unwrap()
        .comparison_relation
        .is_none());
    assert_eq!(
        f.workspace.review_history(b, 0).unwrap().items[0]
            .old_value
            .as_deref(),
        Some("separate")
    );
}

#[test]
fn visual_candidates_are_indexed_bounded_and_distinct_from_proof() {
    let f = Fixture::new();
    let a = review_content(&f, "a");
    f.workspace.store_visual(a, 0).unwrap();
    // Seven differences spread across seven bytes must not be lost by banding.
    let b = review_content(&f, "b");
    f.workspace.store_visual(b, 0x0101_0101_0101_0100).unwrap();
    let c = review_content(&f, "c");
    f.workspace.store_visual(c, 0xFFFF).unwrap();
    let r = f.workspace.review(a, 0, None).unwrap();
    assert_eq!(r.related.items.len(), 1);
    assert_eq!(r.related.items[0].content.id, b);
    assert_eq!(r.related.items[0].distance, Some(7));
    assert_eq!(r.related.items[0].decision, "pending");
    assert!(r.related.items[0].relation.is_none());
    relate(&f.workspace, a, c, "linked");
    assert_eq!(
        f.workspace.review(a, 0, None).unwrap().related.items.len(),
        2
    );
    // An explicit link can coexist with distant hashes. It must not be
    // described as a visual match just because both hashes are available.
    let distant = review_content(&f, "distant");
    f.workspace.store_visual(distant, u64::MAX).unwrap();
    relate(&f.workspace, a, distant, "linked");
    let linked = f
        .workspace
        .review(a, 0, None)
        .unwrap()
        .related
        .items
        .into_iter()
        .find(|r| r.content.id == distant)
        .unwrap();
    assert_eq!(linked.distance, Some(64));
    assert!(!linked
        .reasons
        .iter()
        .any(|r| r.contains("visualmente próximas")));
    for i in 0..105 {
        let id = review_content(&f, &format!("extra{i}"));
        f.workspace.store_visual(id, 0).unwrap();
    }
    let first = f.workspace.review(a, 0, None).unwrap();
    assert_eq!(first.related.items.len(), 50);
    let second = f
        .workspace
        .review(a, first.related.next.unwrap(), None)
        .unwrap();
    assert_eq!(second.related.items.len(), 50);
    assert!(second
        .related
        .items
        .iter()
        .all(|r| r.content.id > first.related.next.unwrap()));
    let conn = f.workspace.open().unwrap();
    let plan=conn.query_row("EXPLAIN QUERY PLAN SELECT content_id FROM review_visual_bands WHERE band=1 AND value=0",[],|r|r.get::<_,String>(3)).unwrap();
    assert!(plan.contains("INDEX"));
}

#[test]
fn review_history_is_bounded_and_undo_preserves_previous_absence() {
    let f = Fixture::new();
    let id = review_content(&f, "a");
    let rev = choose(&f.workspace, id, "preserve");
    f.workspace.undo_review(id, rev).unwrap();
    assert_eq!(f.workspace.review(id, 0, None).unwrap().decision, "pending");
    assert_eq!(f.scalar("SELECT COUNT(*) FROM preservation"), 0);
    for i in 0..105 {
        choose(
            &f.workspace,
            id,
            if i % 2 == 0 { "preserve" } else { "pending" },
        );
    }
    let first = f.workspace.review_history(id, 0).unwrap();
    assert_eq!(first.items.len(), 50);
    let second = f.workspace.review_history(id, first.next.unwrap()).unwrap();
    assert_eq!(second.items.len(), 50);
    assert!(second.items[0].id < first.items.last().unwrap().id);
}

#[test]
fn v2_review_migration_preserves_existing_media_and_rolls_back_on_conflict() {
    let f = Fixture::new();
    let id = review_content(&f, "a");
    let conn = f.workspace.open().unwrap();
    conn.execute(
        "INSERT INTO content_media VALUES(?1,1,'photo','decoded','ready','{}','now')",
        [id],
    )
    .unwrap();
    conn.execute_batch(DROP_LIBRARY).unwrap();
    conn.execute_batch(DROP_ARCHIVE).unwrap();
    conn.execute_batch(DROP_GROUPS).unwrap();
    conn.execute_batch(DROP_REVIEW).unwrap();
    conn.execute_batch("PRAGMA user_version=2").unwrap();
    let before = f.workspace.status().unwrap().unwrap().id;
    assert_eq!(f.scalar("PRAGMA user_version"), i64::from(SCHEMA_VERSION));
    assert_eq!(f.scalar("SELECT COUNT(*) FROM content_media"), 1);
    assert_eq!(f.workspace.review(id, 0, None).unwrap().decision, "pending");
    conn.execute_batch(DROP_LIBRARY).unwrap();
    conn.execute_batch(DROP_ARCHIVE).unwrap();
    conn.execute_batch(DROP_GROUPS).unwrap();
    conn.execute_batch(DROP_REVIEW).unwrap();
    conn.execute_batch("CREATE TABLE preservation(broken TEXT);PRAGMA user_version=2")
        .unwrap();
    assert!(f.workspace.status().is_err());
    assert_eq!(
        conn.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        2
    );
    assert_eq!(
        conn.query_row("SELECT id FROM catalog_identity", [], |r| r
            .get::<_, String>(0))
            .unwrap(),
        before
    );
    assert_eq!(
        conn.query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE name='review_clock'",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        0
    );
}

struct Fixture {
    root: PathBuf,
    workspace: Workspace,
}
impl Fixture {
    fn new() -> Self {
        let root = std::env::temp_dir().join(format!("lumina-global-{}", Uuid::new_v4()));
        fs::create_dir_all(&root).unwrap();
        let workspace = Workspace::new(&root.join("profile"));
        workspace.create().unwrap();
        Self { root, workspace }
    }
    fn source(&self, name: &str, files: &[(&str, &[u8])]) -> (String, PathBuf) {
        let path = self.root.join(name);
        fs::create_dir_all(&path).unwrap();
        for (name, bytes) in files {
            fs::write(path.join(name), bytes).unwrap();
        }
        let id = self
            .workspace
            .register_source(path.to_str().unwrap(), name)
            .unwrap();
        (id, path)
    }
    fn scan(&self, source: &str) -> String {
        let id = self.workspace.prepare_run(source, None).unwrap();
        self.workspace.execute(&id);
        id
    }
    fn scalar(&self, sql: &str) -> i64 {
        self.workspace
            .open()
            .unwrap()
            .query_row(sql, [], |r| r.get(0))
            .unwrap()
    }
}

// These are byte-identity fixtures, not declarations of healthy JPEGs.
#[test]
fn global_identity_exists_before_any_central_copy_and_survives_reimport() {
    let f = Fixture::new();
    let (a, a_path) = f.source(
        "card",
        &[("same.jpg", b"original"), ("ignore.txt", b"ignored")],
    );
    let (b, b_path) = f.source(
        "disk",
        &[("renamed.jpeg", b"original"), ("same.jpg", b"different")],
    );
    f.scan(&a);
    f.scan(&b);
    f.scan(&a);
    let status = f.workspace.status().unwrap().unwrap();
    assert_eq!(
        (
            status.sources,
            status.contents,
            status.occurrences,
            status.duplicate_groups,
            status.additional_copies
        ),
        (2, 2, 3, 1, 1)
    );
    let groups = f.workspace.contents(Some(&a), 0, true).unwrap();
    assert_eq!(groups.items.len(), 1);
    assert_eq!(groups.items[0].copies, 2);
    assert_eq!(
        f.workspace
            .occurrences(groups.items[0].id, 0)
            .unwrap()
            .items
            .len(),
        2
    );
    assert_eq!(fs::read(a_path.join("same.jpg")).unwrap(), b"original");
    assert_eq!(fs::read(b_path.join("same.jpg")).unwrap(), b"different");
    assert_eq!(fs::read_dir(a_path).unwrap().count(), 2);
    assert_eq!(f.scalar("SELECT COUNT(*) FROM source_files"), 3);
    assert_eq!(f.scalar("SELECT SUM(excluded) FROM inventory_runs"), 2);
    assert!(!f.root.join("master").exists());
}

#[test]
fn reused_path_keeps_observation_history_and_incomplete_scan_never_confirms_absence() {
    let f = Fixture::new();
    let (source, path) = f.source("card", &[("photo.jpg", b"old"), ("other.jpg", b"keep")]);
    f.scan(&source);
    fs::write(path.join("photo.jpg"), b"new").unwrap();
    f.scan(&source);
    assert_eq!(f.scalar("SELECT COUNT(*) FROM contents"), 3);
    assert_eq!(f.scalar("SELECT COUNT(*) FROM source_files"), 2);
    assert_eq!(
        f.scalar(
            "SELECT COUNT(DISTINCT content_id) FROM file_observations WHERE path LIKE '%photo.jpg'"
        ),
        2
    );
    fs::remove_file(path.join("photo.jpg")).unwrap();
    let id = f.workspace.prepare_run(&source, None).unwrap();
    f.workspace.open().unwrap().execute("INSERT INTO inventory_tasks(run_id,path,kind,state)VALUES(?1,?2,'directory','pending')",params![id,path.join("inaccessible").to_string_lossy()]).unwrap();
    f.workspace.execute(&id);
    assert_eq!(
        read_run(&f.workspace.open().unwrap(), &id).unwrap().state,
        "incomplete"
    );
    assert_eq!(
        f.scalar("SELECT COUNT(*) FROM source_files WHERE state='missing'"),
        0
    );
    f.scan(&source);
    assert_eq!(
        f.scalar("SELECT COUNT(*) FROM source_files WHERE state='missing'"),
        1
    );
    assert_eq!(f.scalar("SELECT COUNT(*) FROM file_observations"), 6);
}

#[test]
fn overlap_and_duplicate_registration_do_not_inflate_locations() {
    let f = Fixture::new();
    let (id, path) = f.source("photos", &[("a.jpg", b"a")]);
    assert_eq!(
        f.workspace
            .register_source(path.to_str().unwrap(), "again")
            .unwrap(),
        id
    );
    fs::create_dir_all(path.join("nested")).unwrap();
    assert!(f
        .workspace
        .register_source(path.join("nested").to_str().unwrap(), "nested")
        .unwrap_err()
        .contains("já cadastrada"));
    assert!(f
        .workspace
        .register_source(f.root.to_str().unwrap(), "parent")
        .is_err());
    assert_eq!(f.workspace.status().unwrap().unwrap().sources, 1);
}

#[test]
fn ownership_and_startup_recovery_preserve_legacy_catalogs() {
    let f = Fixture::new();
    let profile = f.root.join("profile");
    let legacy = profile.join("Lumina/library.json");
    fs::write(&legacy, b"legacy configuration untouched").unwrap();
    let (source, _) = f.source("card", &[("a.jpg", b"a")]);
    let run = f.workspace.prepare_run(&source, None).unwrap();
    let other = Workspace::new(&profile);
    assert!(other.status().unwrap_err().contains("outra instância"));
    assert!(f.workspace.create().is_err());
    drop(other);
    drop(f.workspace);
    let reopened = Workspace::new(&profile);
    assert!(reopened.status().unwrap().is_some());
    assert_eq!(
        read_run(&reopened.open().unwrap(), &run).unwrap().state,
        "interrupted"
    );
    let resumed = reopened.prepare_run(&source, Some(&run)).unwrap();
    reopened.execute(&resumed);
    assert_eq!(
        read_run(&reopened.open().unwrap(), &run).unwrap().state,
        "completed"
    );
    assert_eq!(fs::read(legacy).unwrap(), b"legacy configuration untouched");
}

#[test]
fn pause_is_explicit_and_resume_rechecks_the_source() {
    let f = Fixture::new();
    let (source, path) = f.source("card", &[("a.jpg", b"a")]);
    let id = f.workspace.prepare_run(&source, None).unwrap();
    assert!(f.workspace.prepare_run(&source, None).is_err());
    f.workspace.pause(&id).unwrap();
    f.workspace.execute(&id);
    assert_eq!(
        read_run(&f.workspace.open().unwrap(), &id).unwrap().state,
        "paused"
    );
    let resumed = f.workspace.prepare_run(&source, Some(&id)).unwrap();
    f.workspace.execute(&resumed);
    // Simulate a paused attempt after it had already observed a file: reusing
    // the run ID must not hide removals on the next attempt.
    f.workspace
        .open()
        .unwrap()
        .execute(
            "UPDATE inventory_runs SET state='paused' WHERE id=?1",
            [&id],
        )
        .unwrap();
    fs::remove_file(path.join("a.jpg")).unwrap();
    let resumed = f.workspace.prepare_run(&source, Some(&id)).unwrap();
    f.workspace.execute(&resumed);
    assert_eq!(
        f.scalar("SELECT COUNT(*) FROM source_files WHERE state='missing'"),
        1
    );
    fs::rename(&path, f.root.join("disconnected")).unwrap();
    let count = f.scalar("SELECT COUNT(*) FROM inventory_runs");
    assert!(f.workspace.prepare_run(&source, None).is_err());
    assert_eq!(f.scalar("SELECT COUNT(*) FROM inventory_runs"), count);
}

#[test]
fn pages_are_bounded_and_essential_lookups_use_indexes() {
    let f = Fixture::new();
    let (source, path) = f.source("large", &[]);
    for i in 0..105 {
        fs::write(path.join(format!("{i}.jpg")), format!("content-{i}")).unwrap();
    }
    f.scan(&source);
    let first = f.workspace.contents(Some(&source), 0, false).unwrap();
    assert_eq!(first.items.len(), 50);
    let second = f
        .workspace
        .contents(Some(&source), first.next.unwrap(), false)
        .unwrap();
    assert_eq!(second.items.len(), 50);
    let third = f
        .workspace
        .contents(Some(&source), second.next.unwrap(), false)
        .unwrap();
    assert_eq!(third.items.len(), 5);
    assert!(third.next.is_none());
    let conn = f.workspace.open().unwrap();
    for sql in ["EXPLAIN QUERY PLAN SELECT id FROM contents WHERE sha256='x'", "EXPLAIN QUERY PLAN SELECT id FROM source_files WHERE source_id='x' AND relative_path='a'", "EXPLAIN QUERY PLAN SELECT id FROM inventory_tasks WHERE run_id='x' AND state='pending' AND kind='file' ORDER BY id LIMIT 1"] {
        let mut stmt = conn.prepare(sql).unwrap();
        let details = stmt.query_map([], |r|r.get::<_,String>(3)).unwrap().collect::<std::result::Result<Vec<_>,_>>().unwrap().join(" ");
        assert!(details.contains("INDEX"),"{details}");
    }
}

#[test]
fn unsupported_versions_and_orphan_databases_are_never_reinitialized() {
    let f = Fixture::new();
    let db = f.workspace.database();
    f.workspace
        .open()
        .unwrap()
        .pragma_update(None, "user_version", 999)
        .unwrap();
    assert!(f.workspace.status().is_err());
    assert!(f.workspace.create().is_err());
    assert_eq!(
        Connection::open(db)
            .unwrap()
            .query_row("PRAGMA user_version", [], |r| r.get::<_, u32>(0))
            .unwrap(),
        999
    );
    fs::remove_file(f.workspace.root.join("catalog.json")).unwrap();
    assert!(f
        .workspace
        .status()
        .unwrap_err()
        .contains("sem configuração"));
    assert!(f.workspace.create().is_err());
}

#[test]
fn v1_catalog_migrates_without_losing_content_and_failed_migration_rolls_back() {
    let f = Fixture::new();
    let (source, _) = f.source("photos", &[("a.jpg", b"same bytes")]);
    f.scan(&source);
    let id = f.workspace.status().unwrap().unwrap().id;
    let conn = f.workspace.open().unwrap();
    conn.execute_batch(DROP_LIBRARY).unwrap();
    conn.execute_batch(DROP_ARCHIVE).unwrap();
    conn.execute_batch(DROP_GROUPS).unwrap();
    conn.execute_batch(DROP_REVIEW).unwrap();
    conn.execute_batch("DROP TABLE content_media; PRAGMA user_version=1;")
        .unwrap();
    drop(conn);
    let status = f.workspace.status().unwrap().unwrap();
    assert_eq!(status.id, id);
    assert_eq!(status.contents, 1);
    assert_eq!(f.scalar("PRAGMA user_version"), i64::from(SCHEMA_VERSION));
    assert_eq!(f.scalar("SELECT COUNT(*) FROM file_observations"), 1);
    let conn = f.workspace.open().unwrap();
    conn.execute_batch(
        "DROP TABLE content_media; CREATE TABLE content_media(broken TEXT); PRAGMA user_version=1;",
    )
    .unwrap();
    assert!(f.workspace.status().is_err());
    assert_eq!(
        conn.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        1
    );
}
