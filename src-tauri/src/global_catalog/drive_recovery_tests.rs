use super::*;
use crate::global_catalog::drive_recovery::Filter;

fn uploaded(bytes: &[u8]) -> (Fixture, Server, Http, String, i64) {
    let (f, source, content) = seed(bytes);
    let server = Server::new();
    let http = Http::for_test(&server.url);
    let id = prepare(&f, &source);
    f.workspace.start_drive_run(&id, true).unwrap();
    work(&f, &id, &http);
    assert_eq!(f.workspace.drive_runs().unwrap()[0].state, "completed");
    (f, server, http, source, content)
}
fn plan(f: &Fixture, filter: Filter) -> (String, PathBuf) {
    let destination = f.root.join(format!("recovery-{}", Uuid::new_v4()));
    fs::create_dir(&destination).unwrap();
    let id = f
        .workspace
        .create_recovery(destination.to_str().unwrap(), filter)
        .unwrap();
    f.workspace.execute_recovery(&id);
    assert_eq!(f.workspace.recovery_runs().unwrap()[0].state, "ready");
    assert!(
        fs::read_dir(&destination).unwrap().next().is_none(),
        "Planning must not write media or temporary files"
    );
    (id, destination)
}
fn recover(f: &Fixture, id: &str, http: &Http, cancel: &CancellationToken) {
    f.workspace.recovery_work(id, cancel, http).unwrap();
    *f.workspace.active.lock().unwrap() = None;
}
fn output(f: &Fixture, id: &str, root: &Path) -> PathBuf {
    root.join(&f.workspace.recovery_items(id, 0).unwrap().items[0].destination)
}
#[test]
fn approved_recovery_works_without_sources_or_primary_and_keeps_archive_registration() {
    let bytes = b"cloud recovery bytes";
    let (f, server, http, source, content) = uploaded(bytes);
    let filter = Filter {
        source_id: Some(source),
        ..Default::default()
    };
    let candidates = f.workspace.recovery_candidates(&filter, 0).unwrap();
    assert_eq!(candidates.items[0].content.id, content);
    let (id, destination) = plan(&f, filter);
    let modified = fs::metadata(f.root.join("card/photo.jpg"))
        .unwrap()
        .modified()
        .unwrap();
    assert!(f
        .workspace
        .start_recovery(&id, false)
        .unwrap_err()
        .contains("aprove"));
    // Hide the source and primary rather than reading them during recovery.
    fs::rename(f.root.join("card"), f.root.join("card-offline")).unwrap();
    fs::rename(f.root.join("archive"), f.root.join("archive-offline")).unwrap();
    f.workspace.start_recovery(&id, true).unwrap();
    recover(&f, &id, &http, &CancellationToken::default());
    assert_eq!(f.workspace.recovery_runs().unwrap()[0].state, "completed");
    assert_eq!(fs::read(output(&f, &id, &destination)).unwrap(), bytes);
    assert_eq!(
        fs::metadata(output(&f, &id, &destination))
            .unwrap()
            .modified()
            .unwrap(),
        modified
    );
    assert_eq!(f.scalar("SELECT COUNT(*) FROM archive_files"), 1);
    assert_eq!(server.state.lock().unwrap().download_ranges, vec![0]);
}
#[test]
fn conflicting_name_preserves_both_and_identical_destination_is_reused() {
    let bytes = b"protected content";
    let (f, server, http, _, _) = uploaded(bytes);
    for identical in [false, true] {
        let (id, destination) = plan(&f, Filter::default());
        let original = output(&f, &id, &destination);
        fs::create_dir_all(original.parent().unwrap()).unwrap();
        fs::write(
            &original,
            if identical {
                bytes.as_slice()
            } else {
                b"keep my unrelated file"
            },
        )
        .unwrap();
        let downloads = server.state.lock().unwrap().download_ranges.len();
        f.workspace.start_recovery(&id, true).unwrap();
        recover(&f, &id, &http, &CancellationToken::default());
        let runs = f.workspace.recovery_runs().unwrap();
        let run = runs.iter().find(|r| r.id == id).unwrap();
        assert_eq!(run.state, "completed");
        assert_eq!(run.reused, i64::from(identical));
        assert_eq!(run.conflicts, i64::from(!identical));
        if identical {
            assert_eq!(
                server.state.lock().unwrap().download_ranges.len(),
                downloads
            );
        } else {
            assert_eq!(fs::read(&original).unwrap(), b"keep my unrelated file");
            assert_ne!(output(&f, &id, &destination), original);
        }
        assert_eq!(fs::read(output(&f, &id, &destination)).unwrap(), bytes);
    }
}
#[test]
fn interrupted_download_resumes_from_synced_block_and_does_not_repeat_approval() {
    let bytes = (0..700000).map(|i| (i % 251) as u8).collect::<Vec<_>>();
    let (f, server, http, _, _) = uploaded(&bytes);
    server.state.lock().unwrap().drop_download_at = Some(262144);
    let (id, destination) = plan(&f, Filter::default());
    f.workspace.start_recovery(&id, true).unwrap();
    recover(&f, &id, &http, &CancellationToken::default());
    assert_eq!(f.workspace.recovery_runs().unwrap()[0].state, "incomplete");
    assert!(!output(&f, &id, &destination).exists());
    assert_eq!(f.workspace.recovery_runs().unwrap()[0].received, 262144);
    f.workspace.start_recovery(&id, false).unwrap();
    recover(&f, &id, &http, &CancellationToken::default());
    assert_eq!(f.workspace.recovery_runs().unwrap()[0].state, "completed");
    assert_eq!(
        server.state.lock().unwrap().download_ranges,
        vec![0, 262144, 262144, 524288]
    );
    assert_eq!(fs::read(output(&f, &id, &destination)).unwrap(), bytes);
}
#[test]
fn cancellation_preserves_approval_and_reopen_recovers_the_run() {
    let (f, _server, http, _, _) = uploaded(b"pause me");
    let (id, destination) = plan(&f, Filter::default());
    f.workspace.start_recovery(&id, true).unwrap();
    let cancel = CancellationToken::default();
    cancel.cancel();
    recover(&f, &id, &http, &cancel);
    assert_eq!(f.workspace.recovery_runs().unwrap()[0].state, "paused");
    assert!(fs::read_dir(destination).unwrap().next().is_none());
    f.workspace.start_recovery(&id, false).unwrap();
    *f.workspace.active.lock().unwrap() = None;
    // Simulate process restart after approval but before a network request.
    *f.workspace.owner.lock().unwrap() = None;
    let reopened = Workspace::new(&f.root.join("profile"));
    assert_eq!(reopened.recovery_runs().unwrap()[0].state, "interrupted");
    reopened.start_recovery(&id, false).unwrap();
    reopened
        .recovery_work(&id, &CancellationToken::default(), &http)
        .unwrap();
    assert_eq!(reopened.recovery_runs().unwrap()[0].state, "completed");
}
#[test]
fn wrong_hash_range_or_changed_version_never_promotes_a_file() {
    for kind in ["hash", "range", "version"] {
        let (f, server, http, _, _) = uploaded(b"proof matters");
        let (id, destination) = plan(&f, Filter::default());
        {
            let mut s = server.state.lock().unwrap();
            s.corrupt_download = kind == "hash";
            s.wrong_download_range = kind == "range";
            s.change_version = kind == "version";
            s.gets = 0;
        }
        f.workspace.start_recovery(&id, true).unwrap();
        recover(&f, &id, &http, &CancellationToken::default());
        let run = &f.workspace.recovery_runs().unwrap()[0];
        assert_eq!(run.state, "incomplete");
        assert_eq!(run.verified, 0);
        assert!(!output(&f, &id, &destination).exists());
        let item = &f.workspace.recovery_items(&id, 0).unwrap().items[0];
        let error = item.last_error.as_deref().unwrap();
        assert!(
            match kind {
                "hash" => error.contains("SHA-256"),
                "range" => error.contains("intervalo diferente"),
                _ => error.contains("remota mudou"),
            },
            "{kind}: {error}"
        );
    }
}
#[test]
fn recovery_filters_use_historical_sources_dates_and_explicit_selection() {
    let (f, _, _, source, content) = uploaded(b"filtered item");
    let conn = f.workspace.open().unwrap();
    conn.execute(
        "UPDATE content_search SET captured='2023-07-04T12:00:00' WHERE content_id=?1",
        [content],
    )
    .unwrap();
    conn.execute(
        "UPDATE source_files SET state='missing' WHERE content_id=?1",
        [content],
    )
    .unwrap();
    let selected = Filter {
        source_id: Some(source),
        from: Some("2023-07-01".into()),
        through: Some("2023-07-31".into()),
        content_ids: Some(vec![content]),
    };
    assert_eq!(
        f.workspace
            .recovery_candidates(&selected, 0)
            .unwrap()
            .items
            .len(),
        1
    );
    let absent = Filter {
        from: Some("2024-01-01".into()),
        ..Default::default()
    };
    assert!(f
        .workspace
        .recovery_candidates(&absent, 0)
        .unwrap()
        .items
        .is_empty());
    let invalid = Filter {
        content_ids: Some(vec![]),
        ..Default::default()
    };
    assert!(f.workspace.recovery_candidates(&invalid, 0).is_err());
    let invalid = Filter {
        from: Some("2023-02-30".into()),
        ..Default::default()
    };
    assert!(f.workspace.recovery_candidates(&invalid, 0).is_err());
    let invalid = Filter {
        from: Some("2023-07-31".into()),
        through: Some("2023-07-01".into()),
        ..Default::default()
    };
    assert!(f.workspace.recovery_candidates(&invalid, 0).is_err());
}
#[test]
fn source_archive_catalog_and_other_account_are_never_used_as_recovery_targets() {
    let (f, _, _, _, _) = uploaded(b"separate destination");
    for folder in ["card", "archive", "profile"] {
        assert!(f
            .workspace
            .create_recovery(f.root.join(folder).to_str().unwrap(), Filter::default())
            .is_err());
    }
    let (id, _) = plan(&f, Filter::default());
    let mut account = f
        .workspace
        .read_drive_secret::<Session>("drive-session.dpapi")
        .unwrap()
        .unwrap();
    account.account.id = "another-account".into();
    f.workspace
        .write_drive_secret("drive-session.dpapi", &account)
        .unwrap();
    assert!(f
        .workspace
        .start_recovery(&id, true)
        .unwrap_err()
        .contains("outra conta"));
    assert!(f.workspace.recovery_runs().unwrap().is_empty());
    assert!(f.workspace.recovery_items(&id, 0).unwrap().items.is_empty());
}
#[test]
fn migration_from_v7_keeps_cloud_proofs_and_rolls_back_on_conflict() {
    let (f, _, _, _, _) = uploaded(b"schema eight");
    let conn = f.workspace.open().unwrap();
    conn.execute_batch("DROP TABLE version_tags;DROP TABLE version_albums;DROP TRIGGER burst_metadata_update;DROP TABLE burst_signals;DROP TABLE burst_rejections;DROP TABLE video_job_items;DROP TABLE video_jobs;DROP TABLE video_profiles;DROP TABLE catalog_backup_files;DROP TABLE catalog_backup_runs;DROP TABLE catalog_backup_settings;DROP TABLE visual_crop_hashes;DROP TABLE visual_pair_evidence;DROP TRIGGER retirement_members;DROP TRIGGER retirement_metadata;DROP TRIGGER retirement_insert;DROP TRIGGER retirement_update;DROP TRIGGER retirement_delete;DROP TABLE version_retirements;ALTER TABLE cleanup_entries DROP COLUMN replacement_id;ALTER TABLE cleanup_entries DROP COLUMN approval_id;DROP TABLE task_notice_attempts;DROP TABLE task_notices;DROP TABLE integrity_items;DROP TABLE integrity_runs;DROP TABLE integrity_receipts;DROP TABLE maintenance_settings;DROP INDEX idx_recovery_completed;DROP TABLE adoption_items;DROP TABLE adoption_runs;DROP TABLE metadata_history;DROP TABLE metadata_overrides;DROP TABLE metadata_bases;DROP TABLE takeout_sidecars;DROP TABLE discovery_tasks;DROP TABLE discovery_runs;DROP TABLE cleanup_proofs;DROP TABLE cleanup_entries;DROP TABLE cleanup_runs;DROP TABLE recovery_items;DROP TABLE recovery_runs;PRAGMA user_version=7;")
        .unwrap();
    assert!(f.workspace.status().unwrap().is_some());
    assert_eq!(f.scalar("PRAGMA user_version"), i64::from(SCHEMA_VERSION));
    assert_eq!(
        f.scalar("SELECT COUNT(*) FROM drive_files WHERE verified_at IS NOT NULL"),
        1
    );
    conn.execute_batch("DROP TABLE version_tags;DROP TABLE version_albums;DROP TRIGGER burst_metadata_update;DROP TABLE burst_signals;DROP TABLE burst_rejections;DROP TABLE video_job_items;DROP TABLE video_jobs;DROP TABLE video_profiles;DROP TABLE catalog_backup_files;DROP TABLE catalog_backup_runs;DROP TABLE catalog_backup_settings;DROP TABLE visual_crop_hashes;DROP TABLE visual_pair_evidence;DROP TRIGGER retirement_members;DROP TRIGGER retirement_metadata;DROP TRIGGER retirement_insert;DROP TRIGGER retirement_update;DROP TRIGGER retirement_delete;DROP TABLE version_retirements;ALTER TABLE cleanup_entries DROP COLUMN replacement_id;ALTER TABLE cleanup_entries DROP COLUMN approval_id;DROP TABLE task_notice_attempts;DROP TABLE task_notices;DROP TABLE integrity_items;DROP TABLE integrity_runs;DROP TABLE integrity_receipts;DROP TABLE maintenance_settings;DROP INDEX idx_recovery_completed;DROP TABLE adoption_items;DROP TABLE adoption_runs;DROP TABLE metadata_history;DROP TABLE metadata_overrides;DROP TABLE metadata_bases;DROP TABLE takeout_sidecars;DROP TABLE discovery_tasks;DROP TABLE discovery_runs;DROP TABLE cleanup_proofs;DROP TABLE cleanup_entries;DROP TABLE cleanup_runs;DROP TABLE recovery_items;DROP TABLE recovery_runs;CREATE TABLE recovery_items(broken TEXT);PRAGMA user_version=7;").unwrap();
    assert!(f.workspace.status().is_err());
    assert_eq!(
        conn.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        7
    );
    assert_eq!(
        conn.query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE name='recovery_runs'",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        0
    );
}

