use super::super::super::cleanup;
use super::*;

fn uploaded() -> (Fixture, String, i64, Server, Http) {
    let (f, source, content) = seed(b"protected original bytes");
    let server = Server::new();
    let http = Http::for_test(&server.url);
    let upload = prepare(&f, &source);
    f.workspace.start_drive_run(&upload, true).unwrap();
    work(&f, &upload, &http);
    assert_eq!(f.workspace.drive_runs().unwrap()[0].verified, 1);
    (f, source, content, server, http)
}
fn check(f: &Fixture, source: &str, http: &Http) -> cleanup::Report {
    let id = f.workspace.create_cleanup(source).unwrap();
    f.workspace
        .cleanup_work(&id, &CancellationToken::default(), http)
        .unwrap();
    *f.workspace.active.lock().unwrap() = None;
    f.workspace.cleanup_reports(source).unwrap().remove(0)
}
#[test]
fn exact_copies_get_individual_source_hashes_and_shared_primary_cloud_proof() {
    let (f, source, content, server, http) = uploaded();
    let original = f.root.join("card/photo.jpg");
    let before = fs::read(&original).unwrap();
    fs::copy(&original, f.root.join("card/renamed.jpg")).unwrap();
    f.scan(&source);
    let report = check(&f, &source, &http);
    assert_eq!(report.state, "completed");
    assert_eq!(report.eligible, 2);
    assert_eq!(report.eligible_bytes, (before.len() * 2) as i64);
    let entries = f.workspace.cleanup_entries(&report.id, 0).unwrap();
    assert_eq!(entries.items.len(), 2);
    assert!(entries
        .items
        .iter()
        .all(|e| e.state == "eligible" && e.primary_path.is_some() && e.remote_version.is_some()));
    assert_eq!(f.scalar("SELECT COUNT(*) FROM cleanup_proofs"), 1);
    assert_eq!(fs::read(original).unwrap(), before);
    assert_eq!(
        f.scalar(&format!(
            "SELECT COUNT(*) FROM drive_files WHERE content_id={content}"
        )),
        1
    );
    assert!(!server.state.lock().unwrap().files.is_empty());
    let destination = f.root.join("reports");
    fs::create_dir(&destination).unwrap();
    let exported = f
        .workspace
        .export_cleanup(&report.id, destination.to_str().unwrap())
        .unwrap();
    assert_eq!(exported.rows, 2);
    let folder = Path::new(&exported.path);
    assert!(folder.join("LEIA-ME.txt").is_file());
    let csv = fs::read_to_string(folder.join("roteiro.csv")).unwrap();
    assert!(csv.contains("Conferido para exclusão manual"));
    let lines = fs::read_to_string(folder.join("roteiro.ndjson")).unwrap();
    assert_eq!(lines.lines().count(), 3);
    assert!(f
        .workspace
        .export_cleanup(&report.id, f.root.join("card").to_str().unwrap())
        .is_err());
}
#[test]
fn no_account_no_primary_and_unverified_cloud_never_release_source() {
    let (f, source, content, _server, http) = uploaded();
    f.workspace
        .open()
        .unwrap()
        .execute("UPDATE drive_files SET verified_at=NULL", [])
        .unwrap();
    let report = check(&f, &source, &http);
    assert_eq!(report.eligible, 0);
    assert_eq!(report.cloud_pending, 1);
    f.workspace.disconnect_drive().unwrap();
    let report = check(&f, &source, &http);
    assert_eq!(report.cloud_pending, 1);
    assert_eq!(report.eligible, 0);
    let conn = f.workspace.open().unwrap();
    let path = super::super::super::archive::archive_media(&conn, content)
        .unwrap()
        .unwrap()
        .0;
    fs::write(path, b"damaged primary bytes").unwrap();
    let report = check(&f, &source, &http);
    assert_eq!(report.physical_pending, 1);
    assert_eq!(report.eligible, 0);
}
#[test]
fn source_changes_unknown_nonmedia_and_missing_paths_are_visible() {
    let (f, source, _, _server, http) = uploaded();
    fs::write(f.root.join("card/new.jpg"), b"new unknown").unwrap();
    fs::write(f.root.join("card/notes.txt"), b"not a media file").unwrap();
    fs::write(f.root.join("card/photo.jpg"), b"changed source").unwrap();
    let report = check(&f, &source, &http);
    assert_eq!(
        (
            report.eligible,
            report.changed,
            report.unknown,
            report.other
        ),
        (0, 1, 1, 1)
    );
    fs::remove_file(f.root.join("card/photo.jpg")).unwrap();
    let report = check(&f, &source, &http);
    assert_eq!(report.missing, 1);
    assert_eq!(report.eligible, 0);
}
#[test]
fn readback_pagination_and_account_volume_checks_keep_evidence_bounded() {
    let (f, source, _, server, http) = uploaded();
    let remote = f
        .workspace
        .open()
        .unwrap()
        .query_row("SELECT remote_id FROM drive_files", [], |r| {
            r.get::<_, String>(0)
        })
        .unwrap();
    server
        .state
        .lock()
        .unwrap()
        .files
        .get_mut(&remote)
        .unwrap()
        .as_object_mut()
        .unwrap()
        .remove("sha256Checksum");
    for n in 0..54 {
        fs::copy(
            f.root.join("card/photo.jpg"),
            f.root.join(format!("card/copy-{n}.jpg")),
        )
        .unwrap();
    }
    f.scan(&source);
    let report = check(&f, &source, &http);
    assert_eq!(report.eligible, 55);
    assert_eq!(server.state.lock().unwrap().media_reads, 1);
    assert_eq!(f.scalar("SELECT COUNT(*) FROM cleanup_proofs"), 1);
    let first = f.workspace.cleanup_entries(&report.id, 0).unwrap();
    assert_eq!(first.items.len(), 50);
    let second = f
        .workspace
        .cleanup_entries(&report.id, first.next.unwrap())
        .unwrap();
    assert_eq!(second.items.len(), 5);
    assert!(second.next.is_none());
    let conn = f.workspace.open().unwrap();
    for sql in ["EXPLAIN QUERY PLAN SELECT id,path,kind FROM cleanup_entries WHERE run_id=?1 AND state='pending' ORDER BY kind DESC,id DESC LIMIT 1","EXPLAIN QUERY PLAN SELECT id,path FROM cleanup_entries WHERE run_id=?1 AND id>0 AND kind<>'directory' ORDER BY id LIMIT 51"] {
        let plan=conn.prepare(sql).unwrap().query_map([&report.id],|r|r.get::<_,String>(3)).unwrap().collect::<std::result::Result<Vec<_>,_>>().unwrap().join(" ");
        assert!(plan.contains("idx_cleanup_"),"{plan}");assert!(!plan.contains("TEMP B-TREE"),"{plan}");
    }
    let mut session = f
        .workspace
        .read_drive_secret::<Session>("drive-session.dpapi")
        .unwrap()
        .unwrap();
    session.account.id = "other-account".into();
    f.workspace
        .write_drive_secret("drive-session.dpapi", &session)
        .unwrap();
    assert_eq!(f.workspace.cleanup_reports(&source).unwrap()[0].eligible, 0);
    connect(&f);
    f.workspace
        .open()
        .unwrap()
        .execute(
            "UPDATE source_roots SET volume_id='wrong-volume' WHERE id=?1",
            [&source],
        )
        .unwrap();
    assert_eq!(f.workspace.cleanup_reports(&source).unwrap()[0].eligible, 0);
    assert!(f.workspace.create_cleanup(&source).is_err());
}
#[test]
fn modified_remote_or_version_is_not_a_protection_proof() {
    let (f, source, _, server, http) = uploaded();
    let remote = f
        .workspace
        .open()
        .unwrap()
        .query_row("SELECT remote_id FROM drive_files", [], |r| {
            r.get::<_, String>(0)
        })
        .unwrap();
    let checksum = server.state.lock().unwrap().files[&remote]["sha256Checksum"].clone();
    server.state.lock().unwrap().files.get_mut(&remote).unwrap()["sha256Checksum"] =
        "0".repeat(64).into();
    let report = check(&f, &source, &http);
    assert_eq!(report.cloud_pending, 1);
    assert_eq!(report.eligible, 0);
    {
        let mut state = server.state.lock().unwrap();
        state.files.get_mut(&remote).unwrap()["sha256Checksum"] = checksum;
        state.files.get_mut(&remote).unwrap()["version"] = "1".into();
        state.gets = 0;
        state.change_version = true;
    }
    let report = check(&f, &source, &http);
    assert_eq!(report.cloud_pending, 1);
    assert_eq!(report.eligible, 0);
}
#[test]
fn pending_and_not_included_are_not_protected_and_other_files_continue() {
    let (f, source, _, _server, http) = uploaded();
    fs::write(f.root.join("card/pending.jpg"), b"pending").unwrap();
    fs::write(f.root.join("card/excluded.jpg"), b"excluded").unwrap();
    f.scan(&source);
    let excluded = f
        .workspace
        .contents(Some(&source), 0, false)
        .unwrap()
        .items
        .into_iter()
        .find(|c| c.filename == "excluded.jpg")
        .unwrap();
    choose(&f.workspace, excluded.id, "exclude");
    let report = check(&f, &source, &http);
    assert_eq!(
        (
            report.eligible,
            report.decision_pending,
            report.not_included
        ),
        (1, 1, 1)
    );
}
#[test]
fn interrupted_checks_hide_earlier_proofs_and_resume_rechecks_everything() {
    let (f, source, _, _server, http) = uploaded();
    let report = check(&f, &source, &http);
    f.workspace
        .open()
        .unwrap()
        .execute(
            "UPDATE cleanup_runs SET state='interrupted' WHERE id=?1",
            [&report.id],
        )
        .unwrap();
    assert_eq!(f.workspace.cleanup_reports(&source).unwrap()[0].eligible, 0);
    assert_eq!(
        f.workspace.cleanup_entries(&report.id, 0).unwrap().items[0].state,
        "awaiting_completion"
    );
    let out = f.root.join("reports");
    fs::create_dir(&out).unwrap();
    assert!(f
        .workspace
        .export_cleanup(&report.id, out.to_str().unwrap())
        .is_err());
    f.workspace.resume_cleanup(&report.id).unwrap();
    assert_eq!(f.scalar("SELECT COUNT(*) FROM cleanup_proofs"), 0);
    let cancelled = CancellationToken::default();
    cancelled.cancel();
    f.workspace
        .cleanup_work(&report.id, &cancelled, &http)
        .unwrap();
    *f.workspace.active.lock().unwrap() = None;
    assert_eq!(
        f.workspace.cleanup_reports(&source).unwrap()[0].state,
        "paused"
    );
    f.workspace.resume_cleanup(&report.id).unwrap();
    f.workspace
        .cleanup_work(&report.id, &CancellationToken::default(), &http)
        .unwrap();
    *f.workspace.active.lock().unwrap() = None;
    assert_eq!(f.workspace.cleanup_reports(&source).unwrap()[0].eligible, 1);
}
#[test]
fn review_inventory_and_source_changes_invalidate_export() {
    let (f, source, content, _server, http) = uploaded();
    let report = check(&f, &source, &http);
    let out = f.root.join("reports");
    fs::create_dir(&out).unwrap();
    choose(&f.workspace, content, "pending");
    let stale = f.workspace.cleanup_reports(&source).unwrap().remove(0);
    assert!(stale.stale);
    assert_eq!(stale.eligible, 0);
    assert!(f
        .workspace
        .export_cleanup(&report.id, out.to_str().unwrap())
        .is_err());
    choose(&f.workspace, content, "preserve");
    let report = check(&f, &source, &http);
    f.scan(&source);
    assert!(f
        .workspace
        .export_cleanup(&report.id, out.to_str().unwrap())
        .is_err());
    let report = check(&f, &source, &http);
    fs::write(f.root.join("card/photo.jpg"), b"changed after check").unwrap();
    assert!(f
        .workspace
        .export_cleanup(&report.id, out.to_str().unwrap())
        .is_err());
    assert_eq!(f.workspace.cleanup_reports(&source).unwrap()[0].eligible, 0);
}
#[test]
fn schema_eight_migration_preserves_catalog_and_rolls_back_on_conflict() {
    let f = Fixture::new();
    let (source, _) = f.source("card", &[("one.jpg", b"one")]);
    f.scan(&source);
    let conn = f.workspace.open().unwrap();
    conn.execute_batch("DROP TABLE version_tags;DROP TABLE version_albums;DROP TRIGGER burst_metadata_update;DROP TABLE burst_signals;DROP TABLE burst_rejections;DROP TABLE video_job_items;DROP TABLE video_jobs;DROP TABLE video_profiles;DROP TABLE catalog_backup_files;DROP TABLE catalog_backup_runs;DROP TABLE catalog_backup_settings;DROP TABLE visual_crop_hashes;DROP TABLE visual_pair_evidence;DROP TRIGGER retirement_members;DROP TRIGGER retirement_metadata;DROP TRIGGER retirement_insert;DROP TRIGGER retirement_update;DROP TRIGGER retirement_delete;DROP TABLE version_retirements;ALTER TABLE cleanup_entries DROP COLUMN replacement_id;ALTER TABLE cleanup_entries DROP COLUMN approval_id;DROP TABLE task_notice_attempts;DROP TABLE task_notices;DROP TABLE integrity_items;DROP TABLE integrity_runs;DROP TABLE integrity_receipts;DROP TABLE maintenance_settings;DROP INDEX idx_recovery_completed;DROP TABLE adoption_items;DROP TABLE adoption_runs;DROP TABLE metadata_history;DROP TABLE metadata_overrides;DROP TABLE metadata_bases;DROP TABLE takeout_sidecars;DROP TABLE discovery_tasks;DROP TABLE discovery_runs;DROP TABLE cleanup_proofs;DROP TABLE cleanup_entries;DROP TABLE cleanup_runs;PRAGMA user_version=8;").unwrap();
    drop(conn);
    assert_eq!(f.workspace.status().unwrap().unwrap().contents, 1);
    assert_eq!(f.scalar("PRAGMA user_version"), i64::from(SCHEMA_VERSION));
    let conn = f.workspace.open().unwrap();
    conn.execute_batch("DROP TABLE version_tags;DROP TABLE version_albums;DROP TRIGGER burst_metadata_update;DROP TABLE burst_signals;DROP TABLE burst_rejections;DROP TABLE video_job_items;DROP TABLE video_jobs;DROP TABLE video_profiles;DROP TABLE catalog_backup_files;DROP TABLE catalog_backup_runs;DROP TABLE catalog_backup_settings;DROP TABLE visual_crop_hashes;DROP TABLE visual_pair_evidence;DROP TRIGGER retirement_members;DROP TRIGGER retirement_metadata;DROP TRIGGER retirement_insert;DROP TRIGGER retirement_update;DROP TRIGGER retirement_delete;DROP TABLE version_retirements;ALTER TABLE cleanup_entries DROP COLUMN replacement_id;ALTER TABLE cleanup_entries DROP COLUMN approval_id;DROP TABLE task_notice_attempts;DROP TABLE task_notices;DROP TABLE integrity_items;DROP TABLE integrity_runs;DROP TABLE integrity_receipts;DROP TABLE maintenance_settings;DROP INDEX idx_recovery_completed;DROP TABLE adoption_items;DROP TABLE adoption_runs;DROP TABLE metadata_history;DROP TABLE metadata_overrides;DROP TABLE metadata_bases;DROP TABLE takeout_sidecars;DROP TABLE discovery_tasks;DROP TABLE discovery_runs;DROP TABLE cleanup_proofs;DROP TABLE cleanup_entries;DROP TABLE cleanup_runs;CREATE TABLE cleanup_entries(broken TEXT);PRAGMA user_version=8;").unwrap();
    drop(conn);
    assert!(f.workspace.status().is_err());
    let conn = Connection::open(f.workspace.database()).unwrap();
    assert_eq!(
        conn.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        8
    );
    assert_eq!(
        conn.query_row("SELECT COUNT(*) FROM contents", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        1
    );
}

fn approved_retirement() -> (Fixture, String, i64, i64, Server, Http, i64) {
    let (f, _source, preferred, server, http) = uploaded();
    let (source, _) = f.source(
        "reduced-card",
        &[("reduced.jpg", b"reduced original bytes")],
    );
    f.scan(&source);
    let previous = f.workspace.contents(Some(&source), 0, false).unwrap().items[0].id;
    for (id, w, h) in [(previous, 1000, 750), (preferred, 4000, 3000)] {
        let fields=[("width",serde_json::json!(w)),("height",serde_json::json!(h)),("capturedAt",serde_json::json!("2023-01-01T12:00:00Z"))].map(|(key,value)|serde_json::json!({"key":key,"label":key,"value":value,"source":"fixture","estimated":false}));
        let report = serde_json::json!({"version":1,"family":"photo","state":"decoded","validationTool":"fixture","validationDetail":"fixture","metadataState":"extracted","previewState":"unavailable","fields":fields,"tools":[],"warnings":[],"inspectedAt":"now","occurrenceId":0});
        f.workspace.open().unwrap().execute("UPDATE content_media SET family='photo',state='decoded',preview_state='unavailable',report_json=?2 WHERE content_id=?1",params![id,report.to_string()]).unwrap();
    }
    relate(&f.workspace, previous, preferred, "linked");
    choose(&f.workspace, previous, "preserve");
    let p = f.workspace.version_proposal(previous, preferred).unwrap();
    assert!(p.can_replace);
    let revision = f
        .workspace
        .replace_version(p.revision, previous, preferred, true)
        .unwrap();
    (f, source, previous, preferred, server, http, revision)
}
#[test]
fn approved_retirement_protects_substitute_without_claiming_identical_bytes_and_exports_evidence() {
    let (f, source, previous, preferred, _server, http, _) = approved_retirement();
    let report = check(&f, &source, &http);
    assert_eq!((report.eligible, report.retired_eligible), (0, 1));
    let entries = f.workspace.cleanup_entries(&report.id, 0).unwrap();
    let e = &entries.items[0];
    assert_eq!(e.state, "retired_eligible");
    assert_ne!(e.sha256, e.replacement_sha256);
    assert!(e.approval_id.is_some());
    assert_eq!(
        e.replacement_sha256.as_ref().unwrap(),
        &f.workspace
            .contents(None, 0, false)
            .unwrap()
            .items
            .iter()
            .find(|c| c.id == preferred)
            .unwrap()
            .sha256
    );
    assert_eq!(
        fs::read(f.root.join("reduced-card/reduced.jpg")).unwrap(),
        b"reduced original bytes"
    );
    let out = f.root.join("reports");
    fs::create_dir(&out).unwrap();
    let export = f
        .workspace
        .export_cleanup(&report.id, out.to_str().unwrap())
        .unwrap();
    let csv = fs::read_to_string(Path::new(&export.path).join("roteiro.csv")).unwrap();
    assert!(csv.contains("sha256_substituta"));
    assert!(csv.contains("substituta protegida"));
    choose(&f.workspace, previous, "preserve");
    assert!(f.workspace.cleanup_reports(&source).unwrap()[0].stale);
    assert!(
        super::super::super::retirements::get(&f.workspace.open().unwrap(), previous)
            .unwrap()
            .is_none()
    );
    let r = f.workspace.review(previous, 0, None).unwrap();
    f.workspace.undo_review(previous, r.revision).unwrap();
    assert!(
        super::super::super::retirements::get(&f.workspace.open().unwrap(), previous)
            .unwrap()
            .is_some()
    );
    assert_eq!(check(&f, &source, &http).retired_eligible, 1);
}
#[test]
fn missing_or_corrupt_substitute_protection_and_undo_never_release_retired_source() {
    let (f, source, previous, preferred, server, http, revision) = approved_retirement();
    let path = super::super::super::archive::archive_media(&f.workspace.open().unwrap(), preferred)
        .unwrap()
        .unwrap()
        .0;
    let good = fs::read(&path).unwrap();
    fs::write(&path, b"changed substitute").unwrap();
    let r = check(&f, &source, &http);
    assert_eq!((r.retired_eligible, r.physical_pending), (0, 1));
    fs::write(&path, good).unwrap();
    let remote: String = f
        .workspace
        .open()
        .unwrap()
        .query_row(
            "SELECT remote_id FROM drive_files WHERE content_id=?1",
            [preferred],
            |r| r.get(0),
        )
        .unwrap();
    let old = server.state.lock().unwrap().files[&remote]["sha256Checksum"].clone();
    server.state.lock().unwrap().files.get_mut(&remote).unwrap()["sha256Checksum"] =
        "0".repeat(64).into();
    let r = check(&f, &source, &http);
    assert_eq!((r.retired_eligible, r.cloud_pending), (0, 1));
    server.state.lock().unwrap().files.get_mut(&remote).unwrap()["sha256Checksum"] = old;
    f.workspace.undo_review(previous, revision).unwrap();
    let r = check(&f, &source, &http);
    assert_eq!(r.retired_eligible, 0);
    assert!(
        super::super::super::retirements::get(&f.workspace.open().unwrap(), previous)
            .unwrap()
            .is_none()
    );
}
#[test]
fn separated_captures_invalidate_retirement_reports_and_generic_exclusion_has_no_substitute() {
    let (f, source, previous, preferred, _server, http, _) = approved_retirement();
    let checked = check(&f, &source, &http);
    assert_eq!(checked.retired_eligible, 1);
    relate(&f.workspace, previous, preferred, "separate");
    let stale = f.workspace.cleanup_reports(&source).unwrap().remove(0);
    assert!(stale.stale);
    assert_eq!(stale.retired_eligible, 0);
    let report = check(&f, &source, &http);
    assert_eq!((report.retired_eligible, report.decision_pending), (0, 1));
    choose(&f.workspace, previous, "pending");
    choose(&f.workspace, previous, "exclude");
    let report = check(&f, &source, &http);
    assert_eq!((report.retired_eligible, report.not_included), (0, 1));
}
