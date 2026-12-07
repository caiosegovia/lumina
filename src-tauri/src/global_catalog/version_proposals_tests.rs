use super::*;
fn metadata(f: &Fixture, id: i64, width: i64, height: i64, software: Option<&str>, family: &str) {
    let mut fields = vec![];
    for (key, value) in [
        ("width", serde_json::json!(width)),
        ("height", serde_json::json!(height)),
        ("capturedAt", serde_json::json!("2023-01-01T12:00:00Z")),
        ("model", serde_json::json!("DJI Mini 2")),
    ] {
        fields.push(serde_json::json!({"key":key,"label":key,"value":value,"source":"fixture","estimated":false}));
    }
    if let Some(s) = software {
        fields.push(serde_json::json!({"key":"software","label":"Software","value":s,"source":"fixture","estimated":false}));
    }
    let json=serde_json::json!({"version":1,"family":family,"state":"decoded","validationTool":"fixture","validationDetail":"fixture","metadataState":"extracted","previewState":"unavailable","fields":fields,"tools":[],"warnings":[],"inspectedAt":"now","occurrenceId":0}).to_string();
    f.workspace.open().unwrap().execute("INSERT INTO content_media VALUES(?1,1,?2,'decoded','unavailable',?3,'now') ON CONFLICT(content_id) DO UPDATE SET report_json=excluded.report_json,family=excluded.family",params![id,family,json]).unwrap();
}
fn pair() -> (Fixture, i64, i64, PathBuf) {
    let f = Fixture::new();
    let (source, _) = f.source(
        "card",
        &[("reduced.jpg", b"reduced"), ("original.jpg", b"original")],
    );
    f.scan(&source);
    let contents = f.workspace.contents(None, 0, false).unwrap().items;
    let old = contents
        .iter()
        .find(|c| c.filename == "reduced.jpg")
        .unwrap()
        .id;
    let new = contents
        .iter()
        .find(|c| c.filename == "original.jpg")
        .unwrap()
        .id;
    metadata(&f, old, 1000, 750, None, "photo");
    metadata(&f, new, 4000, 3000, None, "photo");
    relate(&f.workspace, old, new, "linked");
    choose(&f.workspace, old, "preserve");
    choose(&f.workspace, new, "preserve");
    let root = f.root.join("archive");
    fs::create_dir(&root).unwrap();
    fs::write(root.join("original.jpg"), b"original").unwrap();
    let volume = f
        .workspace
        .register_archive(root.to_str().unwrap(), "Acervo")
        .unwrap();
    f.workspace
        .open()
        .unwrap()
        .execute(
            "INSERT INTO archive_files VALUES(?1,?2,'original.jpg',?3)",
            params![new, volume, now()],
        )
        .unwrap();
    (f, old, new, root)
}

fn thumbnail(f: &Fixture, id: i64, image: &image::DynamicImage) {
    let content = review::content(&f.workspace.open().unwrap(), id).unwrap();
    let root = f
        .workspace
        .root
        .join("cache")
        .join(format!("source-v{}", crate::source_media::CACHE_VERSION));
    let path = crate::media::thumbnail_path(&root, &content.sha256);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    image
        .save_with_format(path, image::ImageFormat::Png)
        .unwrap();
}

fn visual_pattern() -> image::DynamicImage {
    image::DynamicImage::ImageRgb8(image::RgbImage::from_fn(160, 120, |x, y| {
        image::Rgb([
            (x * 255 / 160) as u8,
            (y * 255 / 120) as u8,
            ((x / 16 * 25 + y / 12 * 11) % 255) as u8,
        ])
    }))
}