#[test]
fn modified_partial_is_rejected_then_a_fresh_retry_recovers_the_expected_bytes() {
    use std::io::{Seek, SeekFrom};
    let bytes = vec![31u8; 700000];
    let (f, server, http, _, _) = uploaded(&bytes);
    server.state.lock().unwrap().drop_download_at = Some(262144);
    let (id, destination) = plan(&f, Filter::default());
    f.workspace.start_recovery(&id, true).unwrap();
    recover(&f, &id, &http, &CancellationToken::default());
    let item = f.workspace.recovery_items(&id, 0).unwrap().items[0].id;
    let temp = destination.join(format!(".lumina-recovery/{id}-{item}.part"));
    let mut tampered = FileOptions::new().write(true).open(&temp).unwrap();
    tampered.seek(SeekFrom::Start(0)).unwrap();
    tampered.write_all(b"changed").unwrap();
    drop(tampered);
    f.workspace.start_recovery(&id, false).unwrap();
    recover(&f, &id, &http, &CancellationToken::default());
    let runs = f.workspace.recovery_runs().unwrap();
    assert_eq!(runs[0].state, "incomplete");
    assert_eq!(runs[0].received, 0);
    assert!(f.workspace.recovery_items(&id, 0).unwrap().items[0]
        .last_error
        .as_ref()
        .unwrap()
        .contains("SHA-256"));
    assert!(!output(&f, &id, &destination).exists());
    f.workspace.start_recovery(&id, false).unwrap();
    recover(&f, &id, &http, &CancellationToken::default());
    assert_eq!(f.workspace.recovery_runs().unwrap()[0].state, "completed");
    assert_eq!(fs::read(output(&f, &id, &destination)).unwrap(), bytes);
}
#[test]
fn one_bad_download_does_not_block_an_independent_file() {
    let (f, server, http, _, first) = uploaded(b"will be corrupted");
    let (source, _) = f.source(
        "another-card",
        &[("second.jpg", b"healthy independent bytes")],
    );
    f.scan(&source);
    let second = f.workspace.contents(Some(&source), 0, false).unwrap().items[0].id;
    choose(&f.workspace, second, "preserve");
    let physical = f.workspace.create_plan(Some(&source)).unwrap();
    f.workspace.execute_plan(&physical);
    f.workspace.start_plan(&physical, true).unwrap();
    f.workspace.execute_plan(&physical);
    let upload = prepare(&f, &source);
    f.workspace.start_drive_run(&upload, true).unwrap();
    work(&f, &upload, &http);
    let first_remote: String = f
        .workspace
        .open()
        .unwrap()
        .query_row(
            "SELECT remote_id FROM drive_files WHERE content_id=?1",
            [first],
            |r| r.get(0),
        )
        .unwrap();
    server.state.lock().unwrap().corrupt_download_id = Some(first_remote);
    let (id, destination) = plan(&f, Filter::default());
    f.workspace.start_recovery(&id, true).unwrap();
    recover(&f, &id, &http, &CancellationToken::default());
    let runs = f.workspace.recovery_runs().unwrap();
    assert_eq!((runs[0].items, runs[0].verified, runs[0].failed), (2, 1, 1));
    assert_eq!(runs[0].state, "incomplete");
    let items = f.workspace.recovery_items(&id, 0).unwrap();
    assert_eq!(items.items[0].state, "failed");
    let healthy = items.items.iter().find(|i| i.content.id == second).unwrap();
    assert_eq!(healthy.state, "verified");
    assert_eq!(
        fs::read(destination.join(&healthy.destination)).unwrap(),
        b"healthy independent bytes"
    );
}
#[test]
fn empty_files_and_empty_plans_have_different_outcomes() {
    let (f, _server, http, _, content) = uploaded(b"");
    let (id, destination) = plan(&f, Filter::default());
    f.workspace.start_recovery(&id, true).unwrap();
    recover(&f, &id, &http, &CancellationToken::default());
    assert_eq!(f.workspace.recovery_runs().unwrap()[0].verified, 1);
    assert_eq!(
        fs::metadata(output(&f, &id, &destination)).unwrap().len(),
        0
    );
    let (empty, _) = plan(
        &f,
        Filter {
            content_ids: Some(vec![content + 100]),
            ..Default::default()
        },
    );
    assert!(f
        .workspace
        .start_recovery(&empty, true)
        .unwrap_err()
        .contains("pendentes"));
}

