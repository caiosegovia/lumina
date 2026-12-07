use super::*;
use curation_queue::Approval;

fn approve(
    f: &Fixture,
    p: &curation_queue::Preview,
    source: Option<String>,
    visual: bool,
) -> Result<i64> {
    f.workspace.approve_curation(Approval {
        expected_revision: p.revision,
        source_id: source,
        capture_ids: p.items.iter().map(|i| i.capture_id).collect(),
        signature: p.signature.clone(),
        visually_confirmed: visual,
    })
}
#[test]
fn copies_are_one_content_source_scope_is_global_and_batch_undo_restores_all() {
    let f = Fixture::new();
    let (a, root) = f.source("card", &[("a.jpg", b"a"), ("b.jpg", b"b")]);
    let (b, other) = f.source("disk", &[("renamed.jpg", b"a")]);
    f.scan(&a);
    f.scan(&b);
    let page = f.workspace.curation_queue(Some(&a), 0, "all").unwrap();
    assert_eq!(page.items.len(), 2);
    let copies = page.items.iter().find(|p| p.reason == "copies").unwrap();
    assert_eq!(copies.copies, 2);
    assert_eq!(copies.effects.len(), 1);
    let ids = page.items.iter().map(|p| p.capture_id).collect::<Vec<_>>();
    let p = f.workspace.curation_preview(Some(&a), &ids).unwrap();
    assert_eq!(p.preserve, 2);
    let rev = approve(&f, &p, Some(a.clone()), false).unwrap();
    assert_eq!(
        f.scalar("SELECT COUNT(*) FROM preservation WHERE value='preserve'"),
        2
    );
    let history = f.workspace.review_history(copies.anchor.id, 0).unwrap();
    assert_eq!(history.items[0].kind, "curation_batch");
    assert!(history.items[0]
        .new_value
        .as_ref()
        .unwrap()
        .contains("SHA-256"));
    f.workspace
        .undo_review(page.items[1].anchor.id, rev)
        .unwrap();
    assert_eq!(f.scalar("SELECT COUNT(*) FROM preservation"), 0);
    assert_eq!(fs::read(root.join("a.jpg")).unwrap(), b"a");
    assert_eq!(fs::read(other.join("renamed.jpg")).unwrap(), b"a");
    let outsider = f.workspace.curation_preview(Some(&b), &ids);
    assert!(outsider.is_err());
}
#[test]
fn mixed_decisions_remain_unchanged_and_no_new_effect_is_rejected() {
    let f = Fixture::new();
    let (s, _) = f.source(
        "card",
        &[("one.jpg", b"a"), ("edit.jpg", b"b"), ("small.jpg", b"c")],
    );
    f.scan(&s);
    let c = f.workspace.contents(None, 0, false).unwrap().items;
    relate(&f.workspace, c[0].id, c[1].id, "linked");
    relate(&f.workspace, c[0].id, c[2].id, "linked");
    choose(&f.workspace, c[0].id, "exclude");
    choose(&f.workspace, c[1].id, "preserve");
    let item = f
        .workspace
        .curation_queue(Some(&s), 0, "all")
        .unwrap()
        .items
        .remove(0);
    assert_eq!(item.already_excluded, 1);
    assert_eq!(item.effects.len(), 1);
    assert_eq!(item.effects[0].content.id, c[2].id);
    let p = f
        .workspace
        .curation_preview(Some(&s), &[item.capture_id])
        .unwrap();
    approve(&f, &p, Some(s.clone()), false).unwrap();
    assert_eq!(
        f.workspace.review(c[0].id, 0, None).unwrap().decision,
        "exclude"
    );
    assert!(f
        .workspace
        .curation_preview(Some(&s), &[item.capture_id])
        .is_err());
}
#[test]
fn changed_evidence_stale_revision_and_duplicate_selection_reject_without_partial_writes() {
    let f = Fixture::new();
    let (s, _) = f.source("card", &[("one.jpg", b"a"), ("two.jpg", b"b")]);
    f.scan(&s);
    let page = f.workspace.curation_queue(None, 0, "all").unwrap();
    let ids = page.items.iter().map(|i| i.capture_id).collect::<Vec<_>>();
    let p = f.workspace.curation_preview(None, &ids).unwrap();
    let id = page.items[0].anchor.id;
    f.workspace.open().unwrap().execute("INSERT INTO content_media VALUES(?1,1,'photo','decoded','unavailable',?2,'now') ON CONFLICT(content_id) DO UPDATE SET report_json=excluded.report_json",params![id,serde_json::json!({"version":1,"family":"photo","state":"decoded","validationTool":"fixture","validationDetail":"fixture","metadataState":"extracted","previewState":"unavailable","fields":[],"tools":[],"warnings":[],"inspectedAt":"now","occurrenceId":0}).to_string()]).unwrap();
    assert!(approve(&f, &p, None, false)
        .unwrap_err()
        .contains("atributos"));
    assert_eq!(f.scalar("SELECT COUNT(*) FROM preservation"), 0);
    let fresh = f.workspace.curation_preview(None, &ids).unwrap();
    choose(&f.workspace, id, "exclude");
    assert!(approve(&f, &fresh, None, false)
        .unwrap_err()
        .contains("revisão mudou"));
    assert_eq!(f.scalar("SELECT COUNT(*) FROM preservation"), 1);
    assert!(f
        .workspace
        .curation_preview(None, &[ids[0], ids[0]])
        .is_err());
    assert!(f.workspace.curation_preview(None, &[]).is_err());
    assert!(f.workspace.curation_queue(None, 0, "wrong").is_err());
}
#[test]
fn filtered_pages_keep_cursor_even_when_no_match_and_never_lose_later_captures() {
    let f = Fixture::new();
    let (s, root) = f.source("card", &[]);
    for i in 0..52 {
        fs::write(root.join(format!("{i:03}.jpg")), format!("content-{i}")).unwrap();
    }
    fs::write(root.join("zcopy.jpg"), b"content-51").unwrap();
    f.scan(&s);
    let p = f.workspace.curation_queue(Some(&s), 0, "copies").unwrap();
    assert_eq!(p.scanned, 50);
    assert!(p.items.is_empty());
    assert!(p.next.is_some());
    let p = f
        .workspace
        .curation_queue(Some(&s), p.next.unwrap(), "copies")
        .unwrap();
    assert_eq!(p.items.len(), 1);
    assert_eq!(p.items[0].copies, 2);
    assert!(p.next.is_none());
}