#[test]
fn cached_crop_and_color_evidence_block_individual_and_batch_replacement() {
    for classification in ["possible_crop", "color_change"] {
        let (f, old, new, _) = pair();
        let original = visual_pattern();
        let altered = if classification == "possible_crop" {
            original.crop_imm(16, 12, 128, 96)
        } else {
            let mut treated = original.to_rgb8();
            for p in treated.pixels_mut() {
                for c in &mut p.0 {
                    *c = (*c as f64 * 0.6 + 50.0) as u8;
                }
            }
            image::DynamicImage::ImageRgb8(treated)
        };
        thumbnail(&f, old, &altered);
        thumbnail(&f, new, &original);
        let proposal = f.workspace.version_proposal(old, new).unwrap();
        assert_eq!(
            proposal.visual.as_ref().unwrap().classification,
            classification
        );
        assert!(!proposal.can_replace);
        assert!(f
            .workspace
            .replace_version(proposal.revision, old, new, true)
            .is_err());
        let queue = f.workspace.curation_queue(None, 0, "edits").unwrap();
        assert_eq!(queue.items.len(), 1);
        assert!(!queue.items[0].requires_visual_confirmation);
        assert!(queue.items[0]
            .effects
            .iter()
            .all(|e| e.decision != "exclude"));
        assert_eq!(
            f.workspace.review(old, 0, None).unwrap().decision,
            "preserve"
        );
    }
}

#[test]
fn newly_compared_crop_invalidates_an_earlier_batch_without_changing_choices() {
    let (f, old, new, _) = pair();
    let queue = f.workspace.curation_queue(None, 0, "resolution").unwrap();
    let capture = queue.items[0].capture_id;
    let earlier = f.workspace.curation_preview(None, &[capture]).unwrap();
    assert_eq!(earlier.retire, 1);
    let original = visual_pattern();
    thumbnail(&f, old, &original.crop_imm(16, 12, 128, 96));
    thumbnail(&f, new, &original);
    f.workspace.version_proposal(old, new).unwrap();
    assert!(f
        .workspace
        .approve_curation(curation_queue::Approval {
            expected_revision: earlier.revision,
            source_id: None,
            capture_ids: vec![capture],
            signature: earlier.signature,
            visually_confirmed: true,
        })
        .is_err());
    assert_eq!(
        f.workspace.review(old, 0, None).unwrap().decision,
        "preserve"
    );
    assert_eq!(f.scalar("SELECT COUNT(*) FROM version_retirements"), 0);
}

#[test]
fn schema_thirteen_migration_keeps_decisions_and_rolls_back_a_conflict() {
    const DOWNGRADE: &str = "DROP TABLE version_tags;DROP TABLE version_albums;DROP TRIGGER burst_metadata_update;DROP TABLE burst_signals;DROP TABLE burst_rejections;DROP TABLE video_job_items;DROP TABLE video_jobs;DROP TABLE video_profiles;DROP TABLE catalog_backup_files;DROP TABLE catalog_backup_runs;DROP TABLE catalog_backup_settings;DROP TABLE visual_crop_hashes;
        DROP TABLE visual_pair_evidence;
        DROP TRIGGER retirement_members; DROP TRIGGER retirement_metadata;
        DROP TABLE version_retirements;
        ALTER TABLE cleanup_entries DROP COLUMN replacement_id;
        ALTER TABLE cleanup_entries DROP COLUMN approval_id;
        PRAGMA user_version=13;";
    for conflict in [false, true] {
        let (f, old, new, root) = pair();
        let before = f.workspace.review(old, 0, None).unwrap().revision;
        let conn = f.workspace.open().unwrap();
        conn.execute_batch(DOWNGRADE).unwrap();
        if conflict {
            conn.execute_batch("CREATE TABLE visual_crop_hashes(conflict INTEGER)")
                .unwrap();
            assert!(f.workspace.status().is_err());
            assert_eq!(
                conn.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
                    .unwrap(),
                13
            );
            assert_eq!(conn.query_row("SELECT COUNT(*) FROM sqlite_master WHERE name IN('version_retirements','visual_pair_evidence')", [], |r| r.get::<_, i64>(0)).unwrap(), 0);
            assert_eq!(conn.query_row("SELECT COUNT(*) FROM pragma_table_info('cleanup_entries') WHERE name IN('replacement_id','approval_id')", [], |r| r.get::<_, i64>(0)).unwrap(), 0);
        } else {
            assert_eq!(f.workspace.status().unwrap().unwrap().contents, 2);
            assert_eq!(f.scalar("PRAGMA user_version"), i64::from(SCHEMA_VERSION));
            assert_eq!(f.workspace.review(old, 0, None).unwrap().revision, before);
            assert_eq!(
                f.workspace.review(old, 0, None).unwrap().decision,
                "preserve"
            );
            assert_eq!(
                f.workspace.review(new, 0, None).unwrap().decision,
                "preserve"
            );
        }
        assert_eq!(fs::read(root.join("original.jpg")).unwrap(), b"original");
        assert_eq!(
            fs::read(f.root.join("card/reduced.jpg")).unwrap(),
            b"reduced"
        );
    }
}

