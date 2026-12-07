use super::*;
use crate::source_media::{Field, Inspection};
fn report(estimated: bool) -> Inspection {
    serde_json::from_value(serde_json::json!({"version":1,"family":"photo","state":"decoded","validationTool":"fixture","validationDetail":"fixture","metadataState":"extracted","previewState":"missing","fields":[{"key":"capturedAt","label":"Data","value":"2024-02-03T12:00:00+00:00","source":"fixture","estimated":estimated}],"tools":[],"warnings":[],"inspectedAt":now(),"occurrenceId":1,"rawExif":{},"rawProbe":{}})).unwrap()
}
fn metadata(f: &Fixture, id: i64, r: &Inspection) {
    f.workspace.open().unwrap().execute("INSERT INTO content_media VALUES(?1,1,'photo','decoded','missing',?2,?3)ON CONFLICT(content_id)DO UPDATE SET report_json=excluded.report_json",params![id,serde_json::to_string(r).unwrap(),now()]).unwrap();
}
#[test]
fn restoration_requires_approval_and_restart_and_preserves_previous_database_and_sources() {
    let f = Fixture::new();
    let (source, path) = f.source("card", &[("one.jpg", b"one")]);
    f.scan(&source);
    let content = f.workspace.contents(None, 0, false).unwrap().items[0].id;
    choose(&f.workspace, content, "preserve");
    f.workspace.save_tag(None, None, "Birds").unwrap();
    let backup = f.workspace.create_catalog_backup(None).unwrap();
    choose(&f.workspace, content, "exclude");
    f.workspace.save_tag(None, None, "Later").unwrap();
    let old_database = f.workspace.database();
    let old_config = fs::read(f.workspace.root.join("catalog.json")).unwrap();
    let plan = f.workspace.prepare_catalog_restore(&backup.path).unwrap();
    assert!(!plan.pending_restart);
    assert_eq!(plan.contents, 1);
    assert_eq!(
        f.workspace.review(content, 0, None).unwrap().decision,
        "exclude"
    );
    assert_eq!(
        fs::read(f.workspace.root.join("catalog.json")).unwrap(),
        old_config
    );
    let approved = f.workspace.approve_catalog_restore(&plan.id).unwrap();
    assert!(approved.pending_restart);
    assert!(approved.rollback.is_some());
    assert_eq!(
        f.workspace.review(content, 0, None).unwrap().decision,
        "exclude"
    );
    assert!(f.workspace.prepare_run(&source, None).is_err());
    let profile = f.root.join("profile");
    drop(f.workspace);
    let recovered = Workspace::new(&profile);
    assert_eq!(recovered.status().unwrap().unwrap().contents, 1);
    assert_eq!(
        recovered.review(content, 0, None).unwrap().decision,
        "preserve"
    );
    assert_eq!(recovered.library_options().unwrap().tags.len(), 1);
    assert_ne!(recovered.database(), old_database);
    assert!(old_database.is_file());
    assert_eq!(fs::read(path.join("one.jpg")).unwrap(), b"one");
    assert!(recovered.pending_catalog_restore().unwrap().is_none());
    assert!(recovered.create_catalog_backup(None).is_ok());
}
#[test]
fn fresh_profile_restore_tampered_staging_and_unsafe_database_names_are_handled() {
    let f = Fixture::new();
    let (source, _) = f.source("card", &[("one.jpg", b"one")]);
    f.scan(&source);
    let backup = f.workspace.create_catalog_backup(None).unwrap();
    let profile = f.root.join("fresh");
    let fresh = Workspace::new(&profile);
    let plan = fresh.prepare_catalog_restore(&backup.path).unwrap();
    assert!(!fresh.is_configured());
    fresh.approve_catalog_restore(&plan.id).unwrap();
    assert!(fresh.is_configured());
    drop(fresh);
    let fresh = Workspace::new(&profile);
    assert_eq!(fresh.status().unwrap().unwrap().contents, 1);
    let plan = fresh.prepare_catalog_restore(&backup.path).unwrap();
    fs::write(
        fresh.root.join(format!("restored-{}.sqlite", plan.id)),
        b"tampered",
    )
    .unwrap();
    assert!(fresh.approve_catalog_restore(&plan.id).is_err());
    assert_eq!(fresh.status().unwrap().unwrap().contents, 1);
    assert!(!catalog_restore::valid_database("../other.sqlite"));
    assert!(!catalog_restore::valid_database("C:\\other.sqlite"));
}
#[test]
fn startup_recovers_after_pointer_switch_without_switching_back() {
    let f = Fixture::new();
    let backup = f.workspace.create_catalog_backup(None).unwrap();
    let plan = f.workspace.prepare_catalog_restore(&backup.path).unwrap();
    f.workspace.approve_catalog_restore(&plan.id).unwrap();
    let record: serde_json::Value =
        serde_json::from_slice(&fs::read(f.workspace.root.join("pending-restore.json")).unwrap())
            .unwrap();
    let config = serde_json::json!({"version":VERSION,"id":record["catalogId"],"database":record["database"]});
    storage::atomic_write(
        &f.workspace.root.join("catalog.json"),
        &serde_json::to_vec(&config).unwrap(),
    )
    .unwrap();
    let profile = f.root.join("profile");
    drop(f.workspace);
    let reopened = Workspace::new(&profile);
    assert!(reopened.status().unwrap().is_some());
    assert!(reopened.pending_catalog_restore().unwrap().is_none());
}
#[test]
fn discovery_finds_folders_without_cataloging_media_or_entering_managed_archive() {
    let f = Fixture::new();
    let tree = f.root.join("disk");
    fs::create_dir_all(tree.join("photos/nested")).unwrap();
    fs::create_dir_all(tree.join("node_modules")).unwrap();
    fs::write(tree.join("photos/one.JPG"), b"one").unwrap();
    fs::write(tree.join("photos/nested/two.mp4"), b"two").unwrap();
    fs::write(tree.join("node_modules/ignored.jpg"), b"ignored").unwrap();
    let archive = tree.join("archive");
    fs::create_dir(&archive).unwrap();
    fs::write(archive.join("protected.jpg"), b"protected").unwrap();
    f.workspace
        .register_archive(archive.to_str().unwrap(), "Archive")
        .unwrap();
    let id = f
        .workspace
        .create_discovery(tree.to_str().unwrap())
        .unwrap();
    f.workspace.execute_discovery(&id);
    let run = f.workspace.discoveries().unwrap().remove(0);
    assert_eq!(run.state, "completed");
    assert_eq!(run.media, 2);
    assert_eq!(run.bytes, 6);
    assert_eq!(run.skipped, 2);
    assert_eq!(f.workspace.status().unwrap().unwrap().contents, 0);
    assert_eq!(f.workspace.sources().unwrap().len(), 0);
    assert_eq!(
        f.workspace
            .discovery_folders(&id, 0)
            .unwrap()
            .items
            .iter()
            .filter(|f| f.media > 0)
            .count(),
        2
    );
    assert_eq!(fs::read(tree.join("photos/one.JPG")).unwrap(), b"one");
}
#[test]
fn discovery_pauses_resumes_and_rejects_a_different_volume() {
    let f = Fixture::new();
    let (source, path) = f.source("card", &[("one.jpg", b"one")]);
    let id = f
        .workspace
        .create_discovery(path.to_str().unwrap())
        .unwrap();
    f.workspace.pause(&id).unwrap();
    f.workspace.execute_discovery(&id);
    assert_eq!(f.workspace.discoveries().unwrap()[0].state, "paused");
    f.workspace.resume_discovery(&id).unwrap();
    f.workspace.execute_discovery(&id);
    assert_eq!(f.workspace.discoveries().unwrap()[0].media, 1);
    assert!(f.workspace.prepare_run(&source, None).is_ok());
    *f.workspace.active.lock().unwrap() = None;
    f.workspace
        .open()
        .unwrap()
        .execute(
            "UPDATE discovery_runs SET state='interrupted',volume_id='wrong'",
            [],
        )
        .unwrap();
    assert!(f.workspace.resume_discovery(&id).is_err());
}
#[test]
fn takeout_uses_title_for_truncated_sidecar_names_and_does_not_rewrite_media() {
    let f = Fixture::new();
    let (source, path) = f.source("takeout", &[("very-long-photo-name.jpg", b"original")]);
    let json = serde_json::json!({"title":"very-long-photo-name.jpg","photoTakenTime":{"timestamp":"1700000000"},"geoDataExif":{"latitude":-22.9,"longitude":-47.1},"description":"A bird"});
    fs::write(
        path.join("very-long-photo.supplemental-metadata.json"),
        serde_json::to_vec(&json).unwrap(),
    )
    .unwrap();
    f.scan(&source);
    let id = f.workspace.contents(None, 0, false).unwrap().items[0].id;
    let mut r = report(true);
    assert!(takeout::enrich(&f.workspace.open().unwrap(), id, &mut r).unwrap());
    assert!(r
        .fields
        .iter()
        .any(|f| f.key == "capturedAt" && f.value == "2023-11-14T22:13:20+00:00" && !f.estimated));
    assert!(r
        .fields
        .iter()
        .any(|f| f.key == "latitude" && f.value == -22.9));
    metadata(&f, id, &r);
    assert_eq!(
        f.workspace
            .open()
            .unwrap()
            .query_row(
                "SELECT captured FROM content_search WHERE content_id=?1",
                [id],
                |r| r.get::<_, String>(0)
            )
            .unwrap(),
        "2023-11-14T22:13:20+00:00"
    );
    assert_eq!(
        fs::read(path.join("very-long-photo-name.jpg")).unwrap(),
        b"original"
    );
    assert_eq!(f.scalar("SELECT COUNT(*) FROM takeout_sidecars"), 1);
}
#[test]
fn takeout_preserves_embedded_dates_and_gps_and_never_uses_upload_time_as_capture() {
    let f = Fixture::new();
    let (source, path) = f.source("takeout", &[("photo.jpg", b"original")]);
    let json = serde_json::json!({"title":"photo.jpg","creationTime":{"timestamp":"1700000000"},"geoData":{"latitude":0,"longitude":0}});
    fs::write(
        path.join("photo.jpg.json"),
        serde_json::to_vec(&json).unwrap(),
    )
    .unwrap();
    f.scan(&source);
    let id = f.workspace.contents(None, 0, false).unwrap().items[0].id;
    let mut r = report(false);
    takeout::enrich(&f.workspace.open().unwrap(), id, &mut r).unwrap();
    assert!(!r
        .fields
        .iter()
        .any(|f| f.key == "takeoutCapturedAt" || f.key == "latitude"));
    let json = serde_json::json!({"title":"photo.jpg","photoTakenTime":{"timestamp":"1700000000"},"geoData":{"latitude":-30,"longitude":-50}});
    fs::write(
        path.join("photo.jpg.json"),
        serde_json::to_vec(&json).unwrap(),
    )
    .unwrap();
    f.scan(&source);
    r.fields.push(Field {
        key: "latitude".into(),
        label: "GPS".into(),
        value: 1.into(),
        source: "EXIF".into(),
        estimated: false,
    });
    r.fields.push(Field {
        key: "longitude".into(),
        label: "GPS".into(),
        value: 2.into(),
        source: "EXIF".into(),
        estimated: false,
    });
    takeout::enrich(&f.workspace.open().unwrap(), id, &mut r).unwrap();
    assert!(r
        .fields
        .iter()
        .any(|f| f.key == "capturedAt" && f.value == "2024-02-03T12:00:00+00:00"));
    assert!(r.fields.iter().any(|f| f.key == "latitude" && f.value == 1));
    assert!(!r.warnings.is_empty());
}
#[test]
fn conflicting_takeout_jsons_and_malformed_json_do_not_silently_choose_metadata() {
    let f = Fixture::new();
    let (source, path) = f.source("takeout", &[("photo.jpg", b"original")]);
    for n in 0..5 {
        let json = serde_json::json!({"title":"photo.jpg","photoTakenTime":{"timestamp":if n==4{"1700000100"}else{"1700000000"}}});
        fs::write(
            path.join(format!("photo-{n}.supplemental-metadata.json")),
            serde_json::to_vec(&json).unwrap(),
        )
        .unwrap();
    }
    fs::write(path.join("bad.jpg.json"), b"broken").unwrap();
    f.scan(&source);
    assert_eq!(
        f.scalar("SELECT COUNT(*) FROM takeout_sidecars WHERE state='invalid'"),
        1
    );
    let id = f.workspace.contents(None, 0, false).unwrap().items[0].id;
    let mut r = report(true);
    takeout::enrich(&f.workspace.open().unwrap(), id, &mut r).unwrap();
    assert!(
        r.fields
            .iter()
            .find(|f| f.key == "capturedAt")
            .unwrap()
            .estimated
    );
    assert!(r.warnings.iter().any(|w| w.contains("diferentes")));
}
#[test]
fn manual_metadata_is_revision_checked_indexed_reversible_and_keeps_raw_evidence() {
    use super::super::metadata_edits::Change;
    let f = Fixture::new();
    let (source, path) = f.source("card", &[("photo.jpg", b"original")]);
    f.scan(&source);
    let content = f.workspace.contents(None, 0, false).unwrap().items[0].id;
    let mut base = report(false);
    base.version = crate::source_media::VERSION;
    base.raw_exif = serde_json::json!({"IFD0:Model":"FC7303"});
    metadata(&f, content, &base);
    f.workspace
        .open()
        .unwrap()
        .execute(
            "UPDATE content_media SET version=?1",
            [crate::source_media::VERSION],
        )
        .unwrap();
    let first = f.workspace.metadata_state(content).unwrap();
    let updated = f
        .workspace
        .change_metadata(Change {
            expected_revision: first.revision,
            content_id: content,
            field: "capturedAt".into(),
            value: Some("2025-07-04T14:00:00-03:00".into()),
        })
        .unwrap();
    assert!(updated.revision > first.revision);
    assert_eq!(updated.history.len(), 1);
    assert!(f
        .workspace
        .change_metadata(Change {
            expected_revision: first.revision,
            content_id: content,
            field: "location".into(),
            value: Some(serde_json::json!({"latitude":1,"longitude":2}))
        })
        .is_err());
    let updated = f
        .workspace
        .change_metadata(Change {
            expected_revision: updated.revision,
            content_id: content,
            field: "location".into(),
            value: Some(serde_json::json!({"latitude":0,"longitude":0})),
        })
        .unwrap();
    let current = f
        .workspace
        .inspect_content(content, &CancellationToken::default())
        .unwrap();
    assert_eq!(current.raw_exif, base.raw_exif);
    assert!(current
        .fields
        .iter()
        .any(|f| f.key == "latitude" && f.value == 0.0));
    assert_eq!(
        f.workspace
            .open()
            .unwrap()
            .query_row(
                "SELECT captured FROM content_search WHERE content_id=?1",
                [content],
                |r| r.get::<_, String>(0)
            )
            .unwrap(),
        "2025-07-04T14:00:00-03:00"
    );
    let updated = f
        .workspace
        .change_metadata(Change {
            expected_revision: updated.revision,
            content_id: content,
            field: "capturedAt".into(),
            value: None,
        })
        .unwrap();
    let current = f
        .workspace
        .inspect_content(content, &CancellationToken::default())
        .unwrap();
    assert!(current
        .fields
        .iter()
        .any(|f| f.key == "capturedAt" && f.value == "2024-02-03T12:00:00+00:00"));
    assert!(current.fields.iter().any(|f| f.key == "latitude"));
    f.workspace
        .change_metadata(Change {
            expected_revision: updated.revision,
            content_id: content,
            field: "location".into(),
            value: None,
        })
        .unwrap();
    let current = f
        .workspace
        .inspect_content(content, &CancellationToken::default())
        .unwrap();
    assert!(!current.fields.iter().any(|f| f.key == "latitude"));
    assert_eq!(current.raw_exif, base.raw_exif);
    assert_eq!(fs::read(path.join("photo.jpg")).unwrap(), b"original");
    assert_eq!(f.scalar("SELECT COUNT(*) FROM metadata_history"), 4);
    let state = f.workspace.metadata_state(content).unwrap();
    assert!(f
        .workspace
        .change_metadata(Change {
            expected_revision: state.revision,
            content_id: content,
            field: "location".into(),
            value: Some(serde_json::json!({"latitude":91,"longitude":0}))
        })
        .is_err());
    assert!(f
        .workspace
        .change_metadata(Change {
            expected_revision: state.revision,
            content_id: content,
            field: "capturedAt".into(),
            value: Some("invalid".into())
        })
        .is_err());
    assert_eq!(f.scalar("SELECT COUNT(*) FROM metadata_history"), 4);
}
#[test]
fn simultaneous_metadata_reads_do_not_overwrite_the_last_manual_correction() {
    use super::super::metadata_edits::Change;
    let f = Fixture::new();
    let (source, _) = f.source("card", &[("photo.jpg", b"original")]);
    f.scan(&source);
    let id = f.workspace.contents(None, 0, false).unwrap().items[0].id;
    let mut base = report(false);
    base.version = crate::source_media::VERSION;
    metadata(&f, id, &base);
    f.workspace
        .open()
        .unwrap()
        .execute(
            "UPDATE content_media SET version=?1",
            [crate::source_media::VERSION],
        )
        .unwrap();
    let w = std::sync::Arc::new(f.workspace);
    let reader = w.clone();
    let task = std::thread::spawn(move || {
        for _ in 0..30 {
            reader
                .inspect_content(id, &CancellationToken::default())
                .unwrap();
        }
    });
    for day in 1..=10 {
        let revision = w.metadata_state(id).unwrap().revision;
        w.change_metadata(Change {
            expected_revision: revision,
            content_id: id,
            field: "capturedAt".into(),
            value: Some(format!("2025-07-{day:02}T12:00:00-03:00").into()),
        })
        .unwrap();
    }
    task.join().unwrap();
    let conn = w.open().unwrap();
    let captured: String = conn
        .query_row(
            "SELECT captured FROM content_search WHERE content_id=?1",
            [id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(captured, "2025-07-10T12:00:00-03:00");
    assert_eq!(w.metadata_state(id).unwrap().history.len(), 10);
}
#[test]
fn damaged_current_configuration_can_restore_without_overwriting_its_files() {
    let f = Fixture::new();
    let backup = f.workspace.create_catalog_backup(None).unwrap();
    let old_database = f.workspace.database();
    fs::write(f.workspace.root.join("catalog.json"), b"broken config").unwrap();
    let plan = f.workspace.prepare_catalog_restore(&backup.path).unwrap();
    assert!(plan.warning.is_some());
    f.workspace.approve_catalog_restore(&plan.id).unwrap();
    let previous = f
        .workspace
        .root
        .join(format!("previous-config-{}.json", plan.id));
    let profile = f.root.join("profile");
    drop(f.workspace);
    let recovered = Workspace::new(&profile);
    assert!(recovered.status().unwrap().is_some());
    assert!(old_database.is_file());
    assert_eq!(fs::read(previous).unwrap(), b"broken config");
}
#[test]
fn a_restore_damaged_after_approval_can_be_cancelled_without_touching_the_current_catalog() {
    let f = Fixture::new();
    let backup = f.workspace.create_catalog_backup(None).unwrap();
    let plan = f.workspace.prepare_catalog_restore(&backup.path).unwrap();
    f.workspace.approve_catalog_restore(&plan.id).unwrap();
    fs::write(
        f.workspace
            .root
            .join(format!("restored-{}.sqlite", plan.id)),
        b"changed",
    )
    .unwrap();
    let profile = f.root.join("profile");
    drop(f.workspace);
    let reopened = Workspace::new(&profile);
    assert!(reopened.status().is_err());
    assert!(
        reopened.status().is_err(),
        "Retry cannot silently bypass the rejected startup restore"
    );
    reopened.cancel_catalog_restore().unwrap();
    assert!(reopened.status().unwrap().is_some());
    assert_eq!(reopened.database().file_name().unwrap(), "catalog.sqlite");
}
#[test]
fn schema_ten_migration_keeps_takeout_rows_and_rolls_back_atomically() {
    let f = Fixture::new();
    let conn = f.workspace.open().unwrap();
    conn.execute_batch("DROP TABLE version_tags;DROP TABLE version_albums;DROP TRIGGER burst_metadata_update;DROP TABLE burst_signals;DROP TABLE burst_rejections;DROP TABLE video_job_items;DROP TABLE video_jobs;DROP TABLE video_profiles;DROP TABLE catalog_backup_files;DROP TABLE catalog_backup_runs;DROP TABLE catalog_backup_settings;DROP TABLE visual_crop_hashes;DROP TABLE visual_pair_evidence;DROP TRIGGER retirement_members;DROP TRIGGER retirement_metadata;DROP TRIGGER retirement_insert;DROP TRIGGER retirement_update;DROP TRIGGER retirement_delete;DROP TABLE version_retirements;ALTER TABLE cleanup_entries DROP COLUMN replacement_id;ALTER TABLE cleanup_entries DROP COLUMN approval_id;DROP TABLE task_notice_attempts;DROP TABLE task_notices;DROP TABLE integrity_items;DROP TABLE integrity_runs;DROP TABLE integrity_receipts;DROP TABLE maintenance_settings;DROP INDEX idx_recovery_completed;DROP TABLE adoption_items;DROP TABLE adoption_runs;DROP TABLE metadata_history;DROP TABLE metadata_overrides;DROP TABLE metadata_bases;PRAGMA user_version=10;").unwrap();
    drop(conn);
    assert!(f.workspace.status().unwrap().is_some());
    assert_eq!(f.scalar("PRAGMA user_version"), i64::from(SCHEMA_VERSION));
    let conn = f.workspace.open().unwrap();
    conn.execute_batch("DROP TABLE version_tags;DROP TABLE version_albums;DROP TRIGGER burst_metadata_update;DROP TABLE burst_signals;DROP TABLE burst_rejections;DROP TABLE video_job_items;DROP TABLE video_jobs;DROP TABLE video_profiles;DROP TABLE catalog_backup_files;DROP TABLE catalog_backup_runs;DROP TABLE catalog_backup_settings;DROP TABLE visual_crop_hashes;DROP TABLE visual_pair_evidence;DROP TRIGGER retirement_members;DROP TRIGGER retirement_metadata;DROP TRIGGER retirement_insert;DROP TRIGGER retirement_update;DROP TRIGGER retirement_delete;DROP TABLE version_retirements;ALTER TABLE cleanup_entries DROP COLUMN replacement_id;ALTER TABLE cleanup_entries DROP COLUMN approval_id;DROP TABLE task_notice_attempts;DROP TABLE task_notices;DROP TABLE integrity_items;DROP TABLE integrity_runs;DROP TABLE integrity_receipts;DROP TABLE maintenance_settings;DROP INDEX idx_recovery_completed;DROP TABLE adoption_items;DROP TABLE adoption_runs;DROP TABLE metadata_history;DROP TABLE metadata_overrides;DROP TABLE metadata_bases;CREATE TABLE metadata_overrides(broken TEXT);PRAGMA user_version=10;").unwrap();
    drop(conn);
    assert!(f.workspace.status().is_err());
    let conn = Connection::open(f.workspace.database()).unwrap();
    assert_eq!(
        conn.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        10
    );
}

#[test]
fn metadata_upgrade_keeps_offline_historical_reports_and_compatible_thumbnails() {
    let f = Fixture::new();
    let (source, path) = f.source("offline-upgrade", &[("photo.jpg", b"original")]);
    f.scan(&source);
    let content = f
        .workspace
        .contents(None, 0, false)
        .unwrap()
        .items
        .remove(0);
    let mut old = report(false);
    old.version = 1;
    old.preview_state = "ready".into();
    old.raw_exif = serde_json::json!({"IFD0:Model":"Old camera"});
    metadata(&f, content.id, &old);
    f.workspace
        .open()
        .unwrap()
        .execute(
            "UPDATE content_media SET version=1 WHERE content_id=?1",
            [content.id],
        )
        .unwrap();
    let thumbnail =
        crate::media::thumbnail_path(&f.workspace.root.join("cache/source-v1"), &content.sha256);
    fs::create_dir_all(thumbnail.parent().unwrap()).unwrap();
    image::RgbImage::new(16, 16)
        .save_with_format(&thumbnail, image::ImageFormat::Png)
        .unwrap();
    fs::rename(&path, f.root.join("disconnected-upgrade")).unwrap();
    let cached = f
        .workspace
        .cached_media_file(content.id, "thumbnail")
        .unwrap();
    assert_eq!(cached, thumbnail);
    let preview = f.workspace.prepare_preview(content.id).unwrap();
    assert_eq!(preview.inspection.version, 1);
    assert_eq!(preview.inspection.raw_exif, old.raw_exif);
    assert_eq!(preview.inspection.fields[0].value, old.fields[0].value);
    assert!(preview.unavailable_reason.is_some());
    assert_eq!(f.scalar("SELECT version FROM content_media"), 1);
}
#[test]
fn metadata_upgrade_refreshes_online_media_without_invalidating_existing_derivatives() {
    let f = Fixture::new();
    let (source, path) = f.source("online-upgrade", &[]);
    image::RgbImage::new(16, 16)
        .save_with_format(path.join("photo.png"), image::ImageFormat::Png)
        .unwrap();
    f.scan(&source);
    let content = f
        .workspace
        .contents(None, 0, false)
        .unwrap()
        .items
        .remove(0);
    let before = storage::sha256(&path.join("photo.png")).unwrap();
    let thumbnail = f
        .workspace
        .cached_media_file(content.id, "thumbnail")
        .unwrap();
    let conn = f.workspace.open().unwrap();
    let json: String = conn
        .query_row(
            "SELECT report_json FROM content_media WHERE content_id=?1",
            [content.id],
            |r| r.get(0),
        )
        .unwrap();
    let mut old: Inspection = serde_json::from_str(&json).unwrap();
    old.version = 1;
    conn.execute(
        "UPDATE content_media SET version=1,report_json=?2 WHERE content_id=?1",
        params![content.id, serde_json::to_string(&old).unwrap()],
    )
    .unwrap();
    drop(conn);
    let refreshed = f
        .workspace
        .inspect_content(content.id, &CancellationToken::default())
        .unwrap();
    assert_eq!(refreshed.version, crate::source_media::VERSION);
    assert_eq!(
        f.scalar("SELECT version FROM content_media"),
        crate::source_media::VERSION
    );
    assert_eq!(
        f.workspace
            .cached_media_file(content.id, "thumbnail")
            .unwrap(),
        thumbnail
    );
    assert_eq!(storage::sha256(&path.join("photo.png")).unwrap(), before);
}
