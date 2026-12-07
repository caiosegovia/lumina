use super::*;
fn metadata(f: &Fixture, id: i64, time: &str, raw: serde_json::Value) {
    let report = serde_json::json!({"version":2,"family":"photo","state":"decoded","validationTool":"test","validationDetail":"test","metadataState":"extracted","previewState":"ready","fields":[{"key":"capturedAt","label":"Date","value":time,"estimated":false,"source":"test"},{"key":"model","label":"Camera","value":"QA","estimated":false,"source":"test"}],"tools":[],"warnings":[],"inspectedAt":now(),"occurrenceId":0,"rawExif":raw});
    let conn = f.workspace.open().unwrap();
    conn.execute("INSERT INTO content_media VALUES(?1,2,'photo','decoded','ready',?2,'now') ON CONFLICT(content_id) DO UPDATE SET report_json=excluded.report_json",params![id,report.to_string()]).unwrap();
    groups::index_metadata(&conn, id).unwrap();
}
fn pair() -> (Fixture, i64, i64) {
    let f = Fixture::new();
    let a = review_content(&f, "a");
    let b = review_content(&f, "b");
    for (id, time, hash) in [
        (a, "2025-01-01T12:00:00.100", 0),
        (b, "2025-01-01T12:00:00.300", 1023),
    ] {
        metadata(&f, id, time, serde_json::json!({}));
        f.workspace
            .open()
            .unwrap()
            .execute(
                "INSERT INTO review_visual VALUES(?1,?2,1)",
                params![id, hash],
            )
            .unwrap();
    }
    (f, a, b)
}
#[test]
fn fractional_burst_candidates_support_dismiss_reconsider_undo_and_manual_grouping() {
    let (f, a, b) = pair();
    let e = f.workspace.burst_evidence(a, b).unwrap();
    assert_eq!(e.status, "suggested");
    assert!(e.can_group);
    assert!(e.reasons[0].contains("Frações"));
    assert!(f
        .workspace
        .review(a, 0, None)
        .unwrap()
        .related
        .items
        .iter()
        .any(|r| r.content.id == b));
    let rev = f
        .workspace
        .dismiss_burst_suggestion(b, a, e.revision, true)
        .unwrap();
    assert_eq!(f.workspace.burst_evidence(a, b).unwrap().status, "rejected");
    assert!(f
        .workspace
        .review(a, 0, None)
        .unwrap()
        .related
        .items
        .is_empty());
    assert!(f
        .workspace
        .dismiss_burst_suggestion(a, b, e.revision, false)
        .is_err());
    f.workspace.undo_review(b, rev).unwrap();
    let e = f.workspace.burst_evidence(a, b).unwrap();
    assert_eq!(e.status, "suggested");
    let rev = f
        .workspace
        .organize(groups::OrganizationChange {
            expected_revision: e.revision,
            content_id: a,
            action: "burst".into(),
            capture_ids: e.capture_ids,
        })
        .unwrap();
    assert!(!f.workspace.burst_evidence(a, b).unwrap().can_group);
    assert_eq!(f.workspace.review(a, 0, None).unwrap().decision, "preserve");
    assert_eq!(f.workspace.review(b, 0, None).unwrap().decision, "preserve");
    f.workspace.undo_review(a, rev).unwrap();
    assert_eq!(f.workspace.review(a, 0, None).unwrap().decision, "pending");
}
#[test]
fn burst_metadata_cache_refresh_rejects_different_devices_and_mixed_clock_bases() {
    let (f, a, b) = pair();
    metadata(
        &f,
        a,
        "2025-01-01T12:00:00.100",
        serde_json::json!({"ExifIFD:SerialNumber":"one"}),
    );
    metadata(
        &f,
        b,
        "2025-01-01T12:00:00.300",
        serde_json::json!({"ExifIFD:SerialNumber":"two"}),
    );
    assert_eq!(
        f.workspace.burst_evidence(a, b).unwrap().status,
        "uncertain"
    );
    metadata(
        &f,
        b,
        "2025-01-01T12:00:00.300Z",
        serde_json::json!({"ExifIFD:SerialNumber":"one"}),
    );
    assert_eq!(
        f.workspace.burst_evidence(a, b).unwrap().status,
        "uncertain"
    );
    metadata(
        &f,
        b,
        "2025-01-01T12:00:00.300",
        serde_json::json!({"ExifIFD:SerialNumber":"one"}),
    );
    assert_eq!(
        f.workspace.burst_evidence(a, b).unwrap().status,
        "suggested"
    );
    relate(&f.workspace, a, b, "linked");
    assert!(!f.workspace.burst_evidence(a, b).unwrap().can_group);
}
#[test]
fn burst_candidates_are_keyset_paginated_and_use_time_index() {
    let (f, a, _) = pair();
    for n in 0..65 {
        let id = review_content(&f, &format!("extra{n}"));
        metadata(&f, id, "2025-01-01T12:00:00.200", serde_json::json!({}));
    }
    let conn = f.workspace.open().unwrap();
    let first = burst_evidence::candidates(&conn, a, 0).unwrap();
    assert_eq!(first.len(), 51);
    let second = burst_evidence::candidates(&conn, a, first[49]).unwrap();
    assert_eq!(second.len(), 16);
    assert!(second.iter().all(|id| *id > first[49]));
    let mut s=conn.prepare("EXPLAIN QUERY PLAN SELECT content_id FROM burst_signals WHERE camera='QA' AND captured_ms BETWEEN 1 AND 3000").unwrap();
    let plan = s
        .query_map([], |r| r.get::<_, String>(3))
        .unwrap()
        .map(|r| r.unwrap())
        .collect::<Vec<_>>()
        .join(" ");
    assert!(plan.contains("idx_burst_signal_time"));
}
#[test]
fn sony_continuous_counter_is_distinct_from_bracketing_and_copied_frame_positions() {
    let (f, a, b) = pair();
    for (id, frame, mode) in [(a, 1, 1), (b, 2, 1)] {
        metadata(
            &f,
            id,
            "2025-01-01T12:00:00",
            serde_json::json!({"Sony:SequenceFileNumber":frame,"Sony:ReleaseMode2":mode}),
        );
    }
    assert_eq!(
        f.workspace.burst_evidence(a, b).unwrap().status,
        "suggested"
    );
    metadata(
        &f,
        b,
        "2025-01-01T12:00:00",
        serde_json::json!({"Sony:SequenceFileNumber":2,"Sony:ReleaseMode2":2}),
    );
    assert_eq!(
        f.workspace.burst_evidence(a, b).unwrap().status,
        "uncertain"
    );
    metadata(
        &f,
        b,
        "2025-01-01T12:00:00",
        serde_json::json!({"Sony:SequenceFileNumber":1,"Sony:ReleaseMode2":1}),
    );
    assert_eq!(
        f.workspace.burst_evidence(a, b).unwrap().status,
        "uncertain"
    );
}
