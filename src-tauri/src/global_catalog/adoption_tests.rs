use super::*;

fn recovered() -> (Fixture, String, PathBuf, Vec<i64>) {
    let f = Fixture::new();
    let (source, _) = f.source("card", &[("one.jpg", b"one"), ("two.jpg", b"two")]);
    f.scan(&source);
    let ids: Vec<i64> = f
        .workspace
        .contents(None, 0, false)
        .unwrap()
        .items
        .iter()
        .map(|c| c.id)
        .collect();
    for id in &ids {
        choose(&f.workspace, *id, "preserve");
    }
    let root = f.root.join("recovered");
    fs::create_dir(&root).unwrap();
    let identity = volume::identify(&root).unwrap();
    let conn = f.workspace.open().unwrap();
    conn.execute("INSERT INTO recovery_runs(id,account_id,destination,volume_id,filter_json,state,phase,created_at,approved_at) VALUES('recovery','account',?1,?2,'{}','completed','downloading',?3,?3)",params![root.to_string_lossy(),identity.id,now()]).unwrap();
    // A lost primary disk has a different volume identity. Its physical fixture
    // remains on C: so every test can also assert that no old file was removed.
    let old = f.root.join("old");
    fs::create_dir(&old).unwrap();
    conn.execute(
        "INSERT INTO archive_volumes VALUES('old','Disco anterior',?1,'offline-disk','old')",
        [old.to_string_lossy()],
    )
    .unwrap();
    for id in &ids {
        let c = review::content(&conn, *id).unwrap();
        let bytes = fs::read(f.root.join("card").join(&c.filename)).unwrap();
        fs::write(root.join(&c.filename), &bytes).unwrap();
        fs::write(old.join(&c.filename), &bytes).unwrap();
        conn.execute("INSERT INTO recovery_items(run_id,content_id,remote_id,remote_path,remote_version,relative_path,state,received) VALUES('recovery',?1,?2,?3,'1',?3,'verified',?4)",params![id,format!("remote-{id}"),c.filename,c.bytes]).unwrap();
        conn.execute(
            "INSERT INTO archive_files VALUES(?1,'old',?2,?3)",
            params![id, c.filename, now()],
        )
        .unwrap();
    }
    drop(conn);
    (f, "recovery".into(), root, ids)
}

#[test]
fn adoption_requires_approval_hashes_every_file_and_preserves_old_locations_in_history() {
    let (f, recovery, root, ids) = recovered();
    let generation = library_view::archive_revision(&f.workspace.open().unwrap()).unwrap();
    let id = f
        .workspace
        .prepare_adoption(&recovery, "Novo acervo")
        .unwrap();
    assert_eq!(
        f.scalar("SELECT COUNT(*) FROM archive_files WHERE volume_id='old'"),
        2
    );
    assert!(f
        .workspace
        .start_adoption(&id, false)
        .unwrap_err()
        .contains("aprove"));
    f.workspace.start_adoption(&id, true).unwrap();
    f.workspace.execute_adoption(&id);
    let runs = f.workspace.adoptions(&recovery).unwrap();
    assert_eq!(runs[0].state, "completed");
    assert_eq!(runs[0].checked, 2);
    assert!(runs[0].current);
    assert_eq!(
        f.scalar("SELECT COUNT(*) FROM archive_files WHERE volume_id='old'"),
        0
    );
    assert_eq!(
        f.scalar("SELECT COUNT(*) FROM adoption_items WHERE old_volume_id='old'"),
        2
    );
    assert!(library_view::archive_revision(&f.workspace.open().unwrap()).unwrap() > generation);
    for id in ids {
        let (path, _) = archive::archive_media(&f.workspace.open().unwrap(), id)
            .unwrap()
            .unwrap();
        assert!(path.starts_with(fs::canonicalize(&root).unwrap()));
        assert!(path.exists());
    }
    assert_eq!(fs::read(f.root.join("old/one.jpg")).unwrap(), b"one");
    assert_eq!(fs::read(f.root.join("card/one.jpg")).unwrap(), b"one");
    assert!(f.workspace.start_adoption(&id, true).is_err());
    assert!(!f.workspace.has_work());
    let page = f.workspace.adoption_items(&id, 0).unwrap();
    assert!(page
        .items
        .iter()
        .all(|i| i.previous.as_ref().unwrap().contains("Disco anterior")));
    f.workspace.open().unwrap().execute("UPDATE archive_files SET relative_path='changed-later.jpg' WHERE content_id=(SELECT MIN(content_id) FROM archive_files)",[]).unwrap();
    assert!(!f.workspace.adoptions(&recovery).unwrap()[0].current);
}

