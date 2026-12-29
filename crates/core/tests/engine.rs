//! Profile rules, without starting anything.

use std::path::PathBuf;

use runapart_core::Error;
use runapart_core::engine::{Draft, Engine, MAX_BATCH, Source};
use runapart_core::model::{RouteKind, SignIn, WorkspaceItem};
use runapart_core::paths::DataRoot;
use runapart_core::process::RunState;
use runapart_core::site::Site;
use uuid::Uuid;

fn engine() -> (tempfile::TempDir, Engine) {
    let tmp = tempfile::tempdir().unwrap();
    let engine = Engine::new(DataRoot::open(tmp.path().join("data ü")).unwrap());
    (tmp, engine)
}

fn tool() -> Source {
    Source::Terminal { adapter: "kimi-code-cli".into() }
}

fn draft(label: &str) -> Draft {
    Draft { label: label.into(), ..Draft::suggestions(1).remove(0) }
}

#[test]
fn three_profiles_get_three_empty_private_folders() {
    let (_tmp, engine) = engine();
    let made = engine.create(&tool(), &Draft::suggestions(3)).unwrap();
    assert_eq!(made.iter().map(|p| p.label.as_str()).collect::<Vec<_>>(), ["Personal", "Work", "Client"]);
    let dirs: std::collections::HashSet<PathBuf> =
        made.iter().map(|p| engine.data().profile_dir(&p.dir).unwrap()).collect();
    assert_eq!(dirs.len(), 3);
    for dir in dirs {
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
        assert!(!made.iter().any(|p| dir.to_string_lossy().contains(&p.label)), "names never become paths");
    }
    assert!(made.iter().all(|p| p.route.kind() == RouteKind::Terminal && p.sign_in == SignIn::NotConfirmed));
}

#[test]
fn a_batch_is_created_completely_or_not_at_all() {
    let (_tmp, engine) = engine();
    for bad in [
        vec![],
        vec![draft("A"), draft("a")],
        vec![draft("A"), draft("")],
        vec![draft("A"), draft("B\u{202E}")],
        Draft::suggestions(MAX_BATCH + 1),
    ] {
        assert!(engine.create(&tool(), &bad).is_err());
        assert!(engine.metadata().unwrap().profiles.is_empty());
        assert_eq!(std::fs::read_dir(engine.data().root().join("p")).unwrap().count(), 0);
    }
    engine.create(&tool(), &[draft("Work")]).unwrap();
    assert!(engine.create(&tool(), &[draft("WORK")]).is_err());
}

#[test]
fn many_programs_can_create_at_the_same_time() {
    let (_tmp, engine) = engine();
    std::thread::scope(|s| {
        for t in 0..6 {
            let engine = engine.clone();
            s.spawn(move || {
                for i in 0..5 {
                    engine.create(&tool(), &[draft(&format!("P{t}-{i}"))]).unwrap();
                }
            });
        }
        // All of these want the same name; only one may get it.
        let won: Vec<bool> = (0..6)
            .map(|_| {
                let engine = engine.clone();
                s.spawn(move || engine.create(&tool(), &[draft("Same")]).is_ok())
            })
            .collect::<Vec<_>>()
            .into_iter()
            .map(|h| h.join().unwrap())
            .collect();
        assert_eq!(won.iter().filter(|w| **w).count(), 1);
    });
    let profiles = engine.metadata().unwrap().profiles;
    assert_eq!(profiles.len(), 31);
    assert_eq!(profiles.iter().map(|p| &p.dir).collect::<std::collections::HashSet<_>>().len(), 31);
}

#[test]
fn removing_needs_archiving_first_and_leaves_other_profiles_alone() {
    let (_tmp, engine) = engine();
    let made = engine.create(&tool(), &Draft::suggestions(2)).unwrap();
    let folder = |i: usize| engine.data().profile_dir(&made[i].dir).unwrap();
    for i in 0..2 {
        std::fs::write(folder(i).join("data.txt"), "x".repeat(500)).unwrap();
    }
    assert!(matches!(engine.remove(made[0].id, true), Err(Error::Invalid(_))));
    engine.archive(made[0].id).unwrap();
    assert!(folder(0).join("data.txt").exists(), "archiving keeps the data");
    engine.restore(made[0].id).unwrap();
    engine.archive(made[0].id).unwrap();
    assert_eq!(engine.size_of(made[0].id).unwrap(), 500);
    engine.remove(made[0].id, true).unwrap();
    assert!(!folder(0).exists());
    assert!(folder(1).join("data.txt").exists());
    assert_eq!(engine.metadata().unwrap().profiles.len(), 1);
    assert!(engine.remove(made[0].id, true).is_err());
}