#[test]
fn replacement_checks_primary_and_updates_capture_atomically_with_undo() {
    let (f, old, new, root) = pair();
    let before = f.workspace.capture(old, 0, 0).unwrap();
    let p = f.workspace.version_proposal(old, new).unwrap();
    assert!(p.can_replace);
    assert_eq!(p.preferred, Some(new));
    assert!(f
        .workspace
        .replace_version(p.revision, old, new, false)
        .is_err());
    let rev = f
        .workspace
        .replace_version(p.revision, old, new, true)
        .unwrap();
    assert_eq!(
        f.workspace.review(old, 0, None).unwrap().decision,
        "exclude"
    );
    assert_eq!(
        f.workspace.review(new, 0, None).unwrap().decision,
        "preserve"
    );
    assert_eq!(f.workspace.capture(old, 0, 0).unwrap().preferred, new);
    assert_eq!(
        fs::read(f.root.join("card/reduced.jpg")).unwrap(),
        b"reduced"
    );
    assert_eq!(fs::read(root.join("original.jpg")).unwrap(), b"original");
    f.workspace.undo_review(new, rev).unwrap();
    assert_eq!(
        f.workspace.review(old, 0, None).unwrap().decision,
        "preserve"
    );
    assert_eq!(
        f.workspace.capture(old, 0, 0).unwrap().preferred,
        before.preferred
    );
    assert_eq!(
        f.workspace.review_history(old, 0).unwrap().items[1].kind,
        "version_replacement"
    );
}
#[test]
fn editor_raw_crop_and_distinct_capture_never_get_a_replacement_proposal() {
    let (f, old, new, _) = pair();
    for (software, family, width, height) in [
        (
            Some("Adobe Photoshop Lightroom Classic"),
            "photo",
            4000,
            3000,
        ),
        (None, "raw", 4000, 3000),
        (None, "photo", 4000, 2500),
    ] {
        metadata(&f, new, width, height, software, family);
        let p = f.workspace.version_proposal(old, new).unwrap();
        assert!(!p.can_replace);
        assert!(f
            .workspace
            .replace_version(p.revision, old, new, true)
            .is_err());
    }
    metadata(&f, new, 4000, 3000, None, "photo");
    relate(&f.workspace, old, new, "separate");
    assert!(!f.workspace.version_proposal(old, new).unwrap().can_replace);
}
#[test]
fn missing_primary_changed_primary_stale_revision_and_metadata_loss_are_blocked() {
    let (f, old, new, root) = pair();
    let p = f.workspace.version_proposal(old, new).unwrap();
    choose(&f.workspace, new, "pending");
    assert!(f
        .workspace
        .replace_version(p.revision, old, new, true)
        .is_err());
    choose(&f.workspace, new, "preserve");
    fs::write(root.join("original.jpg"), b"corrupt!").unwrap();
    let p = f.workspace.version_proposal(old, new).unwrap();
    assert!(f
        .workspace
        .replace_version(p.revision, old, new, true)
        .is_err());
    fs::write(root.join("original.jpg"), b"original").unwrap();
    let conn = f.workspace.open().unwrap();
    let mut report: serde_json::Value = serde_json::from_str(
        &conn
            .query_row(
                "SELECT report_json FROM content_media WHERE content_id=?1",
                [old],
                |r| r.get::<_, String>(0),
            )
            .unwrap(),
    )
    .unwrap();
    report["fields"].as_array_mut().unwrap().push(serde_json::json!({"key":"latitude","label":"GPS","value":-23.5,"estimated":false,"source":"fixture"}));
    conn.execute(
        "UPDATE content_media SET report_json=?2 WHERE content_id=?1",
        params![old, report.to_string()],
    )
    .unwrap();
    let p = f.workspace.version_proposal(old, new).unwrap();
    assert!(!p.can_replace);
    assert!(p.cautions.iter().any(|r| r.contains("metadados ausentes")));
    metadata(&f, old, 1000, 750, None, "photo");
    conn.execute("DELETE FROM archive_files WHERE content_id=?1", [new])
        .unwrap();
    let p = f.workspace.version_proposal(old, new).unwrap();
    assert_eq!(p.preferred, Some(new));
    assert!(!p.can_replace);
    assert!(p.cautions.iter().any(|r| r.contains("centralize")));
}

