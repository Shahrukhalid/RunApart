//! The whole journey with a real, installed browser: check, create three, open together, reopen,
//! archive and remove. Runs only when asked, because it opens windows:
//! `RUNAPART_E2E=google-chrome cargo test -p runapart-testkit --test real_browser -- --nocapture`

mod common;

use std::time::Duration;

use runapart_core::engine::{Draft, Engine, Opened, Readiness, Source};
use runapart_core::model::Outcome;
use runapart_core::process::{RunState, Table, stop_ours};
use runapart_core::{Error, adapter};

#[test]
fn three_profiles_side_by_side() {
    let Ok(browser) = std::env::var("RUNAPART_E2E") else {
        eprintln!("skipped: set RUNAPART_E2E to google-chrome or microsoft-edge");
        return;
    };
    let tmp = tempfile::tempdir().unwrap();
    let engine = Engine::new(common::data(tmp.path()));
    let adapter = adapter::get(&browser).unwrap();
    let app = engine.locate(&engine.metadata().unwrap(), adapter).unwrap();
    eprintln!("{} {} signed by {:?}", app.name, app.version, app.signer);

    let site = runapart_core::site::Site::parse("https://example.com").unwrap();
    let source = Source::Website { site, name: "Example".into(), browser: browser.clone() };
    let profiles = engine.create(&source, &Draft::suggestions(3)).unwrap();
    assert!(
        matches!(engine.open(profiles[0].id, None), Err(Error::CheckNeeded { .. })),
        "nothing opens before the check"
    );

    for count in [2, 3] {
        let check = || engine.check(&browser, count, &|step| eprintln!("  {step}"));
        // A busy test machine may give no result. That is asked again once; a failure never is.
        let result = match check() {
            Err(Error::NoAnswer(name)) => {
                eprintln!("  {name} did not answer in time, trying once more");
                check()
            }
            other => other,
        }
        .unwrap();
        assert_eq!(result.outcome, Outcome::Pass, "{}", result.detail);
        eprintln!("{count} profiles: {}", result.detail);
    }
    assert!(matches!(engine.readiness_of(adapter).unwrap(), Readiness::Ready(_)));

    // Two requests for the same profile at the same moment must give one window.
    let id = profiles[0].id;
    let answers: Vec<_> = std::thread::scope(|s| {
        let jobs: Vec<_> = (0..2)
            .map(|_| {
                let engine = engine.clone();
                s.spawn(move || engine.open(id, None))
            })
            .collect();
        jobs.into_iter().map(|j| j.join().unwrap()).collect()
    });
    let started = answers.iter().filter(|a| matches!(a, Ok(Opened::Started(_)))).count();
    assert_eq!(started, 1, "{answers:?}");
    assert!(answers.iter().all(|a| matches!(a, Ok(_) | Err(Error::Busy(_)))), "{answers:?}");

    for p in &profiles[1..] {
        assert!(matches!(engine.open(p.id, None), Ok(Opened::Started(_))));
    }
    let running = |engine: &Engine| {
        let states = engine.states().unwrap();
        profiles.iter().filter(|p| matches!(states[&p.id], RunState::Running(_))).count()
    };
    assert_eq!(running(&engine), 3);
    // A second engine, as after restarting RunApart, recognises the same windows.
    let restarted = Engine::new(engine.data().clone());
    assert_eq!(running(&restarted), 3);
    assert!(matches!(restarted.open(profiles[1].id, None), Ok(Opened::AlreadyOpen { .. })));
    assert!(matches!(restarted.archive(profiles[1].id), Err(Error::Blocked(_))), "an open profile cannot be put away");

    for p in &profiles {
        let dir = engine.data().profile_dir(&p.dir).unwrap().join("d");
        let owner = Table::scan().unwrap().owner_of(&dir).cloned().unwrap();
        stop_ours(&owner, Duration::from_secs(15));
    }
    let deadline = std::time::Instant::now() + Duration::from_secs(20);
    while !engine.states().unwrap().values().all(|s| *s == RunState::Stopped) {
        assert!(std::time::Instant::now() < deadline, "{:?}", engine.states());
        std::thread::sleep(Duration::from_millis(500));
    }
    // The shortcut goes to its usual place and leaves together with its profile.
    let shortcut = engine.create_shortcut(profiles[2].id, &std::env::current_exe().unwrap());
    if cfg!(any(target_os = "macos", windows)) {
        assert!(shortcut.as_ref().unwrap().exists());
        assert!(engine.create_shortcut(profiles[2].id, &std::env::current_exe().unwrap()).is_err(), "never replaced");
    }
    engine.archive(profiles[2].id).unwrap();
    assert!(engine.size_of(profiles[2].id).unwrap() > 0);
    engine.remove(profiles[2].id, true).unwrap();
    assert_eq!(engine.metadata().unwrap().profiles.len(), 2);
    assert!(shortcut.map_or(true, |path| !path.exists()));
}
