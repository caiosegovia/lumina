use super::*;
fn destination(f: &Fixture) -> PathBuf {
    let root = f.root.join("archive");
    fs::create_dir_all(&root).unwrap();
    f.workspace
        .register_archive(root.to_str().unwrap(), "Acervo de teste")
        .unwrap();
    root
}
fn plan(f: &Fixture, source: &str) -> String {
    let id = f.workspace.create_plan(Some(source)).unwrap();
    f.workspace.execute_plan(&id);
    assert_eq!(f.workspace.plans(Some(source)).unwrap()[0].state, "ready");
    id
}
#[test]
fn plan_needs_approval_and_copies_unique_bytes_without_changing_sources() {
    let f = Fixture::new();
    let (source, path) = f.source(
        "card",
        &[
            ("a.jpg", b"original"),
            ("renamed.jpg", b"original"),
            ("b.jpg", b"different"),
        ],
    );
    f.scan(&source);
    let root = destination(&f);
    for c in f.workspace.contents(None, 0, false).unwrap().items {
        choose(&f.workspace, c.id, "preserve");
    }
    let id = plan(&f, &source);
    let before = f.workspace.plans(Some(&source)).unwrap().remove(0);
    assert_eq!((before.items, before.verified), (2, 0));
    assert_eq!(fs::read_dir(&root).unwrap().count(), 0);
    assert!(f.workspace.start_plan(&id, false).is_err());
    f.workspace.start_plan(&id, true).unwrap();
    f.workspace.execute_plan(&id);
    let done = f.workspace.plans(Some(&source)).unwrap().remove(0);
    assert_eq!((done.state.as_str(), done.verified), ("completed", 2));
    assert_eq!(f.scalar("SELECT COUNT(*) FROM archive_files"), 2);
    for item in f.workspace.plan_items(&id, 0).unwrap().items {
        assert_eq!(
            storage::sha256(&root.join(item.destination.unwrap())).unwrap(),
            item.content.sha256
        );
    }
    assert_eq!(fs::read(path.join("a.jpg")).unwrap(), b"original");
    assert_eq!(fs::read(path.join("renamed.jpg")).unwrap(), b"original");
    let again = plan(&f, &source);
    assert_eq!(f.workspace.plans(Some(&source)).unwrap()[0].new_bytes, 0);
    f.workspace.start_plan(&again, true).unwrap();
    f.workspace.execute_plan(&again);
    assert_eq!(f.scalar("SELECT COUNT(*) FROM archive_files"), 2);
}
#[test]
fn destination_conflict_is_preserved_and_independent_items_continue() {
    let f = Fixture::new();
    let (source, _) = f.source("card", &[("a.jpg", b"a"), ("b.jpg", b"b")]);
    f.scan(&source);
    let root = destination(&f);
    for c in f.workspace.contents(None, 0, false).unwrap().items {
        choose(&f.workspace, c.id, "preserve");
    }
    let id = plan(&f, &source);
    let first = f.workspace.plan_items(&id, 0).unwrap().items.remove(0);
    let conflict = root.join(first.destination.unwrap());
    assert!(conflict.starts_with(&root));
    fs::create_dir_all(conflict.parent().unwrap()).unwrap();
    fs::write(&conflict, b"existing different bytes").unwrap();
    f.workspace.start_plan(&id, true).unwrap();
    f.workspace.execute_plan(&id);
    let result = f.workspace.plans(Some(&source)).unwrap().remove(0);
    assert_eq!(
        (result.state.as_str(), result.verified, result.failed),
        ("incomplete", 1, 1)
    );
    assert_eq!(fs::read(&conflict).unwrap(), b"existing different bytes");
    let moved = conflict.with_extension("manual-conflict");
    assert!(moved.starts_with(&root));
    fs::rename(&conflict, &moved).unwrap();
    f.workspace.start_plan(&id, false).unwrap();
    f.workspace.execute_plan(&id);
    assert_eq!(f.workspace.plans(Some(&source)).unwrap()[0].verified, 2);
}
#[test]
fn stale_plan_and_changed_source_never_create_false_verification() {
    let f = Fixture::new();
    let (source, path) = f.source("card", &[("a.jpg", b"original"), ("b.jpg", b"healthy")]);
    f.scan(&source);
    destination(&f);
    let files = f.workspace.contents(None, 0, false).unwrap().items;
    for c in &files {
        choose(&f.workspace, c.id, "preserve");
    }
    let id = plan(&f, &source);
    choose(&f.workspace, files[0].id, "pending");
    assert!(f.workspace.start_plan(&id, true).is_err());
    assert_eq!(f.workspace.plans(Some(&source)).unwrap()[0].state, "stale");
    choose(&f.workspace, files[0].id, "preserve");
    let id = plan(&f, &source);
    fs::write(path.join("a.jpg"), b"changed after analysis").unwrap();
    f.workspace.start_plan(&id, true).unwrap();
    f.workspace.execute_plan(&id);
    let done = f.workspace.plans(Some(&source)).unwrap().remove(0);
    assert_eq!((done.verified, done.failed), (1, 1));
    assert_eq!(f.scalar("SELECT COUNT(*) FROM archive_files"), 1);
}
#[test]
fn pause_resume_and_reopen_require_no_second_approval_for_the_same_plan() {
    let f = Fixture::new();
    let (source, _) = f.source("card", &[("a.jpg", b"original")]);
    f.scan(&source);
    destination(&f);
    let c = f.workspace.contents(None, 0, false).unwrap().items[0].id;
    choose(&f.workspace, c, "preserve");
    let id = f.workspace.create_plan(Some(&source)).unwrap();
    f.workspace.pause(&id).unwrap();
    f.workspace.execute_plan(&id);
    assert_eq!(f.workspace.plans(Some(&source)).unwrap()[0].state, "paused");
    f.workspace.start_plan(&id, false).unwrap();
    f.workspace.execute_plan(&id);
    f.workspace.start_plan(&id, true).unwrap();
    f.workspace.pause(&id).unwrap();
    f.workspace.execute_plan(&id);
    let profile = f.root.join("profile");
    drop(f.workspace);
    let reopened = Workspace::new(&profile);
    reopened.start_plan(&id, false).unwrap();
    reopened.execute_plan(&id);
    assert_eq!(reopened.plans(Some(&source)).unwrap()[0].verified, 1);
}
#[test]
fn archive_and_source_scopes_are_separate_and_whatsapp_is_explicit() {
    let f = Fixture::new();
    let (source, path) = f.source("wa", &[("a.jpg", b"original")]);
    f.scan(&source);
    assert!(f
        .workspace
        .register_archive(path.to_str().unwrap(), "bad")
        .is_err());
    let root = destination(&f);
    assert!(f
        .workspace
        .register_source(root.to_str().unwrap(), "bad source")
        .is_err());
    f.workspace.set_source_area(&source, "whatsapp").unwrap();
    let c = f.workspace.contents(None, 0, false).unwrap().items[0].id;
    choose(&f.workspace, c, "preserve");
    let id = plan(&f, &source);
    assert!(f.workspace.plan_items(&id, 0).unwrap().items[0]
        .destination
        .as_ref()
        .unwrap()
        .starts_with("WhatsApp/"));
    assert_eq!(f.workspace.sources().unwrap()[0].area, "whatsapp");
    let offline = f.root.join("offline-archive");
    assert!(offline.starts_with(&f.root));
    fs::rename(&root, &offline).unwrap();
    assert!(!f.workspace.archive_volumes().unwrap()[0].connected);
    assert!(f.workspace.create_plan(Some(&source)).is_err());
}
#[test]
fn v4_migration_keeps_capture_membership_and_decisions() {
    let f = Fixture::new();
    let a = review_content(&f, "a");
    let b = review_content(&f, "b");
    relate(&f.workspace, a, b, "linked");
    choose(&f.workspace, a, "preserve");
    let old = f.workspace.capture(a, 0, 0).unwrap().id;
    let conn = f.workspace.open().unwrap();
    conn.execute_batch(DROP_LIBRARY).unwrap();
    conn.execute_batch(DROP_ARCHIVE).unwrap();
    conn.execute_batch("PRAGMA user_version=4").unwrap();
    f.workspace.status().unwrap();
    assert_eq!(f.workspace.capture(b, 0, 0).unwrap().id, old);
    assert_eq!(f.workspace.review(a, 0, None).unwrap().decision, "preserve");
    assert_eq!(f.scalar("PRAGMA user_version"), i64::from(SCHEMA_VERSION));
}

