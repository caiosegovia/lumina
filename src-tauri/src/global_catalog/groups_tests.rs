use super::*;
fn organize(w: &Workspace, id: i64, action: &str, captures: Vec<i64>) -> Result<i64> {
    w.organize(groups::OrganizationChange {
        expected_revision: w.review(id, 0, None)?.revision,
        content_id: id,
        action: action.into(),
        capture_ids: captures,
    })
}
#[test]
fn cover_split_and_undo_restore_members_and_choices() {
    let f = Fixture::new();
    let a = review_content(&f, "a");
    let b = review_content(&f, "b");
    let c = review_content(&f, "c");
    relate(&f.workspace, a, b, "linked");
    relate(&f.workspace, a, c, "linked");
    choose(&f.workspace, b, "exclude");
    organize(&f.workspace, b, "cover", vec![]).unwrap();
    let before = f.workspace.capture(a, 0, 0).unwrap();
    assert_eq!(before.members.items.len(), 3);
    assert_eq!(before.preferred, b);
    assert_eq!(f.workspace.review(b, 0, None).unwrap().decision, "exclude");
    let rev = organize(&f.workspace, b, "split", vec![]).unwrap();
    let split = f.workspace.capture(b, 0, 0).unwrap();
    assert_ne!(split.id, before.id);
    assert_eq!(split.members.items.len(), 1);
    assert_eq!(f.workspace.capture(a, 0, 0).unwrap().members.items.len(), 2);
    assert_eq!(
        f.workspace
            .review(a, 0, Some(b))
            .unwrap()
            .comparison_relation
            .as_deref(),
        Some("separate")
    );
    f.workspace.undo_review(c, rev).unwrap();
    let after = f.workspace.capture(a, 0, 0).unwrap();
    assert_eq!(
        (after.id, after.preferred, after.members.items.len()),
        (before.id, b, 3)
    );
    assert_eq!(f.workspace.review(b, 0, None).unwrap().decision, "exclude");
}
#[test]
fn batch_is_atomic_and_undo_from_any_member_restores_missing_decisions() {
    let f = Fixture::new();
    let a = review_content(&f, "a");
    let b = review_content(&f, "b");
    let c = review_content(&f, "c");
    relate(&f.workspace, a, b, "linked");
    choose(&f.workspace, a, "exclude");
    let captures = vec![
        f.workspace.capture(a, 0, 0).unwrap().id,
        f.workspace.capture(c, 0, 0).unwrap().id,
    ];
    let preview = f.workspace.batch_preview(&captures).unwrap();
    assert_eq!(
        (
            preview.captures,
            preview.contents,
            preview.previously_excluded
        ),
        (2, 3, 1)
    );
    let rev = f
        .workspace
        .batch_change(groups::BatchChange {
            expected_revision: preview.revision,
            capture_ids: captures.clone(),
            decision: "preserve".into(),
        })
        .unwrap();
    for id in [a, b, c] {
        assert_eq!(
            f.workspace.review(id, 0, None).unwrap().decision,
            "preserve"
        );
    }
    assert!(f
        .workspace
        .batch_change(groups::BatchChange {
            expected_revision: preview.revision,
            capture_ids: captures,
            decision: "exclude".into()
        })
        .is_err());
    f.workspace.undo_review(c, rev).unwrap();
    assert_eq!(f.workspace.review(a, 0, None).unwrap().decision, "exclude");
    for id in [b, c] {
        assert_eq!(f.workspace.review(id, 0, None).unwrap().decision, "pending");
    }
    assert_eq!(f.scalar("SELECT COUNT(*) FROM preservation"), 1);
}
#[test]
fn burst_keeps_captures_distinct_with_cover_dissolve_and_undo() {
    let f = Fixture::new();
    let a = review_content(&f, "a");
    let b = review_content(&f, "b");
    let ids = vec![
        f.workspace.capture(a, 0, 0).unwrap().id,
        f.workspace.capture(b, 0, 0).unwrap().id,
    ];
    let rev = organize(&f.workspace, a, "burst", ids.clone()).unwrap();
    let burst = f.workspace.capture(a, 0, 0).unwrap().burst.unwrap();
    assert_eq!(burst.captures.items.len(), 2);
    assert_eq!(burst.preferred, ids[0]);
    for id in [a, b] {
        assert_eq!(
            f.workspace.review(id, 0, None).unwrap().decision,
            "preserve"
        );
    }
    assert_ne!(
        f.workspace.capture(a, 0, 0).unwrap().id,
        f.workspace.capture(b, 0, 0).unwrap().id
    );
    assert!(f
        .workspace
        .change_review(review::Change {
            expected_revision: rev,
            content_id: a,
            other_id: Some(b),
            decision: None,
            relation: Some("linked".into())
        })
        .is_err());
    let rev = organize(&f.workspace, b, "burst_cover", vec![]).unwrap();
    assert_eq!(
        f.workspace
            .capture(a, 0, 0)
            .unwrap()
            .burst
            .unwrap()
            .preferred,
        ids[1]
    );
    f.workspace.undo_review(a, rev).unwrap();
    assert_eq!(
        f.workspace
            .capture(b, 0, 0)
            .unwrap()
            .burst
            .unwrap()
            .preferred,
        ids[0]
    );
    let rev = organize(&f.workspace, a, "dissolve_burst", vec![]).unwrap();
    assert!(f.workspace.capture(b, 0, 0).unwrap().burst.is_none());
    f.workspace.undo_review(b, rev).unwrap();
    assert_eq!(
        f.workspace
            .capture(a, 0, 0)
            .unwrap()
            .burst
            .unwrap()
            .captures
            .items
            .len(),
        2
    );
}
#[test]
fn invalid_batch_and_burst_roll_back_without_partial_preservation() {
    let f = Fixture::new();
    let a = review_content(&f, "a");
    let b = review_content(&f, "b");
    choose(&f.workspace, b, "exclude");
    let ids = vec![
        f.workspace.capture(a, 0, 0).unwrap().id,
        f.workspace.capture(b, 0, 0).unwrap().id,
    ];
    assert!(organize(&f.workspace, a, "burst", ids.clone()).is_err());
    assert_eq!(f.workspace.review(a, 0, None).unwrap().decision, "pending");
    assert_eq!(f.scalar("SELECT COUNT(*) FROM burst_members"), 0);
    assert!(f
        .workspace
        .batch_change(groups::BatchChange {
            expected_revision: f.workspace.review(a, 0, None).unwrap().revision,
            capture_ids: vec![ids[0], 99999],
            decision: "preserve".into()
        })
        .is_err());
    assert_eq!(f.workspace.review(a, 0, None).unwrap().decision, "pending");
}
#[test]
fn v3_migration_keeps_incompatible_old_choices_without_forcing_a_merge() {
    let f = Fixture::new();
    let a = review_content(&f, "a");
    let b = review_content(&f, "b");
    let c = review_content(&f, "c");
    let conn = f.workspace.open().unwrap();
    conn.execute_batch(DROP_LIBRARY).unwrap();
    conn.execute_batch(DROP_ARCHIVE).unwrap();
    conn.execute_batch(DROP_GROUPS).unwrap();
    conn.execute_batch("INSERT INTO review_relations VALUES(1,2,'separate'),(1,3,'linked'),(2,3,'linked');PRAGMA user_version=3;").unwrap();
    f.workspace.status().unwrap();
    assert_eq!(f.scalar("PRAGMA user_version"), i64::from(SCHEMA_VERSION));
    assert_ne!(
        f.workspace.capture(a, 0, 0).unwrap().id,
        f.workspace.capture(b, 0, 0).unwrap().id
    );
    assert!(f.workspace.capture(c, 0, 0).unwrap().legacy_conflicts > 0);
    assert_eq!(f.scalar("SELECT COUNT(*) FROM review_relations"), 3);
    assert!(!f.workspace.review(a, 0, None).unwrap().can_undo);
}
