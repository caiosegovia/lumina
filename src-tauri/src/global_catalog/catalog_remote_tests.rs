use super::*;
use crate::global_catalog::backup_service::Settings;
fn configure(f: &Fixture) {
    connect(f);
    f.workspace
        .set_backup_settings(Settings {
            enabled: true,
            interval_hours: 24,
            retention_count: 3,
            remote: true,
        })
        .unwrap();
}
#[test]
fn remote_catalog_upload_resumes_without_duplicates_and_manifest_is_last() {
    let f = Fixture::new();
    configure(&f);
    let server = Server::new();
    let http = Ok(Http::for_test(&server.url));
    server.state.lock().unwrap().lose_once = true;
    let id = f.workspace.begin_catalog_backup(false).unwrap().unwrap();
    f.workspace.execute_catalog_backup_with(&id, &http);
    assert_eq!(
        f.workspace.backup_service_status().unwrap().runs[0].state,
        "incomplete"
    );
    assert_eq!(
        f.scalar("SELECT COUNT(*) FROM catalog_backup_files WHERE name='manifest.json'"),
        0
    );
    let path = f.workspace.backup_service_status().unwrap().runs[0]
        .path
        .clone()
        .unwrap();
    f.workspace.resume_catalog_backup(&id).unwrap();
    f.workspace.execute_catalog_backup_with(&id, &http);
    let status = f.workspace.backup_service_status().unwrap();
    let run = &status.runs[0];
    assert_eq!(run.state, "completed", "{:?}", run.last_error);
    assert_eq!(run.verified, 5);
    assert_eq!(run.path.as_deref(), Some(path.as_str()));
    let state = server.state.lock().unwrap();
    assert_eq!(
        state
            .files
            .values()
            .filter(|f| f["appProperties"]["luminaRole"] == "catalog")
            .count(),
        5
    );
    assert!(state.ranges.iter().any(|&offset| offset > 0));
    assert_eq!(f.scalar("SELECT COUNT(*) FROM drive_files"), 0);
}
#[test]
fn catalog_remote_requires_real_hash_or_stream_and_rejects_modified_provider_bytes() {
    for corrupt in [false, true] {
        let f = Fixture::new();
        configure(&f);
        let server = Server::new();
        {
            let mut s = server.state.lock().unwrap();
            s.omit_hash = true;
            s.corrupt_download = corrupt;
        }
        let id = f.workspace.begin_catalog_backup(false).unwrap().unwrap();
        f.workspace
            .execute_catalog_backup_with(&id, &Ok(Http::for_test(&server.url)));
        let s = f.workspace.backup_service_status().unwrap();
        assert_eq!(
            s.runs[0].state,
            if corrupt { "incomplete" } else { "completed" }
        );
        assert!(server.state.lock().unwrap().media_reads > 0);
        if corrupt {
            assert_eq!(
                f.scalar("SELECT COUNT(*) FROM catalog_backup_files WHERE verified_at IS NOT NULL"),
                0
            );
            assert_eq!(
                f.scalar("SELECT COUNT(*) FROM catalog_backup_files WHERE name='manifest.json'"),
                0
            );
        }
    }
}
#[test]
fn changing_google_account_does_not_redirect_existing_catalog_jobs() {
    let f = Fixture::new();
    configure(&f);
    let id = f.workspace.begin_catalog_backup(false).unwrap().unwrap();
    let mut session = f
        .workspace
        .read_drive_secret::<Session>("drive-session.dpapi")
        .unwrap()
        .unwrap();
    session.account.id = "different-account".into();
    f.workspace
        .write_drive_secret("drive-session.dpapi", &session)
        .unwrap();
    let server = Server::new();
    f.workspace
        .execute_catalog_backup_with(&id, &Ok(Http::for_test(&server.url)));
    let s = f.workspace.backup_service_status().unwrap();
    assert_eq!(s.runs[0].state, "incomplete");
    assert_eq!(s.runs[0].account_id.as_deref(), Some("account-qa"));
    assert!(server.state.lock().unwrap().files.is_empty());
    assert!(Path::new(s.runs[0].path.as_ref().unwrap()).exists());
}