#[cfg(unix)]
#[test]
fn a_folder_replaced_by_a_link_is_never_deleted() {
    let (tmp, engine) = engine();
    let made = engine.create(&tool(), &Draft::suggestions(1)).unwrap().remove(0);
    engine.archive(made.id).unwrap();
    let precious = tmp.path().join("precious");
    std::fs::create_dir(&precious).unwrap();
    std::fs::write(precious.join("keep"), "x").unwrap();
    let dir = engine.data().profile_dir(&made.dir).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    std::os::unix::fs::symlink(&precious, &dir).unwrap();
    assert!(engine.remove(made.id, true).is_err());
    assert!(precious.join("keep").exists());
}

#[test]
fn tampered_saved_data_cannot_point_outside() {
    let (_tmp, engine) = engine();
    let made = engine.create(&tool(), &Draft::suggestions(1)).unwrap().remove(0);
    engine.archive(made.id).unwrap();
    let file = engine.data().metadata_file();
    let text = std::fs::read_to_string(&file).unwrap();
    std::fs::write(&file, text.replace(&made.dir, "../../..")).unwrap();
    assert!(engine.remove(made.id, true).is_err());
    assert!(matches!(engine.states().unwrap()[&made.id], RunState::Unknown(_)));

    std::fs::write(&file, text.replace("kimi-code-cli\"", "my-script\"")).unwrap();
    engine.restore(made.id).unwrap();
    assert!(engine.open(made.id, None).is_err(), "unknown launch methods are refused");
}

#[test]
fn workspaces_check_their_contents() {
    let (tmp, engine) = engine();
    let made = engine.create(&tool(), &Draft::suggestions(2)).unwrap();
    let item = |id: Uuid| WorkspaceItem { profile: id, folder: None };
    assert!(engine.save_workspace(None, "Client A", vec![]).is_err());
    assert!(engine.save_workspace(None, "Client A", vec![item(Uuid::nil())]).is_err());
    assert!(engine.save_workspace(None, "Client A", vec![item(made[0].id), item(made[0].id)]).is_err());
    let with_folder = WorkspaceItem { profile: made[0].id, folder: Some(tmp.path().to_owned()) };
    assert!(engine.save_workspace(None, "Client A", vec![with_folder]).is_err(), "this tool takes no folder");
    let id = engine.save_workspace(None, "Client A", vec![item(made[0].id), item(made[1].id)]).unwrap();
    assert!(engine.save_workspace(None, "client a", vec![item(made[0].id)]).is_err());
    assert_eq!(engine.preview_workspace(id).unwrap().items.len(), 2);
    engine.archive(made[0].id).unwrap();
    engine.remove(made[0].id, true).unwrap();
    assert_eq!(engine.metadata().unwrap().workspaces[0].items.len(), 1);
    engine.delete_workspace(id).unwrap();
    assert_eq!(engine.metadata().unwrap().profiles.len(), 1);
}

#[test]
fn unreviewed_and_unsafe_sources_are_refused() {
    let (tmp, engine) = engine();
    let drafts = Draft::suggestions(1);
    let forged = Site { url: "http://127.0.0.1:9000/".into(), host: "good.example".into(), notices: vec![] };
    for source in [
        Source::Preset { id: "bolt-new".into(), browser: "google-chrome".into() },
        Source::Preset { id: "no-such".into(), browser: "google-chrome".into() },
        Source::Website { site: forged, name: "X".into(), browser: "google-chrome".into() },
        Source::Terminal { adapter: "vs-code".into() },
        Source::Terminal { adapter: "/bin/sh".into() },
        Source::App(tmp.path().join("missing.app")),
        Source::App(tmp.path().join("missing.exe")),
    ] {
        assert!(engine.create(&source, &drafts).is_err(), "{source:?}");
    }
    assert!(engine.metadata().unwrap().profiles.is_empty());
}

#[test]
fn the_support_summary_has_no_private_details() {
    let (_tmp, engine) = engine();
    engine.create(&tool(), &[draft("Secret Client Ltd")]).unwrap();
    let text = format!("{:?}", engine.doctor().unwrap());
    assert!(!text.contains("Secret Client"));
    assert!(!text.contains(&engine.data().root().to_string_lossy().into_owned()));
}
