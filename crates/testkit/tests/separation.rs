//! The checks must tell a well-behaved app from one that only looks separate.

mod common;

use common::{data, install};
use runapart_core::adapter;
use runapart_core::model::Outcome;
use runapart_core::process::Table;
use runapart_core::separation::{Verdict, check_browser, check_browser_within, check_desktop};
use runapart_core::{Engine, Error};

fn browser(mode: &str, count: usize) -> Verdict {
    let tmp = tempfile::tempdir().unwrap();
    let (app, _) = install(tmp.path(), mode);
    let data = data(tmp.path());
    let verdict = check_browser(adapter::get("google-chrome").unwrap(), &app, &data, count, &|_| {}).unwrap();
    assert!(Table::scan().unwrap().of_app(&app.executable).is_empty(), "test copies must be closed");
    assert_eq!(std::fs::read_dir(data.root().join("check")).unwrap().count(), 0, "temporary folders must be removed");
    verdict
}

fn desktop(mode: &str) -> Verdict {
    let tmp = tempfile::tempdir().unwrap();
    let (app, normal) = install(tmp.path(), mode);
    std::fs::create_dir_all(&normal).unwrap();
    std::fs::write(normal.join("Preferences"), "the normal account").unwrap();
    let data = data(tmp.path());
    let verdict = check_desktop(adapter::get("vs-code").unwrap(), &app, &data, Some(normal), &|_| {}).unwrap();
    assert!(Table::scan().unwrap().of_app(&app.executable).is_empty(), "test copies must be closed");
    verdict
}

#[test]
fn a_separate_browser_passes_with_three_profiles() {
    let verdict = browser("honest", 3);
    assert_eq!(verdict.outcome, Outcome::Pass, "{}", verdict.detail);
}

#[test]
fn a_browser_that_ignores_its_folder_fails() {
    let verdict = browser("shared", 2);
    assert_eq!(verdict.outcome, Outcome::Fail, "{}", verdict.detail);
}

#[test]
fn a_browser_that_hands_over_to_an_open_copy_fails() {
    let verdict = browser("single", 2);
    assert_eq!(verdict.outcome, Outcome::Fail, "{}", verdict.detail);
}

/// Slow is not the same as mixed up: there is no result, nothing is recorded and nothing opens.
#[test]
fn a_browser_that_does_not_answer_gives_no_result() {
    let tmp = tempfile::tempdir().unwrap();
    let (app, _) = install(tmp.path(), "silent");
    let data = data(tmp.path());
    let chrome = adapter::get("google-chrome").unwrap();
    let limit = std::time::Duration::from_secs(4);
    let result = check_browser_within(chrome, &app, &data, 2, limit, &|_| {});
    assert!(matches!(result, Err(Error::NoAnswer(_))), "{result:?}");
    assert!(Table::scan().unwrap().of_app(&app.executable).is_empty(), "test copies must be closed");
    assert!(Engine::new(data).metadata().unwrap().evidence.is_empty());
}

#[test]
fn a_separate_desktop_app_passes() {
    let verdict = desktop("honest");
    assert_eq!(verdict.outcome, Outcome::Pass, "{}", verdict.detail);
}

#[test]
fn a_desktop_app_that_touches_the_normal_folder_fails() {
    for mode in ["leaky", "shared"] {
        let verdict = desktop(mode);
        assert_eq!(verdict.outcome, Outcome::Fail, "{mode}: {}", verdict.detail);
    }
}

#[test]
fn a_desktop_app_that_hands_over_to_an_open_copy_fails() {
    // The lock lives in the common folder, so watch a different one.
    let tmp = tempfile::tempdir().unwrap();
    let (app, _) = install(tmp.path(), "single");
    let verdict = check_desktop(adapter::get("vs-code").unwrap(), &app, &data(tmp.path()), None, &|_| {}).unwrap();
    assert_eq!(verdict.outcome, Outcome::Fail, "{}", verdict.detail);
}
