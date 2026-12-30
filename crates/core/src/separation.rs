//! The checks that decide whether a route may be used. They look for a mix-up and treat anything
//! unclear as a failure.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::adapter::{Adapter, Target};
use crate::error::{Error, Result};
use crate::fixture::{Fixture, Phase, Report, Seen};
use crate::model::{AppIdentity, Outcome};
use crate::paths::{DataRoot, remove_tree};
use crate::process::{self, Proc, Table};

/// A busy computer can take a minute to show the first page of a new profile.
const STEP: Duration = Duration::from_secs(120);
/// After this, the person is told why nothing happens and the window is looked for.
const LONG: Duration = Duration::from_secs(20);
const PATIENCE: Duration = Duration::from_secs(12);

pub type Progress<'a> = &'a (dyn Fn(&str) + Sync);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Verdict {
    pub outcome: Outcome,
    pub detail: String,
}

impl Verdict {
    fn fail(detail: impl Into<String>) -> Self {
        Self { outcome: Outcome::Fail, detail: detail.into() }
    }
}

/// Temporary folders and copies, cleaned up however the check ends.
struct Bench {
    dir: PathBuf,
    running: Vec<(usize, Proc)>,
}

impl Bench {
    fn new(data: &DataRoot) -> Result<Self> {
        Ok(Self { dir: data.check_dir()?, running: Vec::new() })
    }
    fn slot(&self, slot: usize) -> PathBuf {
        self.dir.join(slot.to_string())
    }
    fn stop_all(&mut self) {
        for (_, proc) in self.running.drain(..) {
            process::stop_ours(&proc, PATIENCE);
        }
    }
}

impl Drop for Bench {
    fn drop(&mut self) {
        self.stop_all();
        let _ = remove_tree(&self.dir);
    }
}

/// Opens one local page in `count` empty profiles at once, gives each a different marker, then
/// closes everything and reopens in reverse order.
pub fn check_browser(
    adapter: &Adapter,
    app: &AppIdentity,
    data: &DataRoot,
    count: usize,
    progress: Progress<'_>,
) -> Result<Verdict> {
    check_browser_within(adapter, app, data, count, STEP, progress)
}

/// The same with another limit for each answer.
pub fn check_browser_within(
    adapter: &Adapter,
    app: &AppIdentity,
    data: &DataRoot,
    count: usize,
    limit: Duration,
    progress: Progress<'_>,
) -> Result<Verdict> {
    let fixture = Fixture::start(count)?;
    let mut bench = Bench::new(data)?;

    let open = |bench: &mut Bench, slot: usize, phase: Phase| -> Result<()> {
        let dir = bench.slot(slot);
        crate::paths::create_private(&dir)?;
        let plan = adapter.plan(app, &dir, Target::Url { url: &fixture.url(slot, phase), window: "RunApart check" })?;
        let proc = process::start(&plan, Duration::from_millis(400))?;
        bench.running.push((slot, proc));
        Ok(())
    };

    for slot in 0..count {
        progress(&format!("Opening test profile {} of {count}", slot + 1));
        if let Err(e) = open(&mut bench, slot, Phase::Write) {
            return Ok(Verdict::fail(e.to_string()));
        }
    }
    // Nothing is recorded when a running browser is only slow. A window that is not there at all
    // was handed to another copy, and that is a failure.
    let answer = |bench: &Bench, slot: usize, phase: Phase| -> Result<Option<Report>> {
        let first = limit.min(LONG);
        if let Some(report) = fixture.wait_for(slot, phase, first) {
            return Ok(Some(report));
        }
        let runs = || Ok::<_, Error>(Table::scan()?.owner_of(&bench.slot(slot).join("d")).is_some());
        if !runs()? {
            return Ok(None);
        }
        progress("The browser is slow to answer. Still waiting");
        if let Some(report) = fixture.wait_for(slot, phase, limit - first) {
            return Ok(Some(report));
        }
        if runs()? { Err(Error::NoAnswer(adapter.name.to_owned())) } else { Ok(None) }
    };
    let nothing = Seen::default();
    for slot in 0..count {
        let Some(report) = answer(&bench, slot, Phase::Write)? else {
            return Ok(Verdict::fail(format!("Test profile {} did not open its own window.", slot + 1)));
        };
        if report.before != nothing {
            return Ok(Verdict::fail("A new profile already contained data from another one."));
        }
        if let Some(problem) = judge(&fixture, slot, &report) {
            return Ok(Verdict::fail(problem));
        }
    }

    progress("Checking all profiles while they are open together");
    let table = Table::scan()?;
    let mut pids: Vec<u32> =
        (0..count).filter_map(|slot| table.owner_of(&bench.slot(slot).join("d")).map(|p| p.pid)).collect();
    pids.sort_unstable();
    pids.dedup();
    if pids.len() != count {
        return Ok(Verdict::fail("The test profiles did not stay open side by side."));
    }
    (0..count).for_each(|slot| fixture.announce(slot, Phase::Read));
    for slot in 0..count {
        let Some(report) = answer(&bench, slot, Phase::Read)? else {
            return Ok(Verdict::fail(format!("Test profile {} closed by itself.", slot + 1)));
        };
        if let Some(problem) = judge(&fixture, slot, &report) {
            return Ok(Verdict::fail(problem));
        }
    }

    progress("Closing the test profiles");
    (0..count).for_each(|slot| fixture.announce(slot, Phase::Close));
    std::thread::sleep(Duration::from_millis(1500));
    bench.stop_all();

    (0..count).for_each(|slot| fixture.announce(slot, Phase::Reopen));
    for slot in (0..count).rev() {
        progress(&format!("Reopening test profile {} of {count}", slot + 1));
        if let Err(e) = open(&mut bench, slot, Phase::Reopen) {
            return Ok(Verdict::fail(e.to_string()));
        }
    }
    for slot in 0..count {
        let Some(report) = answer(&bench, slot, Phase::Reopen)? else {
            return Ok(Verdict::fail(format!("Test profile {} did not open its own window again.", slot + 1)));
        };
        if let Some(problem) = judge(&fixture, slot, &report) {
            return Ok(Verdict::fail(problem));
        }
    }
    (0..count).for_each(|slot| fixture.announce(slot, Phase::Close));
    std::thread::sleep(Duration::from_millis(800));
    Ok(Verdict {
        outcome: Outcome::Pass,
        detail: format!(
            "{count} profiles kept their own cookies and storage while open together and after reopening in reverse order. This tests the browser, not website accounts."
        ),
    })
}

