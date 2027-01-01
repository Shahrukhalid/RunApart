//! Findings of the review of version 0.3.1 about the saved list and the folders, kept as they were
//! reported, and what else can happen in the same places.

use runapart_core::{
    Engine, Error,
    engine::Seen,
    model::{Check, Metadata, SignIn},
    paths::DataRoot,
};
use std::fs;

fn fixture() -> (tempfile::TempDir, Engine) {
    let tmp = tempfile::tempdir().unwrap();
    let engine = Engine::new(DataRoot::open(tmp.path().join("trial")).unwrap());
    (tmp, engine)
}
fn write(e: &Engine, m: &Metadata) {
    fs::write(e.data().metadata_file(), serde_json::to_vec(m).unwrap()).unwrap();
}
fn confirmed(e: &Engine) -> runapart_core::model::Profile {
    let p = e.create_next("claude-desktop").unwrap();
    let mut m = e.metadata().unwrap();
    let a = &mut m.profiles[0];
    a.sign_in = SignIn::Confirmed;
    a.last_opened = Some(10);
    a.check = Some(Check {
        kept: true,
        app_version: "1".into(),
        revision: runapart_core::adapter::get("claude-desktop").unwrap().revision,
        os: runapart_core::platform::os_version().into(),
        mark: None,
        at: 10,
    });
    write(e, &m);
    m.profile(p.id).unwrap().clone()
}
/// What the person says after looking at the copy as it is now.
fn say(engine: &Engine, id: uuid::Uuid, answer: SignIn) {
    let seen = Seen::of(engine.metadata().unwrap().any(id).unwrap());
    engine.set_sign_in(id, answer, &seen).unwrap();
}

