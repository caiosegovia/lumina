use super::super::{
    drive_auth::{Account, Http, Session},
    drive_setup::Client,
};
use super::*;
#[path = "catalog_remote_tests.rs"]
mod catalog_remote_cases;
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    sync::atomic::{AtomicBool, Ordering},
    sync::{Arc, Mutex as Guard},
};
#[path = "cleanup_tests.rs"]
mod cleanup_cases;
#[path = "integrity_cloud_tests.rs"]
mod integrity_cases;
#[path = "drive_recovery_tests.rs"]
mod recovery_cases;
#[derive(Default)]
struct ServerState {
    next: u64,
    files: HashMap<String, serde_json::Value>,
    data: HashMap<String, Vec<u8>>,
    uploads: HashMap<String, (serde_json::Value, Vec<u8>)>,
    lose_once: bool,
    omit_hash: bool,
    corrupt_hash: bool,
    ranges: Vec<u64>,
    gets: usize,
    change_version: bool,
    download_ranges: Vec<u64>,
    media_reads: usize,
    drop_download_at: Option<u64>,
    corrupt_download: bool,
    corrupt_download_id: Option<String>,
    wrong_download_range: bool,
}
struct Server {
    url: String,
    state: Arc<Guard<ServerState>>,
    stop: Arc<AtomicBool>,
    worker: Option<std::thread::JoinHandle<()>>,
}
impl Drop for Server {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(worker) = self.worker.take() {
            worker.join().unwrap();
        }
    }
}
type MockRequest = (String, String, HashMap<String, String>, Vec<u8>);
fn request(stream: &mut TcpStream) -> Option<MockRequest> {
    stream.set_read_timeout(Some(Duration::from_secs(3))).ok()?;
    let mut bytes = Vec::new();
    let mut buffer = [0u8; 8192];
    let mut needed = usize::MAX;
    let mut boundary = 0;
    loop {
        let n = stream.read(&mut buffer).ok()?;
        if n == 0 {
            return None;
        }
        bytes.extend_from_slice(&buffer[..n]);
        if bytes.len() > 9 * 1024 * 1024 {
            return None;
        }
        if let Some(i) = bytes.windows(4).position(|s| s == b"\r\n\r\n") {
            boundary = i + 4;
            let head = std::str::from_utf8(&bytes[..i]).ok()?;
            let len = head
                .lines()
                .find_map(|s| {
                    s.split_once(':')
                        .filter(|(k, _)| k.eq_ignore_ascii_case("content-length"))
                        .map(|(_, v)| v.trim().parse::<usize>().ok())
                })
                .flatten()
                .unwrap_or(0);
            needed = boundary + len;
        }
        if bytes.len() >= needed {
            break;
        }
    }
    let head = std::str::from_utf8(&bytes[..boundary - 4]).ok()?;
    let mut lines = head.split("\r\n");
    let parts = lines.next()?.split(' ').collect::<Vec<_>>();
    let headers = lines
        .filter_map(|s| s.split_once(':'))
        .map(|(k, v)| (k.to_ascii_lowercase(), v.trim().to_owned()))
        .collect();
    Some((
        parts[0].into(),
        parts[1].into(),
        headers,
        bytes[boundary..].to_vec(),
    ))
}
fn respond(stream: &mut TcpStream, status: u16, headers: &[(&str, String)], body: &[u8]) {
    let mut head=format!("HTTP/1.1 {status} Test\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n",body.len());
    for (k, v) in headers {
        head.push_str(&format!("{k}: {v}\r\n"));
    }
    head.push_str("\r\n");
    stream.write_all(head.as_bytes()).unwrap();
    stream.write_all(body).unwrap();
    // Finish the HTTP connection gracefully on Windows; dropping a socket with
    // unread bytes can abort a concurrent client before it sees the response.
    let _ = stream.shutdown(std::net::Shutdown::Write);
    let _ = stream.set_read_timeout(Some(Duration::from_millis(200)));
    let mut remaining = Vec::new();
    let _ = stream.read_to_end(&mut remaining);
}
impl Server {
    fn new() -> Self {
        let listener = TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0)).unwrap();
        listener.set_nonblocking(true).unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let base = url.clone();
        let state = Arc::new(Guard::new(ServerState::default()));
        let store = state.clone();
        let stop = Arc::new(AtomicBool::new(false));
        let cancelled = stop.clone();
        let worker = std::thread::spawn(move || {
            while !cancelled.load(Ordering::SeqCst) {
                let (mut stream, _) = match listener.accept() {
                    Ok(s) => s,
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        std::thread::sleep(Duration::from_millis(5));
                        continue;
                    }
                    Err(e) => panic!("{e}"),
                };
                // Accepted sockets inherit the listener's nonblocking mode on
                // Windows. Read the complete request instead of dropping it
                // when a header or upload chunk arrives in multiple packets.
                stream.set_nonblocking(false).unwrap();
                let Some((method, path, headers, body)) = request(&mut stream) else {
                    continue;
                };
                assert_eq!(
                    headers.get("authorization").map(String::as_str),
                    Some("Bearer fixture-access")
                );
                let url = reqwest::Url::parse(&format!("{base}{path}")).unwrap();
                let route = url.path();
                let query = url.query_pairs().collect::<HashMap<_, _>>();
                let mut state = store.lock().unwrap();
                let mut status = 200;
                let mut response_headers = Vec::new();
                let mut binary = None;
                let value = match (method.as_str(), route) {
                    ("GET", "/about") => {
                        serde_json::json!({"user":{"permissionId":"account-qa","displayName":"QA"},"storageQuota":{"limit":"1000000000","usage":"0"}})
                    }
                    ("GET", "/files/generateIds") => {
                        state.next += 1;
                        serde_json::json!({"ids":[format!("remote-{}",state.next)]})
                    }
                    ("POST", "/files") => {
                        let mut data: serde_json::Value = serde_json::from_slice(&body).unwrap();
                        let id = data["id"].as_str().unwrap().to_owned();
                        if state.files.contains_key(&id) {
                            status = 409;
                            serde_json::json!({"error":"exists"})
                        } else {
                            data["size"] = "0".into();
                            data["version"] = "1".into();
                            state.files.insert(id.clone(), data.clone());
                            state.data.insert(id, Vec::new());
                            data
                        }
                    }
                    ("POST", "/upload") => {
                        let data: serde_json::Value = serde_json::from_slice(&body).unwrap();
                        let id = data["id"].as_str().unwrap().to_owned();
                        if state.files.contains_key(&id) {
                            status = 409;
                            serde_json::json!({"error":"exists"})
                        } else {
                            state.uploads.insert(id.clone(), (data, Vec::new()));
                            response_headers
                                .push(("Location", format!("{base}/upload?upload_id={id}")));
                            serde_json::json!({})
                        }
                    }
                    ("PUT", "/upload") => {
                        let id = query["upload_id"].to_string();
                        let range = &headers["content-range"];
                        if range.starts_with("bytes */") {
                            if let Some(data) = state.files.get(&id) {
                                data.clone()
                            } else {
                                let len = state.uploads.get(&id).unwrap().1.len();
                                status = 308;
                                if len > 0 {
                                    response_headers
                                        .push(("Range", format!("bytes=0-{}", len - 1)));
                                }
                                serde_json::json!({})
                            }
                        } else {
                            let (span, total) = range
                                .strip_prefix("bytes ")
                                .unwrap()
                                .split_once('/')
                                .unwrap();
                            let (start, end) = span.split_once('-').unwrap();
                            let start = start.parse::<usize>().unwrap();
                            let end = end.parse::<usize>().unwrap();
                            let total = total.parse::<usize>().unwrap();
                            state.ranges.push(start as u64);
                            let entry = state.uploads.get_mut(&id).unwrap();
                            assert_eq!(entry.1.len(), start);
                            assert_eq!(body.len(), end - start + 1);
                            entry.1.extend_from_slice(&body);
                            if state.lose_once {
                                state.lose_once = false;
                                continue;
                            }
                            if end + 1 == total {
                                let (mut metadata, bytes) = state.uploads.remove(&id).unwrap();
                                metadata["size"] = total.to_string().into();
                                metadata["version"] = "1".into();
                                if !state.omit_hash {
                                    metadata["sha256Checksum"] = if state.corrupt_hash {
                                        "0".repeat(64)
                                    } else {
                                        format!("{:x}", Sha256::digest(&bytes))
                                    }
                                    .into();
                                }
                                state.files.insert(id.clone(), metadata.clone());
                                state.data.insert(id, bytes);
                                metadata
                            } else {
                                status = 308;
                                response_headers.push(("Range", format!("bytes=0-{end}")));
                                serde_json::json!({})
                            }
                        }
                    }
                    ("GET", route) if route.starts_with("/files/") => {
                        let id = route.trim_start_matches("/files/");
                        if query.get("alt").is_some_and(|v| v == "media") {
                            state.media_reads += 1;
                            binary = state.data.get(id).cloned();
                            if state.corrupt_download
                                || state.corrupt_download_id.as_deref() == Some(id)
                            {
                                if let Some(bytes) = binary.as_mut() {
                                    if let Some(first) = bytes.first_mut() {
                                        *first ^= 1;
                                    }
                                }
                            }
                            if binary.is_none() {
                                status = 404;
                            } else if let Some(range) = headers.get("range") {
                                let (start, end) = range
                                    .strip_prefix("bytes=")
                                    .unwrap()
                                    .split_once('-')
                                    .unwrap();
                                let start = start.parse::<usize>().unwrap();
                                let end = end.parse::<usize>().unwrap();
                                let all = binary.take().unwrap();
                                assert!(start <= end && end < all.len());
                                state.download_ranges.push(start as u64);
                                status = 206;
                                response_headers.push((
                                    "Content-Range",
                                    if state.wrong_download_range {
                                        format!("bytes {}-{end}/{}", start + 1, all.len())
                                    } else {
                                        format!("bytes {start}-{end}/{}", all.len())
                                    },
                                ));
                                let mut bytes = all[start..=end].to_vec();
                                if state.corrupt_download
                                    || state.corrupt_download_id.as_deref() == Some(id)
                                {
                                    bytes[0] ^= 0xff;
                                }
                                if state.drop_download_at == Some(start as u64) {
                                    state.drop_download_at = None;
                                    bytes.truncate(bytes.len() / 2);
                                }
                                binary = Some(bytes);
                            }
                            serde_json::json!({})
                        } else {
                            if state
                                .files
                                .get(id)
                                .is_some_and(|v| v["mimeType"] == "application/octet-stream")
                            {
                                state.gets += 1;
                                if state.change_version && state.gets >= 2 {
                                    state.files.get_mut(id).unwrap()["version"] = "2".into();
                                }
                            }
                            if let Some(data) = state.files.get(id) {
                                data.clone()
                            } else {
                                status = 404;
                                serde_json::json!({"error":"missing"})
                            }
                        }
                    }
                    _ => panic!("Unexpected request {method} {path}"),
                };
                drop(state);
                let bytes = binary.unwrap_or_else(|| serde_json::to_vec(&value).unwrap());
                respond(&mut stream, status, &response_headers, &bytes);
            }
        });
        Self {
            url,
            state,
            stop,
            worker: Some(worker),
        }
    }
}
fn connect(f: &Fixture) {
    f.workspace
        .write_drive_secret(
            "drive-client.dpapi",
            &Client {
                client_id: "fixture.apps.googleusercontent.com".into(),
                client_secret: "fixture-client".into(),
            },
        )
        .unwrap();
    f.workspace
        .write_drive_secret(
            "drive-session.dpapi",
            &Session {
                client_id: "fixture.apps.googleusercontent.com".into(),
                access_token: "fixture-access".into(),
                refresh_token: "fixture-refresh".into(),
                expires_at: Utc::now().timestamp() + 3600,
                account: Account {
                    id: "account-qa".into(),
                    name: "QA".into(),
                    total: Some(1000000000),
                    used: Some(0),
                    checked_at: now(),
                },
                invalidated: false,
            },
        )
        .unwrap();
}
fn seed(bytes: &[u8]) -> (Fixture, String, i64) {
    let f = Fixture::new();
    let (source, _) = f.source("card", &[("photo.jpg", bytes)]);
    f.scan(&source);
    let id = f.workspace.contents(None, 0, false).unwrap().items[0].id;
    choose(&f.workspace, id, "preserve");
    let archive = f.root.join("archive");
    fs::create_dir(&archive).unwrap();
    f.workspace
        .register_archive(archive.to_str().unwrap(), "QA")
        .unwrap();
    let plan = f.workspace.create_plan(Some(&source)).unwrap();
    f.workspace.execute_plan(&plan);
    f.workspace.start_plan(&plan, true).unwrap();
    f.workspace.execute_plan(&plan);
    connect(&f);
    (f, source, id)
}
fn prepare(f: &Fixture, source: &str) -> String {
    let id = f.workspace.create_drive_run(Some(source)).unwrap();
    f.workspace.execute_drive_run(&id);
    assert_eq!(f.workspace.drive_runs().unwrap()[0].state, "ready");
    id
}
fn work(f: &Fixture, id: &str, http: &Http) {
    f.workspace
        .drive_work_with_http(id, &CancellationToken::default(), http)
        .unwrap();
    *f.workspace.active.lock().unwrap() = None;
}

