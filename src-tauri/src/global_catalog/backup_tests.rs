use super::super::library_view::Edit;
use super::*;

#[test]
fn versioned_snapshots_are_consistent_and_readable_without_media_or_credentials() {
    let f = Fixture::new();
    let (source, _) = f.source("card", &[("photo.jpg", b"fixture-media")]);
    f.scan(&source);
    let content = f
        .workspace
        .contents(None, 0, false)
        .unwrap()
        .items
        .remove(0);
    choose(&f.workspace, content.id, "preserve");
    let capture = f.workspace.capture(content.id, 0, 0).unwrap().id;
    // Empty historical groups can remain after split/merge undo. They are not
    // live captures and must not inflate a recovery summary.
    f.workspace
        .open()
        .unwrap()
        .execute("INSERT INTO capture_groups(preferred)VALUES(NULL)", [])
        .unwrap();
    let tag = f.workspace.save_tag(None, None, "Pássaros").unwrap();
    f.workspace
        .edit_library(Edit {
            expected_revision: f.workspace.library_options().unwrap().revision,
            capture_ids: vec![capture],
            action: "add_tag".into(),
            tag_id: Some(tag),
            album_id: None,
        })
        .unwrap();
    let secret_dir = f.workspace.root.join("credentials");
    fs::create_dir(&secret_dir).unwrap();
    fs::write(secret_dir.join("sentinel"), b"never-export-this-secret").unwrap();
    let first = f.workspace.create_catalog_backup(None).unwrap();
    choose(&f.workspace, content.id, "exclude");
    let second = f.workspace.create_catalog_backup(None).unwrap();
    assert_ne!(first.id, second.id);
    let check = f.workspace.verify_catalog_backup(&first.path).unwrap();
    assert_eq!((check.contents, check.decisions), (1, 1));
    assert_eq!(check.captures, 1);
    let snapshot = Connection::open_with_flags(
        Path::new(&first.path).join("catalog.sqlite"),
        OpenFlags::SQLITE_OPEN_READ_ONLY,
    )
    .unwrap();
    assert_eq!(
        snapshot
            .query_row("SELECT value FROM preservation", [], |r| r
                .get::<_, String>(0))
            .unwrap(),
        "preserve"
    );
    assert_eq!(
        snapshot
            .query_row("SELECT name FROM library_tags", [], |r| r
                .get::<_, String>(0))
            .unwrap(),
        "Pássaros"
    );
    let text = fs::read_to_string(Path::new(&first.path).join("organization.ndjson")).unwrap();
    assert!(!text.contains("never-export-this-secret"));
    let records = text
        .lines()
        .map(|s| serde_json::from_str::<serde_json::Value>(s).unwrap())
        .collect::<Vec<_>>();
    assert!(records
        .iter()
        .any(|r| r["table"] == "library_capture_tags" && r["data"]["tag_id"] == tag));
    assert_eq!(
        fs::read_dir(&first.path)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.path().extension().is_some_and(|s| s == "jpg"))
            .count(),
        0
    );
    assert_eq!(f.workspace.catalog_backups().unwrap().len(), 2);
}
#[test]
fn changed_package_is_rejected_without_touching_live_catalog_or_sources() {
    let f = Fixture::new();
    let (source, root) = f.source("card", &[("a.jpg", b"unchanged")]);
    f.scan(&source);
    let backup = f.workspace.create_catalog_backup(None).unwrap();
    fs::write(
        Path::new(&backup.path).join("organization.ndjson"),
        b"changed",
    )
    .unwrap();
    assert!(f
        .workspace
        .verify_catalog_backup(&backup.path)
        .unwrap_err()
        .contains("hash"));
    assert_eq!(f.workspace.status().unwrap().unwrap().contents, 1);
    assert_eq!(fs::read(root.join("a.jpg")).unwrap(), b"unchanged");
}
#[test]
fn external_exports_are_new_packages_and_never_written_into_sources() {
    let f = Fixture::new();
    let (_, source) = f.source("card", &[("a.jpg", b"original")]);
    assert!(f
        .workspace
        .create_catalog_backup(Some(source.to_str().unwrap()))
        .is_err());
    assert_eq!(fs::read_dir(&source).unwrap().count(), 1);
    let export = f.root.join("export");
    fs::create_dir(&export).unwrap();
    let package = f
        .workspace
        .create_catalog_backup(Some(export.to_str().unwrap()))
        .unwrap();
    assert!(Path::new(&package.path).starts_with(fs::canonicalize(&export).unwrap()));
    assert!(f.workspace.catalog_backups().unwrap().is_empty());
    assert!(f.workspace.verify_catalog_backup(&package.path).is_ok());
}
#[cfg(windows)]
#[test]
fn drive_client_import_is_protected_and_is_not_account_authorization() {
    let f = Fixture::new();
    assert!(!f.workspace.drive_setup().unwrap().app_configured);
    let input = f.root.join("desktop.json");
    fs::write(&input,br#"{"installed":{"client_id":"1234567890-application.apps.googleusercontent.com","client_secret":"fixture-client-secret"}}"#).unwrap();
    let state = f
        .workspace
        .import_drive_client(input.to_str().unwrap())
        .unwrap();
    assert!(state.app_configured);
    assert!(!state.account_authorized);
    let cipher = fs::read(f.workspace.root.join("credentials/drive-client.dpapi")).unwrap();
    assert!(!cipher
        .windows(b"fixture-client-secret".len())
        .any(|v| v == b"fixture-client-secret"));
    let backup = f.workspace.create_catalog_backup(None).unwrap();
    assert!(!Path::new(&backup.path).join("credentials").exists());
    let json = serde_json::to_string(&state).unwrap();
    assert!(!json.contains("secret") && !json.contains("clientId"));
}