#[test]
fn failed_file_does_not_switch_any_locations_and_resume_rechecks_previously_good_files() {
    let (f, recovery, root, _) = recovered();
    let id = f.workspace.prepare_adoption(&recovery, "Novo").unwrap();
    fs::write(root.join("two.jpg"), b"bad").unwrap();
    f.workspace.start_adoption(&id, true).unwrap();
    f.workspace.execute_adoption(&id);
    let run = &f.workspace.adoptions(&recovery).unwrap()[0];
    assert_eq!(run.state, "incomplete");
    assert_eq!(run.checked, 1);
    assert_eq!(run.failed, 1);
    assert_eq!(
        f.scalar("SELECT COUNT(*) FROM archive_files WHERE volume_id='old'"),
        2
    );
    assert_eq!(f.scalar("SELECT COUNT(*) FROM archive_volumes"), 1);
    fs::write(root.join("two.jpg"), b"two").unwrap();
    fs::write(root.join("one.jpg"), b"bad").unwrap();
    f.workspace.start_adoption(&id, false).unwrap();
    f.workspace.execute_adoption(&id);
    assert_eq!(
        f.workspace.adoptions(&recovery).unwrap()[0].state,
        "incomplete"
    );
    fs::write(root.join("one.jpg"), b"one").unwrap();
    f.workspace.start_adoption(&id, false).unwrap();
    f.workspace.execute_adoption(&id);
    assert_eq!(
        f.workspace.adoptions(&recovery).unwrap()[0].state,
        "completed"
    );
}

#[test]
fn adoption_rejects_changed_decisions_volume_scope_and_incomplete_recovery() {
    let (f, recovery, root, ids) = recovered();
    let id = f.workspace.prepare_adoption(&recovery, "Novo").unwrap();
    choose(&f.workspace, ids[0], "exclude");
    assert_eq!(f.workspace.adoptions(&recovery).unwrap()[0].state, "stale");
    assert!(f
        .workspace
        .start_adoption(&id, true)
        .unwrap_err()
        .contains("mudaram"));
    let id = f.workspace.prepare_adoption(&recovery, "Novo").unwrap();
    assert_eq!(f.workspace.adoptions(&recovery).unwrap()[0].skipped, 1);
    f.workspace
        .register_source(root.to_str().unwrap(), "Nova fonte")
        .unwrap();
    assert!(f
        .workspace
        .start_adoption(&id, true)
        .unwrap_err()
        .contains("fonte"));
    let conn = f.workspace.open().unwrap();
    conn.execute("DELETE FROM source_roots WHERE name='Nova fonte'", [])
        .unwrap();
    conn.execute("UPDATE recovery_runs SET state='incomplete'", [])
        .unwrap();
    assert!(f.workspace.prepare_adoption(&recovery, "Novo").is_err());
    conn.execute(
        "UPDATE recovery_runs SET state='completed',volume_id='other'",
        [],
    )
    .unwrap();
    assert!(f.workspace.prepare_adoption(&recovery, "Novo").is_err());
}