#[test]
fn explained_batch_replacement_is_atomic_freshly_verified_and_reversible() {
    let (f, old, new, root) = pair();
    let (source, _) = f.source("extra-card", &[("extra.jpg", b"extra")]);
    f.scan(&source);
    let queue = f.workspace.curation_queue(None, 0, "all").unwrap();
    let replacement = queue
        .items
        .iter()
        .find(|i| i.reason == "resolution")
        .unwrap();
    assert!(replacement.requires_visual_confirmation);
    assert_eq!(replacement.cover, Some(new));
    let ids = queue.items.iter().map(|i| i.capture_id).collect::<Vec<_>>();
    let p = f.workspace.curation_preview(None, &ids).unwrap();
    assert_eq!((p.preserve, p.retire), (1, 1));
    let approval = |visual| curation_queue::Approval {
        expected_revision: p.revision,
        source_id: None,
        capture_ids: ids.clone(),
        signature: p.signature.clone(),
        visually_confirmed: visual,
    };
    assert!(f.workspace.approve_curation(approval(false)).is_err());
    fs::write(root.join("original.jpg"), b"corrupt!").unwrap();
    assert!(f.workspace.approve_curation(approval(true)).is_err());
    assert_eq!(
        f.workspace.review(old, 0, None).unwrap().decision,
        "preserve"
    );
    assert_eq!(
        f.scalar("SELECT COUNT(*) FROM preservation WHERE value='preserve'"),
        2
    );
    fs::write(root.join("original.jpg"), b"original").unwrap();
    let rev = f.workspace.approve_curation(approval(true)).unwrap();
    assert_eq!(
        f.workspace.review(old, 0, None).unwrap().decision,
        "exclude"
    );
    assert_eq!(f.workspace.capture(old, 0, 0).unwrap().preferred, new);
    f.workspace.undo_review(new, rev).unwrap();
    assert_eq!(
        f.workspace.review(old, 0, None).unwrap().decision,
        "preserve"
    );
    assert_eq!(
        f.scalar("SELECT COUNT(*) FROM preservation WHERE value='preserve'"),
        2
    );
    assert_eq!(
        fs::read(f.root.join("card/reduced.jpg")).unwrap(),
        b"reduced"
    );
}

#[test]
fn editor_and_raw_queues_never_offer_retirement_and_exclusions_stay_explicit() {
    let (f, old, new, _) = pair();
    for (software, family, reason) in [
        (Some("Adobe Lightroom"), "photo", "edits"),
        (None, "raw", "complementary"),
    ] {
        metadata(&f, new, 4000, 3000, software, family);
        let queue = f.workspace.curation_queue(None, 0, reason).unwrap();
        assert_eq!(queue.items.len(), 1);
        assert!(!queue.items[0].requires_visual_confirmation);
        assert!(queue.items[0].cover.is_none());
        choose(&f.workspace, new, "pending");
        let p = f
            .workspace
            .curation_preview(None, &[queue.items[0].capture_id])
            .unwrap();
        assert_eq!((p.preserve, p.retire), (1, 0));
        choose(&f.workspace, new, "preserve");
    }
    choose(&f.workspace, old, "exclude");
    let queue = f.workspace.curation_queue(None, 0, "all").unwrap();
    assert!(queue.items[0].effects.is_empty());
    assert_eq!(queue.items[0].already_excluded, 1);
}