#[test]
fn same_name_in_the_same_period_keeps_both_contents_with_a_visible_suffix() {
    let f = Fixture::new();
    let (a, _) = f.source("one", &[("same.jpg", b"one")]);
    let (b, _) = f.source("two", &[("same.jpg", b"two")]);
    f.scan(&a);
    f.scan(&b);
    destination(&f);
    for c in f.workspace.contents(None, 0, false).unwrap().items {
        choose(&f.workspace, c.id, "preserve");
    }
    let id = f.workspace.create_plan(None).unwrap();
    f.workspace.execute_plan(&id);
    let items = f.workspace.plan_items(&id, 0).unwrap().items;
    assert_eq!(items.len(), 2);
    assert_ne!(items[0].destination, items[1].destination);
    assert!(items[0].destination.as_ref().unwrap().ends_with("same.jpg"));
    assert!(items[1].destination.as_ref().unwrap().contains("same--"));
    f.workspace.start_plan(&id, true).unwrap();
    f.workspace.execute_plan(&id);
    assert_eq!(f.workspace.plans(None).unwrap()[0].verified, 2);
}

#[test]
fn previews_use_verified_archive_when_sources_are_disconnected_and_reject_changed_archive_bytes() {
    let f = Fixture::new();
    let (source, path) = f.source("card", &[]);
    let image = image::RgbImage::from_fn(32, 24, |x, y| {
        image::Rgb([(x * 7) as u8, (y * 9) as u8, 100])
    });
    image.save(path.join("real.png")).unwrap();
    f.scan(&source);
    let c = f
        .workspace
        .contents(None, 0, false)
        .unwrap()
        .items
        .remove(0);
    choose(&f.workspace, c.id, "preserve");
    let root = destination(&f);
    let plan = plan(&f, &source);
    f.workspace.start_plan(&plan, true).unwrap();
    f.workspace.execute_plan(&plan);
    let offline = f.root.join("card-offline");
    fs::rename(&path, &offline).unwrap();
    let preview = f.workspace.prepare_preview(c.id).unwrap();
    assert_eq!(preview.kind.as_deref(), Some("image"));
    assert!(preview.source_name.unwrap().starts_with("Acervo"));
    let relative = f
        .workspace
        .plan_items(&plan, 0)
        .unwrap()
        .items
        .remove(0)
        .destination
        .unwrap();
    fs::write(root.join(relative), b"changed archive bytes").unwrap();
    let blocked = f.workspace.prepare_preview(c.id).unwrap();
    assert!(blocked.kind.is_none());
    assert!(blocked
        .unavailable_reason
        .unwrap()
        .contains("cópia do acervo"));
    assert!(!blocked.inspection.fields.is_empty());
}
