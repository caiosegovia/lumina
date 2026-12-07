use super::super::backup_service::Settings;
use super::*;
fn enable(f: &Fixture) {
    f.workspace
        .set_backup_settings(Settings {
            enabled: true,
            interval_hours: 24,
            retention_count: 3,
            remote: false,
        })
        .unwrap();
}
fn automatic(f: &Fixture) -> String {
    f.workspace
        .open()
        .unwrap()
        .execute("UPDATE catalog_backup_settings SET next_attempt=NULL", [])
        .unwrap();
    let id = f.workspace.periodic_catalog_backup().unwrap().unwrap();
    f.workspace.execute_catalog_backup(&id);
    assert_eq!(
        f.workspace
            .backup_service_status()
            .unwrap()
            .runs
            .iter()
            .find(|r| r.id == id)
            .unwrap()
            .state,
        "completed"
    );
    id
}
#[test]
fn backup_schedule_is_opt_in_waits_for_work_and_does_not_resume_paused_jobs() {
    let f = Fixture::new();
    assert!(
        !f.workspace
            .backup_service_status()
            .unwrap()
            .settings
            .enabled
    );
    assert!(f.workspace.periodic_catalog_backup().unwrap().is_none());
    enable(&f);
    let (source, _) = f.source("card", &[("one.jpg", b"one")]);
    let inventory = f.workspace.prepare_run(&source, None).unwrap();
    assert!(f.workspace.periodic_catalog_backup().unwrap().is_none());
    f.workspace.execute(&inventory);
    let id = f.workspace.periodic_catalog_backup().unwrap().unwrap();
    f.workspace.pause(&id).unwrap();
    f.workspace.execute_catalog_backup(&id);
    assert_eq!(
        f.workspace.backup_service_status().unwrap().runs[0].state,
        "paused"
    );
    assert!(f.workspace.periodic_catalog_backup().unwrap().is_none());
    f.workspace.resume_catalog_backup(&id).unwrap();
    f.workspace.execute_catalog_backup(&id);
    assert_eq!(
        f.workspace.backup_service_status().unwrap().runs[0].state,
        "completed"
    );
    assert!(f.workspace.periodic_catalog_backup().unwrap().is_none());
    assert_eq!(f.workspace.catalog_backups().unwrap().len(), 1);
}
#[test]
fn automatic_retention_preserves_manual_exports_and_unrecognized_files() {
    let f = Fixture::new();
    enable(&f);
    let manual = f.workspace.create_catalog_backup(None).unwrap();
    let first = automatic(&f);
    let first_path = f
        .workspace
        .backup_service_status()
        .unwrap()
        .runs
        .iter()
        .find(|r| r.id == first)
        .unwrap()
        .path
        .clone()
        .unwrap();
    fs::write(Path::new(&first_path).join("my-notes.txt"), b"must stay").unwrap();
    let second = automatic(&f);
    let second_path = f
        .workspace
        .backup_service_status()
        .unwrap()
        .runs
        .iter()
        .find(|r| r.id == second)
        .unwrap()
        .path
        .clone()
        .unwrap();
    for _ in 0..3 {
        automatic(&f);
    }
    assert!(Path::new(&manual.path).exists());
    assert!(Path::new(&first_path).join("my-notes.txt").exists());
    assert!(!Path::new(&second_path).exists());
    let s = f.workspace.backup_service_status().unwrap();
    assert!(s.retention_warning.unwrap().contains("mantido"));
    assert_eq!(
        f.scalar("SELECT COUNT(*) FROM catalog_backup_runs WHERE deleted_at IS NOT NULL"),
        1
    );
}
#[test]
fn incomplete_backups_block_automatic_pruning_and_abandon_keeps_files() {
    let f = Fixture::new();
    enable(&f);
    let old = f.workspace.create_catalog_backup(None).unwrap();
    let id = f.workspace.begin_catalog_backup(false).unwrap().unwrap();
    f.workspace.pause(&id).unwrap();
    f.workspace.execute_catalog_backup(&id);
    assert!(f.workspace.periodic_catalog_backup().unwrap().is_none());
    f.workspace.abandon_catalog_backup(&id).unwrap();
    assert!(Path::new(&old.path).exists());
    assert_eq!(
        f.workspace.backup_service_status().unwrap().runs[0].state,
        "abandoned"
    );
    assert!(f.workspace.periodic_catalog_backup().unwrap().is_none());
}
#[test]
fn reopening_interrupts_work_and_restore_disables_automatic_and_remote_backups() {
    let f = Fixture::new();
    enable(&f);
    let backup = f.workspace.create_catalog_backup(None).unwrap();
    let id = f.workspace.begin_catalog_backup(false).unwrap().unwrap();
    let profile = f.root.join("profile");
    drop(f.workspace);
    let w = Workspace::new(&profile);
    assert_eq!(
        w.backup_service_status().unwrap().runs[0].state,
        "interrupted"
    );
    assert!(w.periodic_catalog_backup().unwrap().is_none());
    w.abandon_catalog_backup(&id).unwrap();
    let preview = w.prepare_catalog_restore(&backup.path).unwrap();
    w.approve_catalog_restore(&preview.id).unwrap();
    drop(w);
    let restored = Workspace::new(&profile);
    let s = restored.backup_service_status().unwrap();
    assert!(!s.settings.enabled);
    assert!(!s.settings.remote);
    assert!(s.account_id.is_none());
}
#[test]
fn schema_fifteen_migration_is_atomic_and_default_backup_is_disabled() {
    let f = Fixture::new();
    let mut conn = f.workspace.open().unwrap();
    const DOWN:&str="DROP TABLE version_tags;DROP TABLE version_albums;DROP TRIGGER burst_metadata_update;DROP TABLE burst_signals;DROP TABLE burst_rejections;DROP TABLE video_job_items;DROP TABLE video_jobs;DROP TABLE video_profiles;DROP TABLE catalog_backup_files;DROP TABLE catalog_backup_runs;DROP TABLE catalog_backup_settings;PRAGMA user_version=14;";
    conn.execute_batch(DOWN).unwrap();
    Workspace::migrate_connection(&mut conn, 14).unwrap();
    assert_eq!(f.scalar("PRAGMA user_version"), i64::from(SCHEMA_VERSION));
    assert!(
        !f.workspace
            .backup_service_status()
            .unwrap()
            .settings
            .enabled
    );
    conn.execute_batch(DOWN).unwrap();
    conn.execute("CREATE TABLE catalog_backup_runs(broken TEXT)", [])
        .unwrap();
    assert!(Workspace::migrate_connection(&mut conn, 14).is_err());
    assert_eq!(
        conn.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        14
    );
    assert!(!conn
        .prepare("SELECT * FROM sqlite_master WHERE name='video_profiles'")
        .unwrap()
        .exists([])
        .unwrap());
}

