//! Opt-in integration tests against generated, git-ignored local media.
//! No existing application profile or original sample is opened for writing.
use crate::{catalog, engine, models::LibraryConfig, process::CancellationToken, storage, sync};
use chrono::Utc;
use rusqlite::params;
use serde_json::{json, Value};
use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
};
use uuid::Uuid;

struct Fixture {
    root: PathBuf,
    manifest: Value,
    run: PathBuf,
    cfg: LibraryConfig,
}

#[test]
#[ignore = "requires private generated fixtures and isolated profile"]
fn generated_media_global_catalog_compares_sources_without_centralizing() {
    let f = Fixture::open("global-inventory");
    let workspace = crate::global_catalog::Workspace::new(&f.run.join("global-profile"));
    workspace.create().unwrap();
    for name in ["source-a", "source-b", "source-c"] {
        let path = f.file(&format!("sources/{name}"));
        let source = workspace
            .register_source(path.to_str().unwrap(), name)
            .unwrap();
        let run = workspace.prepare_run(&source, None).unwrap();
        workspace.execute(&run);
    }
    let status = workspace.status().unwrap().unwrap();
    // Binary identity keeps invalid files too; validation is a separate record.
    assert_eq!(status.sources, 3);
    assert_eq!(status.contents, 14);
    assert_eq!(status.occurrences, 23);
    assert_eq!(status.duplicate_groups, 6);
    assert_eq!(status.additional_copies, 9);
    let contents = workspace.contents(None, 0, false).unwrap().items;
    assert_eq!(
        contents
            .iter()
            .filter(|c| c.media_state.as_deref() == Some("invalid"))
            .count(),
        2
    );
    assert_eq!(
        contents
            .iter()
            .filter(|c| c.preview_state.as_deref() == Some("ready"))
            .count(),
        12
    );
    let find = |content: &str| {
        let sha = storage::sha256(&f.content(content)).unwrap();
        contents.iter().find(|c| c.sha256 == sha).unwrap().id
    };
    let original = workspace.prepare_preview(find("photo-original")).unwrap();
    assert_eq!(original.kind.as_deref(), Some("image"));
    assert!(original
        .inspection
        .fields
        .iter()
        .any(|field| field.key == "width"));
    let small = workspace.prepare_preview(find("photo-small")).unwrap();
    assert!(small
        .inspection
        .fields
        .iter()
        .any(|field| field.key == "width" && field.value == 1280));
    let date_conflict = workspace
        .prepare_preview(find("photo-date-conflict"))
        .unwrap();
    assert!(date_conflict.inspection.fields.iter().any(
        |field| field.key == "capturedAt" && field.value.as_str().unwrap().starts_with("2030-")
    ));
    let video = workspace.prepare_preview(find("video-original")).unwrap();
    assert_eq!(video.kind.as_deref(), Some("video"));
    assert_eq!(video.inspection.state, "sample_decoded");
    assert!(video
        .inspection
        .fields
        .iter()
        .any(|field| field.key == "codec"));
    let ticket = video.ticket.unwrap();
    let request = tauri::http::Request::builder()
        .uri(format!("http://lumina-global.localhost/video/{ticket}"))
        .header("Range", "bytes=0-127")
        .body(vec![])
        .unwrap();
    let response = workspace.media_response(&request);
    assert_eq!(response.status(), 206);
    assert_eq!(response.body().len(), 128);
    assert_eq!(
        response.body(),
        &fs::read(f.content("video-original")).unwrap()[..128]
    );
    workspace.release_preview(&ticket).unwrap();
    assert_eq!(workspace.media_response(&request).status(), 404);
    let traversal = tauri::http::Request::builder()
        .uri("http://lumina-global.localhost/preview/../../secret")
        .body(vec![])
        .unwrap();
    assert_eq!(workspace.media_response(&traversal).status(), 404);
    assert!(workspace
        .sources()
        .unwrap()
        .iter()
        .all(|s| s.run.as_ref().unwrap().state == "completed"));
    let conn =
        catalog::open(&Path::new(&f.cfg.master_path).join(".lumina/catalog.sqlite")).unwrap();
    assert_eq!(
        conn.query_row("SELECT COUNT(*) FROM assets", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        0
    );
    let a = workspace
        .register_source(f.file("sources/source-a").to_str().unwrap(), "source-a")
        .unwrap();
    let repeat = workspace.prepare_run(&a, None).unwrap();
    workspace.execute(&repeat);
    let after = workspace.status().unwrap().unwrap();
    assert_eq!(
        (after.contents, after.occurrences, after.additional_copies),
        (14, 23, 9)
    );
    let mut cursor = 0;
    loop {
        let page = workspace.index_review(cursor).unwrap();
        assert_eq!(page.skipped, 0);
        match page.next {
            Some(next) => cursor = next,
            None => break,
        }
    }
    let candidates = workspace.review(find("photo-original"), 0, None).unwrap();
    assert_eq!((candidates.indexed, candidates.eligible), (10, 10));
    for label in [
        "photo-small",
        "photo-recompressed",
        "photo-metadata",
        "photo-date-conflict",
    ] {
        assert!(
            candidates
                .related
                .items
                .iter()
                .any(|r| r.content.id == find(label)),
            "missing candidate: {label}"
        );
    }
    assert!(candidates
        .related
        .items
        .iter()
        .all(|r| r.decision == "pending" && r.relation.is_none()));
    let decide = |id, value: &str| {
        workspace
            .change_review(crate::global_catalog::review::Change {
                expected_revision: workspace.review(id, 0, None).unwrap().revision,
                content_id: id,
                decision: Some(value.into()),
                other_id: None,
                relation: None,
            })
            .unwrap()
    };
    decide(find("photo-original"), "preserve");
    decide(find("photo-small"), "exclude");
    let linked = workspace
        .change_review(crate::global_catalog::review::Change {
            expected_revision: workspace
                .review(find("photo-original"), 0, None)
                .unwrap()
                .revision,
            content_id: find("photo-original"),
            decision: None,
            other_id: Some(find("photo-edited")),
            relation: Some("linked".into()),
        })
        .unwrap();
    assert_eq!(
        workspace
            .review(find("photo-edited"), 0, Some(find("photo-original")))
            .unwrap()
            .comparison_relation
            .as_deref(),
        Some("linked")
    );
    assert_eq!(
        workspace
            .review(find("photo-edited"), 0, None)
            .unwrap()
            .decision,
        "pending"
    );
    workspace
        .undo_review(find("photo-original"), linked)
        .unwrap();
    assert!(workspace
        .review(find("photo-original"), 0, Some(find("photo-edited")))
        .unwrap()
        .comparison_relation
        .is_none());
    let candidate_report = serde_json::to_value(&candidates.related.items).unwrap();
    drop(workspace);
    let reopened = crate::global_catalog::Workspace::new(&f.run.join("global-profile"));
    assert_eq!(
        reopened
            .review(find("photo-original"), 0, None)
            .unwrap()
            .decision,
        "preserve"
    );
    assert_eq!(
        reopened
            .review(find("photo-small"), 0, None)
            .unwrap()
            .decision,
        "exclude"
    );
    assert_eq!(
        reopened
            .review_history(find("photo-original"), 0)
            .unwrap()
            .items
            .len(),
        3
    );
    f.verify_sources_unchanged();
    f.report(json!({"test":"global-before-centralization","passed":true,"contents":14,"locations":23,"exactGroups":6,"additionalCopies":9,"copiedAssets":0,"invalidMedia":2,"thumbnails":12,"photoPreview":"verified","videoRange":"verified","reviewPersistence":"verified","reviewUndo":"verified","visualCandidates":candidate_report,"remoteProtection":"not_evaluated"}));
}

impl Fixture {
    fn open(label: &str) -> Self {
        let manifest_path = fs::canonicalize(
            std::env::var_os("LUMINA_FIXTURE_MANIFEST")
                .expect("Set LUMINA_FIXTURE_MANIFEST to a generated manifest"),
        )
        .unwrap();
        let artifacts = fs::canonicalize(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .parent()
                .unwrap()
                .join("artifacts/media-test-cases"),
        )
        .unwrap();
        assert!(manifest_path.starts_with(&artifacts));
        let root = manifest_path.parent().unwrap().to_path_buf();
        let manifest: Value = serde_json::from_slice(&fs::read(&manifest_path).unwrap()).unwrap();
        assert_eq!(manifest["schema"], "lumina-generated-media-v1");
        let profile = fs::canonicalize(
            std::env::var_os("LUMINA_DATA_DIR").expect("An isolated LUMINA_DATA_DIR is required"),
        )
        .unwrap();
        assert!(profile.starts_with(&root));
        let run = root
            .join("native-runs")
            .join(format!("{label}-{}", Uuid::new_v4()));
        let master = run.join("master");
        let backup = run.join("replica");
        fs::create_dir_all(master.join(".lumina")).unwrap();
        fs::create_dir_all(&backup).unwrap();
        let cfg = LibraryConfig {
            id: Uuid::new_v4().to_string(),
            name: label.into(),
            master_path: master.to_string_lossy().into(),
            backup_path: backup.to_string_lossy().into(),
            created_at: Utc::now().to_rfc3339(),
        };
        catalog::open(&master.join(".lumina/catalog.sqlite")).unwrap();
        Self {
            root,
            manifest,
            run,
            cfg,
        }
    }

    fn file(&self, relative: &str) -> PathBuf {
        let path = fs::canonicalize(self.root.join(relative)).unwrap();
        assert!(path.starts_with(&self.root));
        path
    }

    fn content(&self, id: &str) -> PathBuf {
        let record = self.manifest["files"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["contentId"] == id && r["kind"] == "media")
            .unwrap();
        self.file(record["path"].as_str().unwrap())
    }

    fn working_copy(&self, source: &Path, relative: &str) -> PathBuf {
        let destination = self.run.join(relative);
        assert!(destination.starts_with(&self.run));
        assert!(!destination.exists());
        fs::create_dir_all(destination.parent().unwrap()).unwrap();
        assert!(fs::canonicalize(destination.parent().unwrap())
            .unwrap()
            .starts_with(fs::canonicalize(&self.run).unwrap()));
        fs::copy(source, &destination).unwrap();
        destination
    }

    fn verify_sources_unchanged(&self) {
        for record in self.manifest["files"].as_array().unwrap() {
            let path = self.file(record["path"].as_str().unwrap());
            assert_eq!(
                storage::sha256(&path).unwrap(),
                record["sha256"].as_str().unwrap(),
                "generated input changed: {}",
                path.display()
            );
        }
        for seed in self.manifest["seeds"].as_array().unwrap() {
            assert_eq!(
                storage::sha256(Path::new(seed["path"].as_str().unwrap())).unwrap(),
                seed["sha256"].as_str().unwrap(),
                "original seed changed"
            );
        }
    }

    fn report(&self, result: Value) {
        fs::write(
            self.run.join("result.json"),
            serde_json::to_vec_pretty(&result).unwrap(),
        )
        .unwrap();
        println!(
            "MEDIA_FIXTURE_RESULT={}",
            self.run.join("result.json").display()
        );
    }
}

#[test]
#[ignore = "requires private generated fixtures and isolated profile"]
fn generated_media_source_preview_rejects_changed_bytes_and_handles_offline_sources() {
    let f = Fixture::open("global-preview-revalidation");
    let working = f.working_copy(&f.content("photo-original"), "working-media/photo.jpg");
    let workspace = crate::global_catalog::Workspace::new(&f.run.join("preview-profile"));
    workspace.create().unwrap();
    let source = workspace
        .register_source(working.parent().unwrap().to_str().unwrap(), "Working card")
        .unwrap();
    let run = workspace.prepare_run(&source, None).unwrap();
    workspace.execute(&run);
    let content = workspace
        .contents(Some(&source), 0, false)
        .unwrap()
        .items
        .remove(0);
    let preview = workspace.prepare_preview(content.id).unwrap();
    assert_eq!(preview.kind.as_deref(), Some("image"));
    fs::write(&working, b"different bytes at the same location").unwrap();
    let changed = workspace.prepare_preview(content.id).unwrap();
    assert!(changed.kind.is_none());
    assert!(changed.unavailable_reason.unwrap().contains("mudou"));
    assert!(!changed.inspection.fields.is_empty());
    let offline = f.run.join("offline-working-media");
    assert!(fs::canonicalize(working.parent().unwrap())
        .unwrap()
        .starts_with(fs::canonicalize(&f.run).unwrap()));
    assert!(offline.starts_with(&f.run));
    fs::rename(working.parent().unwrap(), &offline).unwrap();
    // Metadata must survive a disconnected source even if its disposable
    // thumbnail cache has been evicted.
    let cache = f
        .run
        .join("preview-profile/Lumina/global-catalog/cache/source-v1");
    let thumbnail = crate::media::thumbnail_path(&cache, &content.sha256);
    assert!(fs::canonicalize(thumbnail.parent().unwrap())
        .unwrap()
        .starts_with(fs::canonicalize(&f.run).unwrap()));
    fs::remove_file(thumbnail).unwrap();
    let disconnected = workspace.prepare_preview(content.id).unwrap();
    assert!(disconnected.kind.is_none());
    assert!(disconnected.unavailable_reason.is_some());
    assert!(!disconnected.inspection.fields.is_empty());
    f.verify_sources_unchanged();
    f.report(json!({"test":"source-preview-revalidation","passed":true,"changedContentBlocked":true,"offlinePreviewUnavailable":true,"evictedThumbnailHandled":true,"historicalMetadataRetained":true}));
}

#[test]
#[ignore = "requires private generated fixtures and isolated profile"]
fn generated_media_pipeline_deduplicates_renamed_copies_and_preserves_variants() {
    let f = Fixture::open("pipeline");
    let source = f.file(f.manifest["sourceRoot"].as_str().unwrap());
    let expected = &f.manifest["expected"];
    let summary = engine::analyze(&f.cfg, source.to_str().unwrap(), "Generated sources").unwrap();
    assert_eq!(
        summary.discovered,
        expected["mediaFiles"].as_i64().unwrap() + expected["invalidFiles"].as_i64().unwrap()
    );
    assert_eq!(
        summary.new_files,
        expected["uniqueValidContents"].as_i64().unwrap()
    );
    assert_eq!(
        summary.duplicates,
        expected["exactDuplicateOccurrences"].as_i64().unwrap()
    );
    assert_eq!(summary.invalid, expected["invalidFiles"].as_i64().unwrap());
    assert_eq!(
        summary.excluded,
        expected["excludedFiles"].as_i64().unwrap()
    );
    let resumed = engine::analyze_with_job(
        &f.cfg,
        source.to_str().unwrap(),
        "Generated sources",
        Some(&summary.job_id),
    )
    .unwrap();
    assert_eq!(resumed.new_files, summary.new_files);
    assert_eq!(resumed.duplicates, summary.duplicates);
    let db = Path::new(&f.cfg.master_path).join(".lumina/catalog.sqlite");
    let conn = catalog::open(&db).unwrap();
    let items: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM job_items WHERE job_id=?1",
            [&summary.job_id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(items, summary.discovered);
    drop(conn);
    engine::consolidate(&f.cfg, &summary.job_id).unwrap();
    let conn = catalog::open(&db).unwrap();
    let mut query = conn.prepare("SELECT hash,master_path FROM assets").unwrap();
    let assets: Vec<(String, String)> = query
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    assert_eq!(assets.len() as i64, summary.new_files);
    let expected_hashes: HashSet<_> = f.manifest["files"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["kind"] == "media" && r["path"].as_str().unwrap().starts_with("sources/"))
        .map(|r| r["sha256"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(
        assets
            .iter()
            .map(|(hash, _)| hash.clone())
            .collect::<HashSet<_>>(),
        expected_hashes
    );
    for (hash, path) in &assets {
        assert!(fs::canonicalize(path)
            .unwrap()
            .starts_with(fs::canonicalize(&f.cfg.master_path).unwrap()));
        assert_eq!(&storage::sha256(Path::new(path)).unwrap(), hash);
    }
    let occurrences: i64 = conn
        .query_row("SELECT COUNT(*) FROM occurrences", [], |r| r.get(0))
        .unwrap();
    assert_eq!(occurrences, expected["mediaFiles"].as_i64().unwrap());
    let verified: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM backup_entries WHERE state='verified'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(verified, 0, "physical import cannot imply verified backup");
    drop(query);
    drop(conn);
    // A later source containing only a renamed known copy creates no new asset.
    let later = engine::analyze(
        &f.cfg,
        f.file("sessions/new-source").to_str().unwrap(),
        "Later source",
    )
    .unwrap();
    assert_eq!(later.new_files, 0);
    assert_eq!(later.duplicates, 1);
    engine::consolidate(&f.cfg, &later.job_id).unwrap();
    let conn = catalog::open(&db).unwrap();
    let final_count: i64 = conn
        .query_row("SELECT COUNT(*) FROM assets", [], |r| r.get(0))
        .unwrap();
    assert_eq!(final_count, summary.new_files);
    f.verify_sources_unchanged();
    f.report(json!({"test":"pipeline","passed":true,"analysis":summary,"resumed":resumed,"uniqueAssets":final_count,"originalSeedsUnchanged":true,"semanticGrouping":"not asserted; this test exercises native binary identity and copying"}));
}

#[test]
#[ignore = "requires private generated fixtures and isolated profile"]
fn generated_media_separate_sources_reuse_already_centralized_contents() {
    let f = Fixture::open("sequential-sources");
    let mut results = Vec::new();
    let mut expected_total = 0;
    for (source, new_files, duplicates, invalid, excluded) in [
        ("source-a", 3, 1, 0, 0),
        ("source-b", 4, 3, 2, 1),
        ("source-c", 5, 5, 0, 0),
    ] {
        let path = f.file(&format!("sources/{source}"));
        let summary = engine::analyze(&f.cfg, path.to_str().unwrap(), source).unwrap();
        assert_eq!(summary.new_files, new_files, "new files in {source}");
        assert_eq!(summary.duplicates, duplicates, "duplicates in {source}");
        assert_eq!(summary.invalid, invalid);
        assert_eq!(summary.excluded, excluded);
        engine::consolidate(&f.cfg, &summary.job_id).unwrap();
        expected_total += new_files;
        let conn =
            catalog::open(&Path::new(&f.cfg.master_path).join(".lumina/catalog.sqlite")).unwrap();
        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM assets", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, expected_total);
        results.push(serde_json::to_value(summary).unwrap());
    }
    let repeat = engine::analyze(
        &f.cfg,
        f.file("sources/source-a").to_str().unwrap(),
        "source-a",
    )
    .unwrap();
    assert_eq!(repeat.new_files, 0);
    assert_eq!(repeat.duplicates, 4);
    engine::consolidate(&f.cfg, &repeat.job_id).unwrap();
    let conn =
        catalog::open(&Path::new(&f.cfg.master_path).join(".lumina/catalog.sqlite")).unwrap();
    let assets: i64 = conn
        .query_row("SELECT COUNT(*) FROM assets", [], |r| r.get(0))
        .unwrap();
    assert_eq!(assets, 12);
    let occurrences: i64 = conn
        .query_row("SELECT COUNT(*) FROM occurrences", [], |r| r.get(0))
        .unwrap();
    assert_eq!(occurrences, 21);
    f.verify_sources_unchanged();
    f.report(json!({"test":"sequential_sources","passed":true,"sources":results,"repeat":repeat,"uniqueAssets":assets,"occurrences":occurrences,"scope":"prior source is consolidated before next source; global pre-centralization catalog is not asserted","originalSeedsUnchanged":true}));
}

#[test]
#[ignore = "requires private generated fixtures and isolated profile"]
fn generated_media_same_name_collision_keeps_both_contents() {
    let f = Fixture::open("collision");
    let first = f.working_copy(&f.content("photo-original"), "collision-a/IGUAL.jpg");
    let second = f.working_copy(&f.content("photo-metadata"), "collision-b/IGUAL.jpg");
    assert_ne!(
        storage::sha256(&first).unwrap(),
        storage::sha256(&second).unwrap()
    );
    for (path, label) in [(&first, "First"), (&second, "Second")] {
        let summary =
            engine::analyze(&f.cfg, path.parent().unwrap().to_str().unwrap(), label).unwrap();
        assert_eq!(summary.new_files, 1);
        engine::consolidate(&f.cfg, &summary.job_id).unwrap();
    }
    let conn =
        catalog::open(&Path::new(&f.cfg.master_path).join(".lumina/catalog.sqlite")).unwrap();
    let mut query = conn
        .prepare("SELECT hash,master_path FROM assets ORDER BY master_path")
        .unwrap();
    let assets: Vec<(String, String)> = query
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    assert_eq!(assets.len(), 2);
    assert_ne!(assets[0].1, assets[1].1);
    assert!(assets.iter().any(|(_, path)| Path::new(path)
        .file_name()
        .unwrap()
        .to_string_lossy()
        .starts_with("IGUAL-")));
    for (hash, path) in &assets {
        assert_eq!(&storage::sha256(Path::new(path)).unwrap(), hash);
    }
    f.verify_sources_unchanged();
    f.report(json!({"test":"same_name_collision","passed":true,"assets":assets,"originalSeedsUnchanged":true}));
}

#[test]
#[ignore = "requires private generated fixtures and isolated profile"]
fn generated_media_reused_card_and_offline_source_preserve_inventory() {
    let f = Fixture::open("card");
    let photo = f.working_copy(
        &f.file("sessions/card-v1/DCIM/IMG_0001.jpg"),
        "card/DCIM/IMG_0001.jpg",
    );
    let card = photo.parent().unwrap().parent().unwrap();
    let initial = engine::analyze(&f.cfg, card.to_str().unwrap(), "Reusable card").unwrap();
    engine::consolidate(&f.cfg, &initial.job_id).unwrap();
    let token = CancellationToken::default();
    let one = sync::run(
        &f.cfg,
        &sync::queue(&f.cfg, &initial.source_id).unwrap(),
        &token,
    )
    .unwrap();
    assert_eq!(one.duplicates, 1);
    let two = sync::run(
        &f.cfg,
        &sync::queue(&f.cfg, &initial.source_id).unwrap(),
        &token,
    )
    .unwrap();
    assert_eq!(two.present, 1);
    assert!(fs::canonicalize(&photo)
        .unwrap()
        .starts_with(fs::canonicalize(&f.run).unwrap()));
    fs::copy(f.file("sessions/card-v2/DCIM/IMG_0001.jpg"), &photo).unwrap();
    let known = f.working_copy(
        &f.file("sessions/card-v2/DCIM/conhecida-renomeada.jpg"),
        "card/DCIM/conhecida-renomeada.jpg",
    );
    let three = sync::run(
        &f.cfg,
        &sync::queue(&f.cfg, &initial.source_id).unwrap(),
        &token,
    )
    .unwrap();
    assert_eq!(three.changed, 1);
    assert_eq!(three.duplicates, 1);
    let conn =
        catalog::open(&Path::new(&f.cfg.master_path).join(".lumina/catalog.sqlite")).unwrap();
    let observed: String = conn
        .query_row(
            "SELECT hash FROM source_inventory WHERE source_id=?1 AND path=?2",
            params![initial.source_id, photo.to_string_lossy()],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(observed, storage::sha256(&photo).unwrap());
    assert!(fs::canonicalize(&known)
        .unwrap()
        .starts_with(fs::canonicalize(&f.run).unwrap()));
    fs::remove_file(&known).unwrap();
    let four = sync::run(
        &f.cfg,
        &sync::queue(&f.cfg, &initial.source_id).unwrap(),
        &token,
    )
    .unwrap();
    assert_eq!(four.missing, 1);
    let before: i64 = conn
        .query_row("SELECT COUNT(*) FROM jobs", [], |r| r.get(0))
        .unwrap();
    let offline = f.run.join("card-offline");
    assert!(fs::canonicalize(card)
        .unwrap()
        .starts_with(fs::canonicalize(&f.run).unwrap()));
    assert!(offline.parent().unwrap() == f.run && !offline.exists());
    fs::rename(card, &offline).unwrap();
    assert!(sync::queue(&f.cfg, &initial.source_id).is_err());
    let after: i64 = conn
        .query_row("SELECT COUNT(*) FROM jobs", [], |r| r.get(0))
        .unwrap();
    assert_eq!(before, after, "offline source must not start a job");
    fs::rename(&offline, card).unwrap();
    let rows: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM source_inventory WHERE source_id=?1",
            [&initial.source_id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(rows, 2);
    f.verify_sources_unchanged();
    f.report(json!({"test":"reused_card","passed":true,"first":one,"unchanged":two,"changed":three,"removed":four,"offlineCreatedNoJob":true,"originalSeedsUnchanged":true}));
}