fn edit_report(f: &Fixture, id: i64, edit: impl FnOnce(&mut serde_json::Value)) {
    let conn = f.workspace.open().unwrap();
    let json: String = conn
        .query_row(
            "SELECT report_json FROM content_media WHERE content_id=?1",
            [id],
            |r| r.get(0),
        )
        .unwrap();
    let mut value: serde_json::Value = serde_json::from_str(&json).unwrap();
    edit(&mut value);
    conn.execute(
        "UPDATE content_media SET report_json=?2 WHERE content_id=?1",
        params![id, value.to_string()],
    )
    .unwrap();
}
fn gps(f: &Fixture, id: i64, lat: f64, lon: f64) {
    edit_report(f, id, |v| {
        let fields = v["fields"].as_array_mut().unwrap();
        fields.retain(|f| f["key"] != "latitude" && f["key"] != "longitude");
        for (key, value) in [("latitude", lat), ("longitude", lon)] {
            fields.push(serde_json::json!({"key":key,"label":key,"value":value,"source":"GPS fixture","estimated":false}));
        }
    });
}
fn merge_change(p: &metadata_merge::Proposal, keys: &[&str]) -> metadata_merge::Change {
    metadata_merge::Change {
        expected_revision: p.revision,
        target: p.target.id,
        donor: p.donor.id,
        fields: keys.iter().map(|s| (*s).into()).collect(),
        signature: p.signature.clone(),
    }
}
#[test]
fn metadata_reconciliation_explains_conflicts_keeps_provenance_indexes_and_originals_and_can_undo()
{
    let (f, old, new, root) = pair();
    gps(&f, old, 0.0, -46.6);
    edit_report(&f, new, |v| {
        for field in v["fields"].as_array_mut().unwrap() {
            if field["key"] == "model" {
                field["value"] = "DJI Mini 3".into();
            }
        }
    });
    let raw = version_proposals::report(&f.workspace.open().unwrap(), new)
        .unwrap()
        .unwrap()
        .raw_exif;
    let p = f.workspace.metadata_merge_proposal(new, old).unwrap();
    assert!(p.fields.iter().find(|f| f.key == "model").unwrap().conflict);
    assert!(
        p.fields
            .iter()
            .find(|f| f.key == "location")
            .unwrap()
            .suggested
    );
    assert!(!p
        .fields
        .iter()
        .any(|f| ["software", "width", "height"].contains(&f.key.as_str())));
    let rev = f
        .workspace
        .merge_metadata(merge_change(&p, &["location", "model"]))
        .unwrap();
    let merged = f
        .workspace
        .inspect_content(new, &CancellationToken::default())
        .unwrap();
    assert_eq!(merged.raw_exif, raw);
    assert!(merged
        .fields
        .iter()
        .any(|f| f.key == "latitude" && f.value == 0.0 && f.source.contains(&format!("#{}", old))));
    assert_eq!(
        f.workspace
            .library_options()
            .unwrap()
            .devices
            .iter()
            .find(|d| d.model == "DJI Mini 2")
            .unwrap()
            .model,
        "DJI Mini 2"
    );
    assert_eq!(f.scalar(&format!("SELECT COUNT(*) FROM content_search WHERE content_id={new} AND latitude=0 AND longitude=-46.6")),1);
    assert_eq!(
        f.scalar(&format!(
            "SELECT COUNT(*) FROM media_signals WHERE content_id={new} AND camera LIKE '%mini 2%'"
        )),
        1
    );
    assert_eq!(fs::read(root.join("original.jpg")).unwrap(), b"original");
    let revision = f.workspace.undo_metadata_merge(new, rev).unwrap();
    assert!(revision > rev);
    let restored = f
        .workspace
        .inspect_content(new, &CancellationToken::default())
        .unwrap();
    assert!(!restored.fields.iter().any(|f| f.key == "latitude"));
    assert!(restored
        .fields
        .iter()
        .any(|f| f.key == "model" && f.value == "DJI Mini 3"));
    assert!(f.workspace.undo_metadata_merge(new, revision).is_err());
    assert_eq!(
        f.workspace.metadata_state(new).unwrap().history[0].field,
        "reconciled_undo"
    );
}
#[test]
fn reconciliation_rejects_stale_evidence_unlinked_captures_and_unoffered_fields() {
    let (f, old, new, _) = pair();
    gps(&f, old, -23.5, -46.6);
    let p = f.workspace.metadata_merge_proposal(new, old).unwrap();
    assert!(f
        .workspace
        .merge_metadata(merge_change(&p, &["software"]))
        .is_err());
    assert_eq!(f.scalar("SELECT COUNT(*) FROM metadata_overrides"), 0);
    gps(&f, old, -22.0, -46.6);
    assert!(f
        .workspace
        .merge_metadata(merge_change(&p, &["location"]))
        .unwrap_err()
        .contains("mudaram"));
    let p = f.workspace.metadata_merge_proposal(new, old).unwrap();
    choose(&f.workspace, new, "pending");
    assert!(f
        .workspace
        .merge_metadata(merge_change(&p, &["location"]))
        .is_err());
    relate(&f.workspace, old, new, "separate");
    assert!(f.workspace.metadata_merge_proposal(new, old).is_err());
    assert_eq!(f.scalar("SELECT COUNT(*) FROM metadata_overrides"), 0);
}
#[test]
fn manual_metadata_takes_precedence_and_merge_undo_restores_previous_overlay() {
    let (f, old, new, _) = pair();
    gps(&f, old, -23.5, -46.6);
    let p = f.workspace.metadata_merge_proposal(new, old).unwrap();
    f.workspace
        .merge_metadata(merge_change(&p, &["location"]))
        .unwrap();
    gps(&f, old, -22.0, -45.0);
    let p = f.workspace.metadata_merge_proposal(new, old).unwrap();
    assert!(
        p.fields
            .iter()
            .find(|f| f.key == "location")
            .unwrap()
            .conflict
    );
    let rev = f
        .workspace
        .merge_metadata(merge_change(&p, &["location"]))
        .unwrap();
    f.workspace.undo_metadata_merge(new, rev).unwrap();
    let report = f
        .workspace
        .inspect_content(new, &CancellationToken::default())
        .unwrap();
    assert!(report
        .fields
        .iter()
        .any(|f| f.key == "latitude" && f.value == -23.5));
    let rev = f.workspace.metadata_state(new).unwrap().revision;
    f.workspace
        .change_metadata(metadata_edits::Change {
            expected_revision: rev,
            content_id: new,
            field: "location".into(),
            value: Some(serde_json::json!({"latitude":-20.0,"longitude":-44.0})),
        })
        .unwrap();
    let p = f.workspace.metadata_merge_proposal(new, old).unwrap();
    assert!(!p.fields.iter().any(|f| f.key == "location"));
    assert!(p.manual_fields.contains(&"location".into()));
    let report = f
        .workspace
        .inspect_content(new, &CancellationToken::default())
        .unwrap();
    assert!(report
        .fields
        .iter()
        .any(|f| f.key == "latitude" && f.value == -20.0 && f.source.contains("manual")));
    let rev = f.workspace.metadata_state(new).unwrap().revision;
    f.workspace
        .change_metadata(metadata_edits::Change {
            expected_revision: rev,
            content_id: new,
            field: "reconciled".into(),
            value: None,
        })
        .unwrap();
    let report = f
        .workspace
        .inspect_content(new, &CancellationToken::default())
        .unwrap();
    assert!(report
        .fields
        .iter()
        .any(|f| f.key == "latitude" && f.value == -20.0));
}