fn judge(fixture: &Fixture, slot: usize, report: &Report) -> Option<String> {
    let own = Seen { cookie: format!("runapart={}", fixture.marker(slot)), storage: fixture.marker(slot).to_owned() };
    if report.after == own {
        return None;
    }
    let text = format!("{} {}", report.after.cookie, report.after.storage);
    let foreign = fixture.markers().iter().enumerate().any(|(other, marker)| other != slot && text.contains(marker));
    Some(if foreign {
        format!("Test profile {} received another profile's data.", slot + 1)
    } else {
        format!("Test profile {} did not keep its own data.", slot + 1)
    })
}

type Listing = BTreeMap<PathBuf, (u64, Option<std::time::SystemTime>)>;

/// Two levels are enough to notice an app writing to its normal folder.
fn listing(root: &Path) -> Listing {
    let mut found = Listing::new();
    let mut stack = vec![(root.to_owned(), 0)];
    while let Some((dir, depth)) = stack.pop() {
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let Ok(meta) = std::fs::symlink_metadata(entry.path()) else {
                continue;
            };
            if meta.is_dir() && !crate::paths::is_link(&meta) && depth < 2 {
                stack.push((entry.path(), depth + 1));
            }
            found.insert(entry.path(), (if meta.is_dir() { 0 } else { meta.len() }, meta.modified().ok()));
            if found.len() > 20_000 {
                return found;
            }
        }
    }
    found
}

/// Starts two empty copies of a desktop app and makes sure that each uses only its own folder and
/// that the app's normal folder is not touched. Nobody signs in.
pub fn check_desktop(
    adapter: &Adapter,
    app: &AppIdentity,
    data: &DataRoot,
    normal: Option<PathBuf>,
    progress: Progress<'_>,
) -> Result<Verdict> {
    if !Table::scan()?.of_app(&app.executable).is_empty() {
        return Err(Error::blocked(format!(
            "Close every {} window first. The check needs to see that your normal copy stays untouched.",
            adapter.name
        )));
    }
    let before = normal.as_deref().map(listing);
    let touched = || match (&normal, &before) {
        (Some(dir), Some(before)) => &listing(dir) != before,
        _ => false,
    };
    const TOUCHED: &str = "The app also wrote to its normal folder, so your normal account is not kept apart.";
    let mut bench = Bench::new(data)?;
    for (slot, name) in ["first", "second"].into_iter().enumerate() {
        progress(&format!("Opening a {name} empty copy"));
        let dir = bench.slot(slot);
        crate::paths::create_private(&dir)?;
        let plan = adapter.plan(app, &dir, Target::Nothing)?;
        match process::start(&plan, Duration::from_secs(8)) {
            Ok(proc) => bench.running.push((slot, proc)),
            Err(e) => return Ok(Verdict::fail(e.to_string())),
        }
        if touched() {
            return Ok(Verdict::fail(TOUCHED));
        }
    }
    progress("Checking both copies while they are open");
    std::thread::sleep(Duration::from_secs(4));
    let table = Table::scan()?;
    let alive = |slot: usize| table.owner_of(&bench.slot(slot).join("d")).map(|p| p.pid);
    match (alive(0), alive(1)) {
        (Some(a), Some(b)) if a != b => {}
        _ => {
            return Ok(Verdict::fail("The two copies did not stay open side by side."));
        }
    }
    for slot in 0..2 {
        if listing(&bench.slot(slot).join("d")).len() < 3 {
            return Ok(Verdict::fail("A copy did not store its data in its own folder."));
        }
    }
    progress("Closing the test copies");
    bench.stop_all();
    if touched() {
        return Ok(Verdict::fail(TOUCHED));
    }
    Ok(Verdict {
        outcome: Outcome::Pass,
        detail: "Two empty copies ran side by side, each with its own folder, and the normal folder did not change. Signing in with two accounts was not tested.".into(),
    })
}
