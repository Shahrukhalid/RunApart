//! Findings of the review of version 0.3.0 about the saved list. Kept as they were reported.

use runapart_core::{Engine, paths::DataRoot};
use std::fs;

#[test]
fn audit_archived_profiles_must_stay_inactive() {
    let dir = tempfile::tempdir().unwrap();
    let root = DataRoot::open(dir.path().join("test")).unwrap();
    fs::write(root.metadata_file(), r#"{"schema":1,"profiles":[
       {"id":"00000000-0000-0000-0000-000000000001","app":"claude","label":"Retired","color":"green","icon":"briefcase",
        "route":{"kind":"desktop","adapter":"claude-desktop"},"dir":"abcdefghij","created_at":5,"archived_at":123,"sign_in":"confirmed"}]}"#).unwrap();
    let engine = Engine::new(root);
    let loaded = engine.metadata().expect("read legacy data");
    assert!(loaded.profiles.is_empty(), "archived profile is now an active desktop copy");
}

#[test]
fn audit_recovery_does_not_copy_damage_forever() {
    let dir = tempfile::tempdir().unwrap();
    let root = DataRoot::open(dir.path().join("test")).unwrap();
    let engine = Engine::new(root.clone());
    engine.create_next("claude-desktop").unwrap();
    engine.create_next("claude-desktop").unwrap();
    fs::write(root.metadata_file(), b"interrupted").unwrap();
    assert_eq!(engine.metadata().unwrap().profiles.len(), 1);
    std::thread::sleep(std::time::Duration::from_millis(1100));
    assert_eq!(engine.metadata().unwrap().profiles.len(), 1);
    let n = fs::read_dir(root.root())
        .unwrap()
        .flatten()
        .filter(|f| f.file_name().to_string_lossy().contains("damaged-"))
        .count();
    assert!(n <= 1, "same metadata copied {n} times");
}

#[test]
fn audit_missing_primary_uses_good_backup_or_explicitly_blocks() {
    let dir = tempfile::tempdir().unwrap();
    let root = DataRoot::open(dir.path().join("test")).unwrap();
    let engine = Engine::new(root.clone());
    engine.create_next("claude-desktop").unwrap();
    engine.create_next("claude-desktop").unwrap();
    assert!(root.metadata_file().with_extension("json.bak").exists());
    fs::rename(root.metadata_file(), root.root().join("detached")).unwrap();
    if let Ok(loaded) = engine.metadata() {
        assert!(!loaded.profiles.is_empty(), "silently returned an empty list despite backup");
    }
}

#[test]
fn audit_duplicate_profile_directories_must_not_be_active() {
    let dir = tempfile::tempdir().unwrap();
    let root = DataRoot::open(dir.path().join("test")).unwrap();
    let engine = Engine::new(root.clone());
    engine.create_next("claude-desktop").unwrap();
    engine.create_next("claude-desktop").unwrap();
    let mut metadata = engine.metadata().unwrap();
    metadata.profiles[1].dir = metadata.profiles[0].dir.clone();
    fs::write(root.metadata_file(), serde_json::to_vec(&metadata).unwrap()).unwrap();
    if let Ok(active) = engine.metadata() {
        let dirs: std::collections::HashSet<_> = active.profiles.iter().map(|p| &p.dir).collect();
        assert_eq!(active.profiles.len(), dirs.len(), "two different ids share the same data folder");
    }
}
