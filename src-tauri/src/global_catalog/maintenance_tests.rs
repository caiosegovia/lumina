use super::*;
fn archived() -> (Fixture, Vec<i64>) {
    let f = Fixture::new();
    let (source, _) = f.source("card", &[("one.jpg", b"one"), ("two.jpg", b"two")]);
    f.scan(&source);
    let ids = f
        .workspace
        .contents(None, 0, false)
        .unwrap()
        .items
        .into_iter()
        .map(|c| c.id)
        .collect::<Vec<_>>();
    for id in &ids {
        choose(&f.workspace, *id, "preserve");
    }
    let root = f.root.join("archive");
    fs::create_dir(&root).unwrap();
    f.workspace
        .register_archive(root.to_str().unwrap(), "Acervo")
        .unwrap();
    let plan = f.workspace.create_plan(Some(&source)).unwrap();
    f.workspace.execute_plan(&plan);
    f.workspace.start_plan(&plan, true).unwrap();
    f.workspace.execute_plan(&plan);
    (f, ids)
}
#[test]
fn integrity_reads_registered_primary_and_keeps_cloud_and_deletion_evidence_separate() {
    let (f, ids) = archived();
    let id = f.workspace.create_integrity(false, false).unwrap().unwrap();
    f.workspace.execute_integrity(&id);
    let status = f.workspace.maintenance_status().unwrap();
    assert_eq!(status.runs[0].state, "completed");
    assert_eq!(status.runs[0].verified, 2);
    assert_eq!(status.runs[0].remote_verified, 0);
    assert_eq!(f.scalar("SELECT COUNT(*) FROM integrity_receipts"), 2);
    assert_eq!(f.scalar("SELECT COUNT(*) FROM cleanup_proofs"), 0);
    let (path, _) = archive::archive_media(&f.workspace.open().unwrap(), ids[0])
        .unwrap()
        .unwrap();
    fs::write(&path, b"bad").unwrap();
    let id = f.workspace.create_integrity(true, false).unwrap().unwrap();
    f.workspace.execute_integrity(&id);
    let status = f.workspace.maintenance_status().unwrap();
    assert_eq!(status.runs[0].state, "incomplete");
    assert_eq!(status.runs[0].verified, 1);
    assert_eq!(status.runs[0].unavailable, 1);
    assert_eq!(status.runs[0].remote_pending, 2);
    assert_eq!(fs::read(f.root.join("card/one.jpg")).unwrap(), b"one");
    assert_eq!(fs::read(path).unwrap(), b"bad");
    f.workspace
        .open()
        .unwrap()
        .execute("UPDATE archive_volumes SET volume_id='disconnected'", [])
        .unwrap();
    let id = f.workspace.create_integrity(false, false).unwrap().unwrap();
    f.workspace.execute_integrity(&id);
    assert_eq!(
        f.workspace.maintenance_status().unwrap().runs[0].verified,
        0,
        "A healthy source must not stand in for an unavailable primary"
    );
}
#[test]
fn periodic_integrity_waits_for_due_connected_files_and_pauses_explicitly() {
    let (f, _) = archived();
    assert!(f.workspace.periodic_integrity().unwrap().is_none());
    let conn = f.workspace.open().unwrap();
    conn.execute("UPDATE maintenance_settings SET next_attempt=NULL", [])
        .unwrap();
    conn.execute(
        "UPDATE archive_files SET verified_at='2000-01-01T00:00:00Z'",
        [],
    )
    .unwrap();
    let id = f.workspace.periodic_integrity().unwrap().unwrap();
    assert!(f.workspace.periodic_integrity().unwrap().is_none());
    f.workspace.pause(&id).unwrap();
    f.workspace.execute_integrity(&id);
    assert_eq!(
        f.workspace.maintenance_status().unwrap().runs[0].state,
        "paused"
    );
    assert!(f.workspace.maintenance_status().unwrap().runs[0]
        .last_error
        .as_ref()
        .unwrap()
        .contains("Conferência pausada"));
    conn.execute("UPDATE maintenance_settings SET next_attempt=NULL", [])
        .unwrap();
    assert!(f.workspace.periodic_integrity().unwrap().is_none());
    f.workspace.resume_integrity(&id).unwrap();
    f.workspace.execute_integrity(&id);
    conn.execute("UPDATE maintenance_settings SET next_attempt=NULL", [])
        .unwrap();
    assert!(f.workspace.periodic_integrity().unwrap().is_none());
    conn.execute(
        "UPDATE integrity_receipts SET checked_at='2000-01-01T00:00:00Z'",
        [],
    )
    .unwrap();
    conn.execute("UPDATE maintenance_settings SET next_attempt=NULL", [])
        .unwrap();
    conn.execute("UPDATE archive_volumes SET volume_id='offline'", [])
        .unwrap();
    assert!(f.workspace.periodic_integrity().unwrap().is_none());
    assert!(!f.workspace.has_work());
}
#[test]
fn interrupted_integrity_is_durable_and_a_new_selection_supersedes_old_pendencies() {
    let (f, _) = archived();
    let id = f.workspace.create_integrity(false, false).unwrap().unwrap();
    *f.workspace.active.lock().unwrap() = None;
    *f.workspace.owner.lock().unwrap() = None;
    let reopened = Workspace::new(&f.root.join("profile"));
    assert_eq!(
        reopened.maintenance_status().unwrap().runs[0].state,
        "interrupted"
    );
    let next = reopened.create_integrity(false, false).unwrap().unwrap();
    reopened.execute_integrity(&next);
    assert_eq!(
        reopened
            .maintenance_status()
            .unwrap()
            .runs
            .iter()
            .find(|r| r.id == id)
            .unwrap()
            .state,
        "stale"
    );
}
#[test]
fn notices_are_durable_bounded_grouped_and_never_replay_seeded_history() {
    let (f, _) = archived();
    let conn = f.workspace.open().unwrap();
    notices::collect(&conn, true).unwrap();
    assert_eq!(f.workspace.task_notices(0).unwrap().unread, 0);
    let id = f.workspace.create_integrity(false, false).unwrap().unwrap();
    f.workspace.execute_integrity(&id);
    let feed = f.workspace.task_notices(0).unwrap();
    assert_eq!(feed.unread, 1);
    assert_eq!(feed.page.items[0].kind, "integrity");
    assert!(
        f.workspace.notification_batch().unwrap().is_none(),
        "Transitions wait for the grouping window"
    );
    conn.execute(
        "UPDATE task_notices SET created_at='2000-01-01T00:00:00Z' WHERE read_at IS NULL",
        [],
    )
    .unwrap();
    let batch = f.workspace.notification_batch().unwrap().unwrap();
    assert_eq!(batch.completed, 1);
    assert_eq!(batch.attention, 0);
    assert!(f.workspace.notification_batch().unwrap().is_none());
    f.workspace.collect_task_notices().unwrap();
    assert_eq!(f.workspace.task_notices(0).unwrap().unread, 1);
    f.workspace
        .read_task_notices(feed.page.items[0].id)
        .unwrap();
    assert_eq!(f.workspace.task_notices(0).unwrap().unread, 0);
    for n in 0..65 {
        conn.execute("INSERT INTO task_notices(kind,task_id,stage,state,created_at)VALUES('inventory',?1,'','completed','2000-01-01T00:00:00Z')",[format!("fixture-{n}")]).unwrap();
    }
    let feed = f.workspace.task_notices(0).unwrap();
    assert_eq!(feed.page.items.len(), 50);
    let next = feed.page.next.unwrap();
    assert!(!f
        .workspace
        .task_notices(next)
        .unwrap()
        .page
        .items
        .is_empty());
    let s = integrity::Settings {
        enabled: false,
        interval_days: 7,
        remote: false,
        notifications: false,
    };
    f.workspace.set_maintenance_settings(s).unwrap();
    f.workspace.collect_task_notices().unwrap();
    assert!(f.workspace.notification_batch().unwrap().is_none());
    assert_eq!(f.workspace.task_notices(0).unwrap().unread, 65);
}
#[test]
fn schema_twelve_migration_seeds_notices_and_rolls_back_on_conflict() {
    let (f, _) = archived();
    let drop="DROP TABLE version_tags;DROP TABLE version_albums;DROP TRIGGER burst_metadata_update;DROP TABLE burst_signals;DROP TABLE burst_rejections;DROP TABLE video_job_items;DROP TABLE video_jobs;DROP TABLE video_profiles;DROP TABLE catalog_backup_files;DROP TABLE catalog_backup_runs;DROP TABLE catalog_backup_settings;DROP TABLE visual_crop_hashes;DROP TABLE visual_pair_evidence;DROP TRIGGER retirement_members;DROP TRIGGER retirement_metadata;DROP TRIGGER retirement_insert;DROP TRIGGER retirement_update;DROP TRIGGER retirement_delete;DROP TABLE version_retirements;ALTER TABLE cleanup_entries DROP COLUMN replacement_id;ALTER TABLE cleanup_entries DROP COLUMN approval_id;DROP TABLE task_notice_attempts;DROP TABLE task_notices;DROP TABLE integrity_items;DROP TABLE integrity_runs;DROP TABLE integrity_receipts;DROP TABLE maintenance_settings;PRAGMA user_version=12;";
    let conn = f.workspace.open().unwrap();
    conn.execute_batch(drop).unwrap();
    drop_connection(conn);
    assert!(f.workspace.status().unwrap().is_some());
    assert_eq!(f.workspace.task_notices(0).unwrap().unread, 0);
    let conn = f.workspace.open().unwrap();
    conn.execute_batch(drop).unwrap();
    conn.execute_batch("CREATE TABLE integrity_runs(broken TEXT);")
        .unwrap();
    drop_connection(conn);
    assert!(f.workspace.status().is_err());
    let conn = Connection::open(f.workspace.database()).unwrap();
    assert_eq!(
        conn.pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0))
            .unwrap(),
        12
    );
    assert_eq!(
        conn.query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE name='maintenance_settings'",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        0
    );
}
#[test]
fn repeated_failed_attempts_notify_again_without_replaying_the_same_attempt() {
    let (f, ids) = archived();
    let conn = f.workspace.open().unwrap();
    notices::collect(&conn, true).unwrap();
    let (path, _) = archive::archive_media(&conn, ids[0]).unwrap().unwrap();
    fs::write(path, b"changed").unwrap();
    let id = f.workspace.create_integrity(false, false).unwrap().unwrap();
    f.workspace.execute_integrity(&id);
    let feed = f.workspace.task_notices(0).unwrap();
    assert_eq!(feed.unread, 1);
    let first = feed.page.items[0].id;
    let sequence = f.scalar("SELECT seq FROM sqlite_sequence WHERE name='task_notices'");
    f.workspace.collect_task_notices().unwrap();
    assert_eq!(
        f.scalar("SELECT seq FROM sqlite_sequence WHERE name='task_notices'"),
        sequence,
        "Polling a known transition must not write another sequence"
    );
    f.workspace.read_task_notices(first).unwrap();
    f.workspace.resume_integrity(&id).unwrap();
    f.workspace.execute_integrity(&id);
    let next = f.workspace.task_notices(0).unwrap();
    assert_eq!(next.unread, 1);
    assert!(next.page.items[0].id > first);
}
fn drop_connection(conn: Connection) {
    drop(conn);
}