#[test]
fn a_temporary_replaced_by_a_hard_link_cannot_modify_another_file() {
    let (f, server, http, _, _) = uploaded(&vec![13u8; 700000]);
    server.state.lock().unwrap().drop_download_at = Some(262144);
    let (id, destination) = plan(&f, Filter::default());
    f.workspace.start_recovery(&id, true).unwrap();
    recover(&f, &id, &http, &CancellationToken::default());
    let item = f.workspace.recovery_items(&id, 0).unwrap().items[0].id;
    let temp = destination.join(format!(".lumina-recovery/{id}-{item}.part"));
    let unrelated = f.root.join("unrelated-original.jpg");
    fs::write(&unrelated, b"preserve this original").unwrap();
    let modified = fs::metadata(&unrelated).unwrap().modified().unwrap();
    fs::remove_file(&temp).unwrap();
    fs::hard_link(&unrelated, &temp).unwrap();
    f.workspace.start_recovery(&id, false).unwrap();
    recover(&f, &id, &http, &CancellationToken::default());
    assert_eq!(f.workspace.recovery_runs().unwrap()[0].state, "incomplete");
    assert!(f.workspace.recovery_items(&id, 0).unwrap().items[0]
        .last_error
        .as_ref()
        .unwrap()
        .contains("compartilha dados"));
    assert_eq!(fs::read(&unrelated).unwrap(), b"preserve this original");
    assert_eq!(
        fs::metadata(&unrelated).unwrap().modified().unwrap(),
        modified
    );
}