#[test]
fn snapshot_is_standalone_and_failed_export_removes_only_its_incomplete_package() {
    let f = Fixture::new();
    let valid = f.workspace.create_catalog_backup(None).unwrap();
    assert_eq!(fs::read_dir(&valid.path).unwrap().count(), 5);
    let database = Path::new(&valid.path).join("catalog.sqlite");
    let readonly =
        Connection::open_with_flags(&database, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    assert_eq!(
        readonly
            .query_row("PRAGMA journal_mode", [], |r| r.get::<_, String>(0))
            .unwrap(),
        "delete"
    );
    drop(readonly);
    assert_eq!(fs::read_dir(&valid.path).unwrap().count(), 5);
    f.workspace
        .open()
        .unwrap()
        .execute(
            "INSERT INTO library_tags(name,normalized) VALUES(x'0102','binary-fixture')",
            [],
        )
        .unwrap();
    assert!(f.workspace.create_catalog_backup(None).is_err());
    assert_eq!(f.workspace.catalog_backups().unwrap().len(), 1);
    assert_eq!(
        fs::read_dir(f.workspace.root.join("catalog-backups"))
            .unwrap()
            .count(),
        1
    );
    f.workspace.verify_catalog_backup(&valid.path).unwrap();
}

#[test]
fn backup_paths_with_spaces_unicode_and_uri_characters_are_read_without_sidecars() {
    let f = Fixture::new();
    let folder = f.root.join("cópias #100% completas");
    // URI escaping must preserve spaces, Unicode, # and %.
    fs::create_dir(&folder).unwrap();
    let backup = f
        .workspace
        .create_catalog_backup(Some(folder.to_str().unwrap()))
        .unwrap();
    f.workspace.verify_catalog_backup(&backup.path).unwrap();
    assert_eq!(fs::read_dir(&backup.path).unwrap().count(), 5);
    let conn = Connection::open_in_memory().unwrap();
    let version: String = conn
        .query_row("SELECT sqlite_version()", [], |r| r.get(0))
        .unwrap();
    assert_eq!(version, "3.51.3");
}
#[test]
fn pending_backup_remains_visible_after_many_newer_manual_backups() {
    let f = Fixture::new();
    let id = f.workspace.begin_catalog_backup(false).unwrap().unwrap();
    f.workspace.pause(&id).unwrap();
    f.workspace.execute_catalog_backup(&id);
    f.workspace.open().unwrap().execute("WITH RECURSIVE sequence(n) AS(SELECT 1 UNION ALL SELECT n+1 FROM sequence WHERE n<12) INSERT INTO catalog_backup_runs(id,state,automatic,created_at) SELECT 'history-'||n,'completed',0,?1 FROM sequence",[now()]).unwrap();
    let status = f.workspace.backup_service_status().unwrap();
    assert_eq!(status.runs.len(), 10);
    assert_eq!(status.runs[0].id, id);
    assert_eq!(status.runs[0].state, "paused");
}
