use super::*;
#[test]
fn integrity_rechecks_cloud_bytes_with_readback_and_recovers_after_connecting() {
    let (f, source, content) = seed(b"integrity remote bytes");
    let server = Server::new();
    let http = Http::for_test(&server.url);
    let upload = prepare(&f, &source);
    f.workspace.start_drive_run(&upload, true).unwrap();
    work(&f, &upload, &http);
    let run = |id: &str| {
        f.workspace
            .integrity_work(id, &CancellationToken::default(), &http)
            .unwrap();
        *f.workspace.active.lock().unwrap() = None;
    };
    let remote: String = f
        .workspace
        .open()
        .unwrap()
        .query_row(
            "SELECT remote_id FROM drive_files WHERE content_id=?1",
            [content],
            |r| r.get(0),
        )
        .unwrap();
    let hash = review::content(&f.workspace.open().unwrap(), content)
        .unwrap()
        .sha256;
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
    let id = f.workspace.create_integrity(true, false).unwrap().unwrap();
    run(&id);
    let status = f.workspace.maintenance_status().unwrap();
    assert_eq!(status.runs[0].remote_verified, 1);
    assert_eq!(status.runs[0].state, "completed");
    assert!(server.state.lock().unwrap().media_reads > 0);
    server.state.lock().unwrap().files.get_mut(&remote).unwrap()["sha256Checksum"] =
        serde_json::json!("0".repeat(64));
    let id = f.workspace.create_integrity(true, false).unwrap().unwrap();
    run(&id);
    let status = f.workspace.maintenance_status().unwrap();
    assert_eq!(status.runs[0].verified, 1);
    assert_eq!(status.runs[0].remote_pending, 1);
    assert_eq!(status.runs[0].state, "incomplete");
    // A run started without a connected account can bind one on explicit resume.
    f.workspace
        .open()
        .unwrap()
        .execute(
            "UPDATE integrity_runs SET account_id=NULL WHERE id=?1",
            [&id],
        )
        .unwrap();
    server.state.lock().unwrap().files.get_mut(&remote).unwrap()["sha256Checksum"] =
        serde_json::json!(hash);
    f.workspace.resume_integrity(&id).unwrap();
    run(&id);
    assert_eq!(
        f.workspace.maintenance_status().unwrap().runs[0].remote_verified,
        1
    );
    assert_eq!(
        f.workspace.integrity_items(&id, 0).unwrap().items[0]
            .content
            .id,
        content
    );
}