#[test]
fn metadata_clock_gaps_never_reuse_an_earlier_review_revision() {
    let f = Fixture::new();
    let (s, _) = f.source("card", &[("one.jpg", b"a")]);
    f.scan(&s);
    let id = f.workspace.contents(None, 0, false).unwrap().items[0].id;
    let initial = choose(&f.workspace, id, "preserve");
    // Same clock-only increments used by individual metadata edits/merges.
    f.workspace
        .open()
        .unwrap()
        .execute("UPDATE review_clock SET revision=revision+10", [])
        .unwrap();
    let metadata_revision = f.workspace.review(id, 0, None).unwrap().revision;
    assert_eq!(metadata_revision, initial + 10);
    let next = choose(&f.workspace, id, "pending");
    assert!(next > metadata_revision);
    assert!(f
        .workspace
        .change_review(review::Change {
            expected_revision: initial + 1,
            content_id: id,
            decision: Some("exclude".into()),
            other_id: None,
            relation: None
        })
        .is_err());
    let p = f.workspace.curation_queue(None, 0, "all").unwrap();
    assert_eq!(p.revision, next);
    let preview = f
        .workspace
        .curation_preview(None, &[p.items[0].capture_id])
        .unwrap();
    f.workspace.request_stop();
    assert!(approve(&f, &preview, None, false)
        .unwrap_err()
        .contains("encerrando"));
    assert_eq!(f.workspace.review(id, 0, None).unwrap().decision, "pending");
}