#[test]
fn pending_reduction_waits_for_primary_then_requires_an_explained_approval() {
    let (f, old, new, _) = pair();
    choose(&f.workspace, old, "pending");
    choose(&f.workspace, new, "pending");
    let conn = f.workspace.open().unwrap();
    conn.execute("DELETE FROM preservation WHERE content_id=?1", [old])
        .unwrap();
    let volume: String = conn
        .query_row(
            "SELECT volume_id FROM archive_files WHERE content_id=?1",
            [new],
            |r| r.get(0),
        )
        .unwrap();
    conn.execute("DELETE FROM archive_files WHERE content_id=?1", [new])
        .unwrap();
    let q = f.workspace.curation_queue(None, 0, "resolution").unwrap();
    assert_eq!(q.items.len(), 1);
    assert_eq!(q.items[0].effects.len(), 1);
    assert_eq!(q.items[0].effects[0].content.id, new);
    assert!(!q.items[0].requires_visual_confirmation);
    let p = f
        .workspace
        .curation_preview(None, &[q.items[0].capture_id])
        .unwrap();
    let change = curation_queue::Approval {
        expected_revision: p.revision,
        source_id: None,
        capture_ids: vec![q.items[0].capture_id],
        signature: p.signature,
        visually_confirmed: false,
    };
    f.workspace.approve_curation(change).unwrap();
    assert_eq!(
        f.workspace.review(old, 0, None).unwrap().decision,
        "pending"
    );
    assert!(f
        .workspace
        .curation_queue(None, 0, "resolution")
        .unwrap()
        .items[0]
        .effects
        .is_empty());
    conn.execute(
        "INSERT INTO archive_files VALUES(?1,?2,'original.jpg',?3)",
        params![new, volume, now()],
    )
    .unwrap();
    let q = f.workspace.curation_queue(None, 0, "resolution").unwrap();
    assert!(q.items[0].requires_visual_confirmation);
    let p = f
        .workspace
        .curation_preview(None, &[q.items[0].capture_id])
        .unwrap();
    let rev = f
        .workspace
        .approve_curation(curation_queue::Approval {
            expected_revision: p.revision,
            source_id: None,
            capture_ids: vec![q.items[0].capture_id],
            signature: p.signature,
            visually_confirmed: true,
        })
        .unwrap();
    assert_eq!(
        f.workspace.review(old, 0, None).unwrap().decision,
        "exclude"
    );
    f.workspace.undo_review(old, rev).unwrap();
    assert_eq!(
        f.workspace.review(old, 0, None).unwrap().decision,
        "pending"
    );
}

#[test]
fn version_specific_organization_blocks_replacement_and_invalidates_old_retirement() {
    let (f, old, new, _) = pair();
    let tag = f.workspace.save_tag(None, None, "Unique").unwrap();
    let p = f.workspace.version_proposal(old, new).unwrap();
    assert!(p.can_replace);
    f.workspace
        .replace_version(p.revision, old, new, true)
        .unwrap();
    assert_eq!(f.scalar("SELECT COUNT(*) FROM version_retirements"), 1);
    let rev = f.workspace.library_options().unwrap().revision;
    f.workspace
        .edit_version_organization(version_organization::Change {
            expected_revision: rev,
            content_id: old,
            kind: "tag".into(),
            tag_id: Some(tag),
            album_id: None,
            mode: "include".into(),
        })
        .unwrap();
    assert_eq!(f.scalar("SELECT COUNT(*) FROM version_retirements"), 0);
    choose(&f.workspace, old, "preserve");
    let p = f.workspace.version_proposal(old, new).unwrap();
    assert!(!p.can_replace);
    assert!(p
        .cautions
        .iter()
        .any(|c| c.contains("tags ou álbuns diferentes")));
    assert!(f
        .workspace
        .replace_version(p.revision, old, new, true)
        .is_err());
}