fn block_save(e: &Engine) {
    fs::create_dir(e.data().root().join("profiles.json.new")).unwrap();
}
#[test]
fn review31_conflict_survives_removing_first_claimant() {
    let (_t, e) = fixture();
    let first = e.create_next("claude-desktop").unwrap();
    let second = e.create_next("claude-desktop").unwrap();
    let old = e.folder_of(first.id).unwrap();
    fs::write(old.join("original-marker"), "A").unwrap();
    let mut m = e.metadata().unwrap();
    m.profiles[1].dir = first.dir.clone();
    write(&e, &m);
    assert!(e.metadata().unwrap().aside(second.id).is_some());
    assert!(e.metadata().unwrap().folder_shared(&first.dir, first.id));
    e.remove(first.id, false).unwrap();
    assert!(old.join("original-marker").exists());
    let restored = e.restore(second.id).unwrap();
    assert!(
        restored.dir != first.dir && !e.folder_of(restored.id).unwrap().join("original-marker").exists(),
        "Second profile now points to the first profile's files"
    );
}
#[test]
fn review31_failed_reset_cannot_reuse_confirmation() {
    let (_t, e) = fixture();
    let p = confirmed(&e);
    let path = e.folder_of(p.id).unwrap();
    fs::remove_dir(&path).unwrap();
    block_save(&e);
    let _ = e.start_afresh(p.id);
    let m = e.metadata().unwrap();
    assert!(
        !path.exists() || !m.profile(p.id).unwrap().may_open_with_others(),
        "Empty replacement has the previous sign-in and check"
    );
}
#[test]
fn review31_removal_error_preserves_data_or_commits_removal() {
    let (_t, e) = fixture();
    let p = confirmed(&e);
    let marker = e.folder_of(p.id).unwrap().join("fixture-only");
    fs::write(&marker, "synthetic").unwrap();
    block_save(&e);
    let _ = e.remove(p.id, true);
    fs::remove_dir(e.data().root().join("profiles.json.new")).unwrap();
    e.finish_interrupted_removals().unwrap();
    assert!(
        marker.exists() || e.metadata().unwrap().any(p.id).is_none(),
        "User-visible failure, live row, data gone even after recovery"
    );
}
#[test]
fn review31_stale_recovery_does_not_replace_future_format() {
    let (_t, e) = fixture();
    e.create_next("claude-desktop").unwrap();
    e.create_next("claude-desktop").unwrap();
    let path = e.data().metadata_file();
    fs::remove_file(&path).unwrap();
    assert!(matches!(e.metadata(), Err(Error::Recover(_))));
    let future = br#"{"schema":999,"profiles":[],"future":"preserve"}"#;
    fs::write(&path, future).unwrap();
    assert!(matches!(e.metadata(), Err(Error::Invalid(_))));
    let result = e.recover(true);
    assert!(fs::read(&path).unwrap() == future, "Newer file replaced by an old dialog, result = {result:?}");
}
#[test]
fn review31_incomplete_list_cannot_replace_good_backup() {
    let (_t, e) = fixture();
    e.create_next("claude-desktop").unwrap();
    e.create_next("claude-desktop").unwrap();
    let bak = e.data().backup_file();
    let good = fs::read(&bak).unwrap();
    assert_eq!(serde_json::from_slice::<Metadata>(&good).unwrap().profiles.len(), 1);
    fs::write(e.data().metadata_file(), br#"{"schema":3}"#).unwrap();
    let result = e.change_settings(&Default::default(), &Default::default());
    assert!(
        fs::read(&bak).unwrap() == good,
        "Missing list accepted and only complete backup overwritten, save = {result:?}"
    );
}
#[test]
fn review31_legacy_bad_row_enters_recovery_without_panicking() {
    let (_t, e) = fixture();
    fs::write(e.data().metadata_file(), br#"{"schema":1,"profiles":[{"route":"desktop"}]}"#).unwrap();
    match e.metadata() {
        Err(Error::Recover(_) | Error::Corrupt(_)) => {}
        Ok(m) if !m.retired.is_empty() => {}
        other => panic!("Expected explicit recovery or preserved row, got {other:?}"),
    }
}
#[test]
fn review31_active_and_archived_conflict_requires_reconfirmation() {
    let (_t, e) = fixture();
    let a = confirmed(&e);
    let b = e.create_next("claude-desktop").unwrap();
    e.put_away(b.id).unwrap();
    let mut m = e.metadata().unwrap();
    m.set_aside[0].profile.dir = a.dir;
    write(&e, &m);
    let after = e.metadata().unwrap();
    assert!(
        !after.profile(a.id).unwrap().may_open_with_others(),
        "Active claimant still auto-opens despite a new duplicate folder warning"
    );
}

#[test]
fn control31_normal_reset_revokes_old_confirmation() {
    let (_t, e) = fixture();
    let p = confirmed(&e);
    assert!(p.may_open_with_others());
    fs::remove_dir(e.folder_of(p.id).unwrap()).unwrap();
    e.start_afresh(p.id).unwrap();
    let m = e.metadata().unwrap();
    let a = m.profile(p.id).unwrap();
    assert_eq!(a.sign_in, SignIn::Pending);
    assert!(a.check.is_none() && a.last_opened.is_none());
}
#[test]
fn control31_restore_while_first_claimant_present_gets_a_distinct_folder() {
    let (_t, e) = fixture();
    let a = e.create_next("claude-desktop").unwrap();
    let b = e.create_next("claude-desktop").unwrap();
    let mut m = e.metadata().unwrap();
    m.profiles[1].dir = a.dir.clone();
    write(&e, &m);
    assert_ne!(e.restore(b.id).unwrap().dir, a.dir);
}

// ---- More of the same kind ----------------------------------------------------------------------

/// What has to be true of a list at any time, whatever happened to it.
fn sound(e: &Engine) -> Metadata {
    let m = e.metadata().unwrap();
    let again = e.metadata().unwrap();
    assert_eq!(m, again, "reading changes nothing");
    let mut folders = std::collections::HashSet::new();
    let mut ids = std::collections::HashSet::new();
    for p in &m.profiles {
        assert!(folders.insert(p.dir.to_lowercase()), "two active copies on {}", p.dir);
    }
    let all = m.profiles.iter().chain(m.set_aside.iter().map(|a| &a.profile));
    all.for_each(|p| assert!(ids.insert(p.id), "one number twice"));
    // Saved and read again, as after a restart, it is the same list.
    e.change_settings(&m.settings, &m.settings).unwrap();
    assert_eq!(e.metadata().unwrap().profiles, m.profiles);
    assert_eq!(e.metadata().unwrap().set_aside, m.set_aside);
    m
}

/// Three entries on one folder, in every order of removing and restoring, across restarts.
#[test]
fn no_order_of_steps_hands_one_login_to_another_copy() {
    for order in [[0, 1, 2], [0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]] {
        for restore_first in [false, true] {
            let (_t, e) = fixture();
            let all =
                [confirmed(&e), e.create_next("claude-desktop").unwrap(), e.create_next("claude-desktop").unwrap()];
            let old = e.folder_of(all[0].id).unwrap();
            fs::write(old.join("marker"), "A").unwrap();
            let mut m = e.metadata().unwrap();
            for p in &mut m.profiles[1..] {
                // The same folder on Windows and macOS, whatever the letters look like.
                p.dir = all[0].dir.clone();
                (p.sign_in, p.last_opened) = (SignIn::Confirmed, Some(5));
                p.check = all[0].check.clone();
            }
            write(&e, &m);
            let m = sound(&e);
            assert_eq!((m.profiles.len(), m.set_aside.len()), (1, 2));
            assert!(m.profiles.iter().all(|p| !p.may_open_with_others()), "nobody is trusted without a look");
            let mut taken = false;
            for (step, n) in order.into_iter().enumerate() {
                let e = Engine::new(e.data().clone());
                let id = all[n].id;
                if e.metadata().unwrap().aside(id).is_some() && (restore_first || step == 0) {
                    let back = e.restore(id).unwrap();
                    assert!(back.dir != all[0].dir && !e.folder_of(id).unwrap().join("marker").exists());
                    assert_eq!((back.sign_in, back.check, back.last_opened), (SignIn::Pending, None, None));
                } else {
                    // The one that holds the folder may take it along once nobody else names it.
                    let holds = e.metadata().unwrap().owns_folder(id) && n == 0;
                    e.remove(id, true).unwrap();
                    if holds {
                        assert!(!old.exists());
                        fs::create_dir(&old).unwrap();
                        fs::write(old.join("marker"), "A").unwrap();
                        taken = true;
                    }
                }
                assert_eq!(fs::read_to_string(old.join("marker")).unwrap(), "A", "{order:?}: the data stays");
                sound(&e);
            }
            // The files that several claimed are still in sight, and can be looked into on purpose.
            if taken {
                continue;
            }
            let m = sound(&e);
            let left = m.set_aside.iter().find(|a| a.profile.dir == all[0].dir).map(|a| a.profile.id);
            let holder = m.profiles.iter().find(|p| p.dir == all[0].dir).map(|p| p.id);
            let id = left.or(holder).expect("nothing lies around unseen");
            assert_eq!(m.any(id).unwrap().sign_in, SignIn::Pending);
        }
    }
}

/// The same number and the same folder at once: solving one does not hide the other.
#[test]
fn a_double_number_does_not_hide_a_shared_folder() {
    let (_t, e) = fixture();
    let a = confirmed(&e);
    e.create_next("claude-desktop").unwrap();
    let mut m = e.metadata().unwrap();
    (m.profiles[1].id, m.profiles[1].dir) = (a.id, a.dir.clone());
    write(&e, &m);
    let m = sound(&e);
    assert_eq!(m.set_aside.len(), 1);
    let aside = &m.set_aside[0];
    assert!(aside.contested && aside.profile.id != a.id);
    assert_ne!(e.restore(aside.profile.id).unwrap().dir, a.dir);
}

/// An entry of a website profile from version 0.2 names the folder too.
#[test]
fn a_retired_entry_counts_as_a_claim() {
    let (_t, e) = fixture();
    let a = confirmed(&e);
    let mut m = e.metadata().unwrap();
    m.retired.push(serde_json::json!({"dir": a.dir, "route": {"kind": "browser"}}));
    write(&e, &m);
    let m = sound(&e);
    assert!(m.profiles.is_empty() && m.set_aside[0].contested);
    assert!(!m.set_aside[0].profile.may_open_with_others());
}

/// A normal archived copy comes back with everything it had.
#[test]
fn putting_away_without_a_conflict_costs_nothing() {
    let (_t, e) = fixture();
    let a = confirmed(&e);
    e.put_away(a.id).unwrap();
    sound(&e);
    assert_eq!(e.restore(a.id).unwrap(), a);
}

// ---- Starting again with an empty folder --------------------------------------------------------

#[test]
fn a_new_start_happens_whole_or_not_at_all() {
    for how in ["temporary file", "rename"] {
        let (_t, e) = fixture();
        let p = confirmed(&e);
        fs::remove_dir(e.folder_of(p.id).unwrap()).unwrap();
        let list = e.data().metadata_file();
        let kept = fs::read(&list).unwrap();
        let folders = || fs::read_dir(e.data().root().join("p")).map_or(0, |d| d.count());
        if how == "temporary file" {
            block_save(&e);
        } else {
            // The last step of saving fails: the backup cannot be written.
            fs::remove_file(e.data().backup_file()).ok();
            fs::create_dir_all(e.data().backup_file().join("in the way")).unwrap();
        }
        let before = folders();
        assert!(e.start_afresh(p.id).is_err(), "{how}");
        assert_eq!(fs::read(&list).unwrap(), kept, "{how}: the list is as it was");
        assert_eq!(folders(), before, "{how}: nothing half made stays behind");
        // Still missing, and said so, also after a restart. Then it works.
        let e = Engine::new(e.data().clone());
        assert!(!e.folder_of(p.id).unwrap().exists());
        for path in [e.data().root().join("profiles.json.new"), e.data().backup_file()] {
            if path.is_dir() {
                fs::remove_dir_all(path).unwrap();
            }
        }
        e.start_afresh(p.id).unwrap();
        let now = e.metadata().unwrap().profile(p.id).unwrap().clone();
        assert_eq!((now.sign_in, now.check, now.last_opened), (SignIn::Pending, None, None));
        assert!(e.folder_of(p.id).unwrap().exists() && now.dir != p.dir);
    }
}

#[test]
fn a_folder_that_came_back_is_not_replaced() {
    let (_t, e) = fixture();
    let p = confirmed(&e);
    fs::write(e.folder_of(p.id).unwrap().join("chat"), "work").unwrap();
    assert!(e.start_afresh(p.id).is_err());
    assert_eq!(fs::read_to_string(e.folder_of(p.id).unwrap().join("chat")).unwrap(), "work");
    assert_eq!(e.metadata().unwrap().profile(p.id), Some(&p));
}

// ---- The list and its backup --------------------------------------------------------------------

/// Whatever is done with an incomplete list, the last complete one survives to the byte.
#[test]
fn nothing_replaces_the_last_good_backup() {
    type Change = fn(&Engine) -> runapart_core::Result<()>;
    let changes: [Change; 4] = [
        |e| e.change_settings(&Default::default(), &Default::default()),
        |e| e.notices_seen(),
        |e| e.create_next("claude-desktop").map(drop),
        |e| e.finish_interrupted_removals(),
    ];
    for incomplete in [
        r#"{"schema":4}"#,
        r#"{"schema":3}"#,
        r#"{"schema":2,"profiles":null}"#,
        r#"{"profiles":[]}"#,
        "{}",
        "[]",
        "",
        "{\"schema\":4,\"prof",
    ] {
        for change in changes {
            let (_t, e) = fixture();
            e.create_next("claude-desktop").unwrap();
            e.create_next("claude-desktop").unwrap();
            let good = fs::read(e.data().backup_file()).unwrap();
            fs::write(e.data().metadata_file(), incomplete).unwrap();
            let _ = Engine::new(e.data().clone()).metadata();
            assert_eq!(fs::read(e.data().metadata_file()).unwrap(), incomplete.as_bytes(), "reading writes nothing");
            let result = change(&e);
            assert_eq!(fs::read(e.data().backup_file()).unwrap(), good, "{incomplete}: {result:?}");
        }
    }
    // An empty list on purpose is a good list.
    let (_t, e) = fixture();
    fs::write(e.data().metadata_file(), r#"{"schema":4,"profiles":[]}"#).unwrap();
    assert!(e.metadata().unwrap().profiles.is_empty());
}

/// An answer only counts for what was on the screen when it was given.
#[test]
fn an_answer_to_an_older_question_changes_nothing() {
    let asked = |e: &Engine| match e.metadata() {
        Err(Error::Recover(recovery)) => recovery,
        other => panic!("{other:?}"),
    };
    for use_backup in [true, false] {
        for change in 0..4 {
            let (_t, e) = fixture();
            e.create_next("claude-desktop").unwrap();
            e.create_next("claude-desktop").unwrap();
            fs::remove_file(e.data().metadata_file()).unwrap();
            let question = asked(&e);
            match change {
                0 => fs::write(e.data().metadata_file(), r#"{"schema":999,"profiles":[],"future":"keep"}"#).unwrap(),
                // Another window was quicker.
                1 => e.recover(true).unwrap(),
                2 => fs::write(e.data().backup_file(), r#"{"schema":3,"profiles":[],"other":1}"#).unwrap(),
                _ => fs::write(e.data().metadata_file(), "half a li").unwrap(),
            }
            let files = || {
                let mut all: Vec<_> = fs::read_dir(e.data().root())
                    .unwrap()
                    .flatten()
                    .map(|f| f.path())
                    .filter(|p| p.is_file())
                    .collect();
                all.sort();
                all.into_iter().map(|p| (p.clone(), fs::read(p).unwrap())).collect::<Vec<_>>()
            };
            let before = files();
            assert!(matches!(e.recover_as_asked(use_backup, &question), Err(Error::Outdated)), "{use_backup} {change}");
            assert_eq!(files(), before, "{use_backup} {change}: every file is as it was");
        }
        // Nothing changed in between: the answer counts.
        let (_t, e) = fixture();
        e.create_next("claude-desktop").unwrap();
        e.create_next("claude-desktop").unwrap();
        fs::write(e.data().metadata_file(), "damaged").unwrap();
        fs::write(e.data().backup_file(), "damaged too").unwrap();
        let question = asked(&e);
        assert!(question.damaged && question.backup.is_none());
        assert!(e.recover_as_asked(true, &question).is_err());
        e.recover_as_asked(false, &asked(&e)).unwrap();
        assert!(e.metadata().unwrap().profiles.is_empty());
    }
}

#[test]
fn odd_rows_of_the_first_format_are_kept_and_good_ones_used() {
    let good = r#"{"id":"00000000-0000-0000-0000-000000000001","app":"x","label":"Good","color":"green","icon":"briefcase",
        "route":{"kind":"desktop","adapter":"claude-desktop"},"dir":"abcdefghij","created_at":5,"sign_in":"wrong-window"}"#;
    let archived = good
        .replace("0001", "0002")
        .replace("Good", "Old")
        .replace("abcdefghij", "bcdefghijk")
        .replace("\"created_at\"", "\"archived_at\":7,\"created_at\"");
    let odd = [
        r#"{"route":"desktop"}"#,
        r#"{"route":7}"#,
        r#"{"route":null}"#,
        "{}",
        r#"{"route":{}}"#,
        r#"{"route":{"kind":3}}"#,
        r#"{"route":{"kind":"desktop"}}"#,
        r#"{"route":{"kind":"desktop","adapter":[]}}"#,
        r#"{"route":{"kind":"browser"},"dir":"cdefghijkl"}"#,
        "3",
        "null",
        r#""text""#,
        "[]",
        r#"{"route":{"kind":"desktop","adapter":"claude-desktop"},"archived_at":"yes"}"#,
    ];
    let (_t, e) = fixture();
    let text = format!(r#"{{"schema":1,"settings":{{"theme":7}},"profiles":[{},{good},{archived}]}}"#, odd.join(","));
    fs::write(e.data().metadata_file(), &text).unwrap();
    let m = sound(&e);
    assert_eq!((m.profiles.len(), m.set_aside.len(), m.retired.len()), (1, 1, odd.len()));
    assert_eq!((m.profiles[0].label.as_str(), m.profiles[0].sign_in), ("Good", SignIn::WrongWindow));
    assert_eq!((m.set_aside[0].profile.label.as_str(), m.set_aside[0].since), ("Old", 7));
    let kept = fs::read_to_string(e.data().root().join("profiles-before-0.3.json")).unwrap();
    assert_eq!(kept, text, "the first format is kept for good");
}

// ---- Removing -----------------------------------------------------------------------------------

/// Cut short anywhere, a copy is afterwards whole and in the list, or gone, or shown as half gone.
#[test]
fn a_removal_can_be_cut_short_anywhere() {
    use runapart_core::engine::{Step, Trial};
    for permanently in [true, false] {
        for step in [Step::Planned, Step::Moved, Step::Begun, Step::Emptied, Step::BinRefuses] {
            for put_away in [false, true] {
                let (t, e) = fixture();
                let bin = t.path().join("test bin");
                fs::create_dir(&bin).unwrap();
                let p = confirmed(&e);
                let other = e.create_next("claude-desktop").unwrap();
                fs::write(e.folder_of(p.id).unwrap().join("chat"), "work").unwrap();
                if put_away {
                    e.put_away(p.id).unwrap();
                }
                let trial = |stop_at| Trial { bin: Some(bin.clone()), stop_at };
                let result = e.clone().with_trial(trial(Some(step))).remove(p.id, permanently);
                let hit = matches!(
                    (step, permanently),
                    (Step::Begun, true) | (Step::BinRefuses, false) | (Step::Planned | Step::Moved | Step::Emptied, _)
                );
                assert_eq!(result.is_err(), hit, "{step:?} {permanently}");

                // The next start, twice, because it can be cut short as well.
                let e = Engine::new(e.data().clone()).with_trial(trial(None));
                e.finish_interrupted_removals().unwrap();
                let once = sound(&e);
                e.finish_interrupted_removals().unwrap();
                assert_eq!(sound(&e), once, "{step:?}: doing it again changes nothing");
                assert!(once.profile(other.id).is_some());

                let marker = e.folder_of(p.id).map(|dir| dir.join("chat"));
                let binned = bin.read_dir().unwrap().count();
                match step {
                    Step::Planned | Step::Moved | Step::BinRefuses if hit => {
                        assert_eq!(once.aside(p.id).is_some(), put_away, "{step:?}: back where it was");
                        assert_eq!(once.any(p.id).unwrap(), &p);
                        assert_eq!(fs::read_to_string(marker.unwrap()).unwrap(), "work");
                    }
                    Step::Begun if hit => {
                        assert!(once.any(p.id).is_none() && once.removing.len() == 1, "in sight, and not usable");
                        assert!(e.open(p.id).is_err());
                        e.finish_removal(p.id).unwrap();
                        assert!(sound(&e).removing.is_empty());
                    }
                    _ => assert!(once.any(p.id).is_none() && once.removing.is_empty(), "{step:?}: gone"),
                }
                assert_eq!(
                    binned,
                    usize::from(!permanently && !matches!(step, Step::Planned | Step::Moved | Step::BinRefuses))
                );
                assert!(!e.data().root().join("bin").join(&p.dir).exists() || !once.removing.is_empty());
            }
        }
    }
}

/// The bin said no. That is never a reason to delete for good.
#[test]
fn a_bin_that_refuses_loses_nothing() {
    use runapart_core::engine::{Step, Trial};
    let (_t, e) = fixture();
    let p = confirmed(&e);
    fs::write(e.folder_of(p.id).unwrap().join("chat"), "work").unwrap();
    let refusing = e.clone().with_trial(Trial { bin: None, stop_at: Some(Step::BinRefuses) });
    assert!(matches!(refusing.remove(p.id, false), Err(Error::Bin(_))));
    assert_eq!(sound(&e).profile(p.id), Some(&p), "at once, without a restart");
    assert_eq!(fs::read_to_string(e.folder_of(p.id).unwrap().join("chat")).unwrap(), "work");
}

/// Starting empty keeps the line in the list and never loses the folder from before.
#[test]
fn a_reset_can_be_cut_short_anywhere() {
    use runapart_core::engine::{Step, Trial};
    for step in [None, Some(Step::Planned), Some(Step::Moved), Some(Step::Emptied), Some(Step::BinRefuses)] {
        let (t, e) = fixture();
        let bin = t.path().join("test bin");
        fs::create_dir(&bin).unwrap();
        let p = confirmed(&e);
        let other = e.create_next("claude-desktop").unwrap();
        fs::write(e.folder_of(p.id).unwrap().join("chat"), "work").unwrap();
        let trial = |stop_at| Trial { bin: Some(bin.clone()), stop_at };
        let result = e.clone().with_trial(trial(step)).reset(p.id);
        assert_eq!(result.is_err(), step.is_some(), "{step:?}");
        let e = Engine::new(e.data().clone()).with_trial(trial(None));
        e.finish_interrupted_removals().unwrap();
        let m = sound(&e);
        assert!(m.removing.is_empty() && m.profile(other.id).is_some());
        // The copy itself: same name, empty folder, nobody signed in.
        let now = m.profile(p.id).unwrap();
        assert_eq!((now.label.as_str(), now.color, now.sign_in), (p.label.as_str(), p.color, SignIn::Pending));
        assert!(now.dir != p.dir && now.last_opened.is_none());
        assert_eq!(fs::read_dir(e.folder_of(p.id).unwrap()).unwrap().count(), 0);
        // What it had: in the bin, or back in the list under a name that says what it is.
        let back: Vec<_> = m.profiles.iter().filter(|q| q.dir == p.dir).collect();
        let binned = bin.read_dir().unwrap().count();
        assert_eq!(back.len() + binned, 1, "{step:?}");
        if let [back] = back[..] {
            assert_eq!(back.label, format!("{} before the reset", p.label));
            assert_eq!(fs::read_to_string(e.folder_of(back.id).unwrap().join("chat")).unwrap(), "work");
        }
    }
}

/// Many windows and shortcuts at the same time, again and again.
#[test]
fn many_changes_at_once_keep_the_list_whole() {
    for _ in 0..20 {
        let (_t, e) = fixture();
        let all: Vec<_> = (0..6).map(|_| e.create_next("claude-desktop").unwrap()).collect();
        let gate = std::sync::Barrier::new(all.len());
        std::thread::scope(|s| {
            for (n, p) in all.iter().enumerate() {
                let (e, gate) = (Engine::new(e.data().clone()), &gate);
                s.spawn(move || {
                    gate.wait();
                    match n % 3 {
                        0 => e.remove(p.id, true).unwrap(),
                        1 => {
                            e.put_away(p.id).unwrap();
                            e.restore(p.id).unwrap();
                        }
                        _ => say(&e, p.id, SignIn::Confirmed),
                    }
                });
            }
        });
        let m = sound(&e);
        assert_eq!((m.profiles.len(), m.set_aside.len(), m.removing.len()), (4, 0, 0));
    }
}

/// From the third review, B2: an older list knows nothing of a report that came after it.
#[test]
fn parallel_backup_fallback_requires_review_before_batch() {
    let (_t, e) = fixture();
    let a = confirmed(&e);
    say(&e, a.id, SignIn::WrongWindow);
    assert!(!e.metadata().unwrap().profile(a.id).unwrap().may_open_with_others());
    fs::write(e.data().metadata_file(), b"damaged synthetic list").unwrap();
    let recovered = e.metadata().unwrap();
    assert!(recovered.recovered.is_some());
    assert!(
        !recovered.profile(a.id).unwrap().may_open_with_others(),
        "Previous confirmation eligible again from backup after WrongWindow"
    );
    // Said again, it counts, and only for the one it was said about.
    let other = e.create_next("claude-desktop").unwrap();
    say(&e, a.id, SignIn::Confirmed);
    let list = sound(&e);
    assert!(list.profile(a.id).unwrap().may_open_with_others());
    assert_eq!(list.profile(other.id).unwrap().sign_in, SignIn::Pending);

    // The same when the list is gone and the person chooses the backup.
    say(&e, a.id, SignIn::WrongWindow);
    fs::remove_file(e.data().metadata_file()).unwrap();
    let Err(Error::Recover(question)) = e.metadata() else { panic!("it asks") };
    e.recover_as_asked(true, &question).unwrap();
    assert_ne!(sound(&e).profile(a.id).unwrap().sign_in, SignIn::Confirmed);
}

/// An added app is in the list of apps, can have copies, and stays as long as it has some.
#[test]
fn an_added_app_stays_as_long_as_it_has_copies() {
    use runapart_core::added::{Added, What};
    let tmp = tempfile::tempdir().unwrap();
    let engine = Engine::new(DataRoot::open(tmp.path().join("data")).unwrap());
    let mac = |name: &str, bundle: &str| {
        Added::new(name, What::MacApp { bundle: bundle.into(), team: "T".into(), editor: false }).unwrap()
    };
    let app = engine.add_app(mac("Example", "org.example.app")).unwrap();
    assert_eq!(engine.add_app(mac("Other name", "org.example.app")).unwrap().id, app.id, "the same app is there once");
    assert!(engine.add_app(mac("Poe", "com.quora.poe.electron")).is_err(), "it is supported");
    let site = What::Site { address: "https://chat.example.com/".into() };
    assert!(engine.add_app(Added::new("Site", site).unwrap()).is_err(), "only desktop apps");
    let copy = engine.create_next(app.id).unwrap();
    assert_eq!(copy.label, "Example 2");
    assert!(engine.take_app_away(app.id).is_err());
    engine.put_away(copy.id).unwrap();
    assert!(engine.take_app_away(app.id).is_err(), "it could not come back");
    engine.remove(copy.id, true).unwrap();
    engine.take_app_away(app.id).unwrap();
    assert!(engine.metadata().unwrap().added.is_empty());
}

/// From the audit of 0.8.1: an answer that came late confirmed a folder, or an account, that nobody
/// had looked at.
#[test]
fn an_answer_counts_only_for_what_was_looked_at() {
    let (_t, e) = fixture();
    let other = Engine::new(e.data().clone());
    let a = confirmed(&e);
    let seen = Seen::of(&a);
    // Another window reports the wrong account meanwhile.
    say(&other, a.id, SignIn::WrongWindow);
    assert!(matches!(e.set_sign_in(a.id, SignIn::Confirmed, &seen), Err(Error::Outdated)));
    let list = e.metadata().unwrap();
    assert_eq!(list.profile(a.id).unwrap().sign_in, SignIn::WrongWindow);
    // Whoever knows of the report may take it back, also while it was still being saved.
    let knows = Seen { answers: vec![SignIn::Confirmed, SignIn::WrongWindow], ..seen.clone() };
    e.set_sign_in(a.id, SignIn::Confirmed, &knows).unwrap();

    // Opened again since: its window may show somebody else by now.
    let mut m = e.metadata().unwrap();
    m.profiles[0].last_opened = Some(99);
    write(&e, &m);
    assert!(matches!(e.set_sign_in(a.id, SignIn::Confirmed, &knows), Err(Error::Outdated)));
    // A doubt is always heard, as long as it is about these files.
    e.set_sign_in(a.id, SignIn::WrongWindow, &seen).unwrap();

    // Emptied since: nothing that was said before is about the new folder.
    let seen = Seen::of(e.metadata().unwrap().profile(a.id).unwrap());
    other.reset(a.id).unwrap();
    for answer in [SignIn::Confirmed, SignIn::WrongWindow] {
        assert!(matches!(e.set_sign_in(a.id, answer, &seen), Err(Error::Outdated)));
    }
    assert_eq!(e.metadata().unwrap().profile(a.id).unwrap().sign_in, SignIn::Pending);
}

/// The same audit: a check from before 0.4 does not say which build it was about.
#[test]
fn a_check_without_a_mark_is_done_again() {
    use runapart_core::model::{Build, Separation};
    let (_t, e) = fixture();
    let a = confirmed(&e);
    let check = a.check.clone().unwrap();
    let build = Build { version: check.app_version.clone(), mark: "this one".into() };
    assert_eq!(a.separation(check.revision, Some(&build)), Separation::NeedsReview);
    assert!(e.metadata().unwrap().not_together(a.id, check.revision, &build).is_some());
    let mut a = a;
    a.check = Some(Check { mark: Some("this one".into()), ..check.clone() });
    assert_eq!(a.separation(check.revision, Some(&build)), Separation::Verified);
}

/// The same audit: choosing a theme in one window switched on again what another had switched off.
#[test]
fn a_changed_setting_leaves_the_others_alone() {
    use runapart_core::model::{Settings, ThemeChoice};
    let (_t, e) = fixture();
    let other = Engine::new(e.data().clone());
    let both_see = e.metadata().unwrap().settings;
    let off = Settings { ask_links: false, logos: false, ..both_see.clone() };
    e.change_settings(&both_see, &off).unwrap();
    let dark = Settings { theme: ThemeChoice::Dark, ..both_see.clone() };
    other.change_settings(&both_see, &dark).unwrap();
    assert_eq!(e.metadata().unwrap().settings, Settings { theme: ThemeChoice::Dark, ..off });
}