#[test]
fn adoption_pause_restart_and_schema_eleven_migration_are_durable() {
    let (f, recovery, _, _) = recovered();
    let id = f.workspace.prepare_adoption(&recovery, "Novo").unwrap();
    f.workspace.start_adoption(&id, true).unwrap();
    f.workspace.pause(&id).unwrap();
    f.workspace.execute_adoption(&id);
    assert_eq!(f.workspace.adoptions(&recovery).unwrap()[0].state, "paused");
    assert_eq!(
        f.scalar("SELECT COUNT(*) FROM archive_files WHERE volume_id='old'"),
        2
    );
    f.workspace.start_adoption(&id, false).unwrap();
    *f.workspace.active.lock().unwrap() = None;
    *f.workspace.owner.lock().unwrap() = None;
    let reopened = Workspace::new(&f.root.join("profile"));
    assert_eq!(
        reopened.adoptions(&recovery).unwrap()[0].state,
        "interrupted"
    );
    reopened.start_adoption(&id, false).unwrap();
    reopened.execute_adoption(&id);
    assert_eq!(reopened.adoptions(&recovery).unwrap()[0].state, "completed");
    let conn = reopened.open().unwrap();
    conn.execute_batch(
        "DROP TABLE version_tags;DROP TABLE version_albums;DROP TRIGGER burst_metadata_update;DROP TABLE burst_signals;DROP TABLE burst_rejections;DROP TABLE video_job_items;DROP TABLE video_jobs;DROP TABLE video_profiles;DROP TABLE catalog_backup_files;DROP TABLE catalog_backup_runs;DROP TABLE catalog_backup_settings;DROP TABLE visual_crop_hashes;DROP TABLE visual_pair_evidence;DROP TRIGGER retirement_members;DROP TRIGGER retirement_metadata;DROP TRIGGER retirement_insert;DROP TRIGGER retirement_update;DROP TRIGGER retirement_delete;DROP TABLE version_retirements;ALTER TABLE cleanup_entries DROP COLUMN replacement_id;ALTER TABLE cleanup_entries DROP COLUMN approval_id;DROP TABLE task_notice_attempts;DROP TABLE task_notices;DROP TABLE integrity_items;DROP TABLE integrity_runs;DROP TABLE integrity_receipts;DROP TABLE maintenance_settings;DROP INDEX idx_recovery_completed;DROP TABLE adoption_items;DROP TABLE adoption_runs;PRAGMA user_version=11;",
    )
    .unwrap();
    drop(conn);
    assert!(reopened.status().unwrap().is_some());
    assert_eq!(reopened.adoptions(&recovery).unwrap().len(), 0);
    let conn = reopened.open().unwrap();
    conn.execute_batch("DROP TABLE version_tags;DROP TABLE version_albums;DROP TRIGGER burst_metadata_update;DROP TABLE burst_signals;DROP TABLE burst_rejections;DROP TABLE video_job_items;DROP TABLE video_jobs;DROP TABLE video_profiles;DROP TABLE catalog_backup_files;DROP TABLE catalog_backup_runs;DROP TABLE catalog_backup_settings;DROP TABLE visual_crop_hashes;DROP TABLE visual_pair_evidence;DROP TRIGGER retirement_members;DROP TRIGGER retirement_metadata;DROP TRIGGER retirement_insert;DROP TRIGGER retirement_update;DROP TRIGGER retirement_delete;DROP TABLE version_retirements;ALTER TABLE cleanup_entries DROP COLUMN replacement_id;ALTER TABLE cleanup_entries DROP COLUMN approval_id;DROP TABLE task_notice_attempts;DROP TABLE task_notices;DROP TABLE integrity_items;DROP TABLE integrity_runs;DROP TABLE integrity_receipts;DROP TABLE maintenance_settings;DROP INDEX idx_recovery_completed;DROP TABLE adoption_items;DROP TABLE adoption_runs;CREATE TABLE adoption_items(broken TEXT);PRAGMA user_version=11;").unwrap();
    drop(conn);
    assert!(reopened.status().is_err());
    let conn = Connection::open(reopened.database()).unwrap();
    assert_eq!(
        conn.pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0))
            .unwrap(),
        11
    );
    assert_eq!(
        conn.query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE name='adoption_runs'",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        0
    );
}

#[test]
fn same_disk_with_another_archive_root_is_not_silently_redirected() {
    let (f, recovery, root, _) = recovered();
    let conn = f.workspace.open().unwrap();
    conn.execute(
        "UPDATE archive_volumes SET volume_id=?1,relative_path=?2",
        params![
            volume::identify(&root).unwrap().id,
            volume::relative_path(&fs::canonicalize(f.root.join("old")).unwrap())
                .unwrap()
                .to_string_lossy()
        ],
    )
    .unwrap();
    assert!(f
        .workspace
        .prepare_adoption(&recovery, "Novo")
        .unwrap_err()
        .contains("outra pasta"));
    assert_eq!(
        f.scalar("SELECT COUNT(*) FROM archive_files WHERE volume_id='old'"),
        2
    );
}