#[test]
fn cloud_requires_approval_and_verifies_bytes_without_duplicate_files() {
    let (f, source, content) = seed(b"test original bytes");
    let server = Server::new();
    let http = Http::for_test(&server.url);
    let id = prepare(&f, &source);
    assert!(f.workspace.start_drive_run(&id, false).is_err());
    assert!(server.state.lock().unwrap().files.is_empty());
    f.workspace.start_drive_run(&id, true).unwrap();
    work(&f, &id, &http);
    let run = &f.workspace.drive_runs().unwrap()[0];
    assert_eq!(
        (&run.state, run.verified, run.acknowledged),
        (&"completed".to_owned(), 1, 19)
    );
    assert_eq!(
        f.scalar("SELECT COUNT(*) FROM drive_files WHERE verified_at IS NOT NULL"),
        1
    );
    let files = server.state.lock().unwrap().files.len();
    let id = prepare(&f, &source);
    f.workspace.start_drive_run(&id, true).unwrap();
    work(&f, &id, &http);
    assert_eq!(f.workspace.drive_runs().unwrap()[0].state, "completed");
    assert_eq!(server.state.lock().unwrap().files.len(), files);
    assert_eq!(
        f.workspace.drive_run_items(&id, 0).unwrap().items[0]
            .content
            .id,
        content
    );
}
#[test]
fn lost_response_resumes_at_remote_offset_and_does_not_repeat_confirmed_chunk() {
    let bytes = (0..700000).map(|i| (i % 251) as u8).collect::<Vec<_>>();
    let (f, source, _) = seed(&bytes);
    let server = Server::new();
    server.state.lock().unwrap().lose_once = true;
    let http = Http::for_test(&server.url);
    let id = prepare(&f, &source);
    f.workspace.start_drive_run(&id, true).unwrap();
    work(&f, &id, &http);
    assert_eq!(f.workspace.drive_runs().unwrap()[0].state, "incomplete");
    assert_eq!(
        f.scalar("SELECT COUNT(*) FROM drive_files WHERE verified_at IS NOT NULL"),
        0
    );
    f.workspace.start_drive_run(&id, false).unwrap();
    work(&f, &id, &http);
    assert_eq!(f.workspace.drive_runs().unwrap()[0].state, "completed");
    let state = server.state.lock().unwrap();
    assert_eq!(state.ranges, vec![0, 262144, 524288]);
    assert!(state.data.values().any(|v| v == &bytes));
}
#[test]
fn missing_remote_hash_reads_bytes_but_mismatched_hash_or_changed_version_never_verifies() {
    for (omit, corrupt, changed, success) in [
        (true, false, false, true),
        (false, true, false, false),
        (false, false, true, false),
    ] {
        let (f, source, _) = seed(b"independent bytes");
        let server = Server::new();
        {
            let mut s = server.state.lock().unwrap();
            s.omit_hash = omit;
            s.corrupt_hash = corrupt;
            s.change_version = changed;
        }
        let http = Http::for_test(&server.url);
        let id = prepare(&f, &source);
        f.workspace.start_drive_run(&id, true).unwrap();
        work(&f, &id, &http);
        assert_eq!(
            f.scalar("SELECT COUNT(*) FROM drive_files WHERE verified_at IS NOT NULL"),
            if success { 1 } else { 0 }
        );
        assert_eq!(
            f.workspace.drive_runs().unwrap()[0].state,
            if success { "completed" } else { "incomplete" }
        );
        if !success {
            let items = f.workspace.drive_run_items(&id, 0).unwrap();
            let error = items.items[0].last_error.as_deref().unwrap();
            assert!(
                if corrupt {
                    error.contains("SHA-256")
                } else {
                    error.contains("mudou durante")
                },
                "Unexpected verification failure: {error}"
            );
        }
    }
}
#[test]
fn account_changes_stale_choices_and_empty_selection_cannot_upload() {
    let (f, source, content) = seed(b"account test");
    let id = prepare(&f, &source);
    choose(&f.workspace, content, "exclude");
    assert!(f.workspace.start_drive_run(&id, true).is_err());
    let empty = prepare(&f, &source);
    assert!(f.workspace.start_drive_run(&empty, true).is_err());
    choose(&f.workspace, content, "preserve");
    let id = prepare(&f, &source);
    let mut session = f
        .workspace
        .read_drive_secret::<Session>("drive-session.dpapi")
        .unwrap()
        .unwrap();
    session.account.id = "another-account".into();
    f.workspace
        .write_drive_secret("drive-session.dpapi", &session)
        .unwrap();
    assert!(f.workspace.start_drive_run(&id, true).is_err());
}
#[test]
fn migration_from_v6_preserves_organization_and_rolls_back_on_conflict() {
    let (f, _, _) = seed(b"schema");
    let conn = f.workspace.open().unwrap();
    conn.execute_batch("DROP TABLE version_tags;DROP TABLE version_albums;DROP TRIGGER burst_metadata_update;DROP TABLE burst_signals;DROP TABLE burst_rejections;DROP TABLE video_job_items;DROP TABLE video_jobs;DROP TABLE video_profiles;DROP TABLE catalog_backup_files;DROP TABLE catalog_backup_runs;DROP TABLE catalog_backup_settings;DROP TABLE visual_crop_hashes;DROP TABLE visual_pair_evidence;DROP TRIGGER retirement_members;DROP TRIGGER retirement_metadata;DROP TRIGGER retirement_insert;DROP TRIGGER retirement_update;DROP TRIGGER retirement_delete;DROP TABLE version_retirements;ALTER TABLE cleanup_entries DROP COLUMN replacement_id;ALTER TABLE cleanup_entries DROP COLUMN approval_id;DROP TABLE task_notice_attempts;DROP TABLE task_notices;DROP TABLE integrity_items;DROP TABLE integrity_runs;DROP TABLE integrity_receipts;DROP TABLE maintenance_settings;DROP INDEX idx_recovery_completed;DROP TABLE adoption_items;DROP TABLE adoption_runs;DROP TABLE metadata_history;DROP TABLE metadata_overrides;DROP TABLE metadata_bases;DROP TABLE takeout_sidecars;DROP TABLE discovery_tasks;DROP TABLE discovery_runs;DROP TABLE cleanup_proofs;DROP TABLE cleanup_entries;DROP TABLE cleanup_runs;DROP TABLE recovery_items; DROP TABLE recovery_runs; DROP TABLE drive_run_items;DROP TABLE drive_runs;DROP TABLE drive_files;DROP TABLE drive_folders;PRAGMA user_version=6;").unwrap();
    drop(conn);
    assert!(f.workspace.status().unwrap().is_some());
    assert_eq!(f.scalar("PRAGMA user_version"), i64::from(SCHEMA_VERSION));
    assert_eq!(f.scalar("SELECT COUNT(*) FROM archive_files"), 1);
    let conn = f.workspace.open().unwrap();
    conn.execute_batch("DROP TABLE version_tags;DROP TABLE version_albums;DROP TRIGGER burst_metadata_update;DROP TABLE burst_signals;DROP TABLE burst_rejections;DROP TABLE video_job_items;DROP TABLE video_jobs;DROP TABLE video_profiles;DROP TABLE catalog_backup_files;DROP TABLE catalog_backup_runs;DROP TABLE catalog_backup_settings;DROP TABLE visual_crop_hashes;DROP TABLE visual_pair_evidence;DROP TRIGGER retirement_members;DROP TRIGGER retirement_metadata;DROP TRIGGER retirement_insert;DROP TRIGGER retirement_update;DROP TRIGGER retirement_delete;DROP TABLE version_retirements;ALTER TABLE cleanup_entries DROP COLUMN replacement_id;ALTER TABLE cleanup_entries DROP COLUMN approval_id;DROP TABLE task_notice_attempts;DROP TABLE task_notices;DROP TABLE integrity_items;DROP TABLE integrity_runs;DROP TABLE integrity_receipts;DROP TABLE maintenance_settings;DROP INDEX idx_recovery_completed;DROP TABLE adoption_items;DROP TABLE adoption_runs;DROP TABLE metadata_history;DROP TABLE metadata_overrides;DROP TABLE metadata_bases;DROP TABLE takeout_sidecars;DROP TABLE discovery_tasks;DROP TABLE discovery_runs;DROP TABLE cleanup_proofs;DROP TABLE cleanup_entries;DROP TABLE cleanup_runs;DROP TABLE recovery_items; DROP TABLE recovery_runs; DROP TABLE drive_run_items;DROP TABLE drive_runs;DROP TABLE drive_files;DROP TABLE drive_folders;CREATE TABLE drive_folders(broken TEXT);PRAGMA user_version=6;").unwrap();
    assert!(f.workspace.status().is_err());
    assert_eq!(
        conn.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        6
    );
}
