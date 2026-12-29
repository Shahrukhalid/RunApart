//! `runapart-cli`: the same actions as the window app, for a terminal.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use runapart_core::adapter;
use runapart_core::catalog::{Catalog, REVIEWED_WEB, Surface};
use runapart_core::engine::{Draft, Engine, Inspection, Opened, Readiness, Source, human_size};
use runapart_core::model::{Metadata, Outcome, Profile, RouteKind};
use runapart_core::process::RunState;
use runapart_core::site::Site;
use runapart_core::{Error, Result};
use uuid::Uuid;

#[derive(Parser)]
#[command(
    name = "runapart-cli",
    version,
    about = "One install. Multiple accounts. Side by side.",
    arg_required_else_help = true
)]
struct Cli {
    /// Print machine-readable output where it is supported.
    #[arg(long, global = true)]
    json: bool,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// List profiles.
    List {
        /// Include archived profiles.
        #[arg(long)]
        all: bool,
    },
    /// Show which profiles are open.
    Status,
    /// Find apps and websites by current or former name.
    Search { query: String },
    /// List apps installed on this computer.
    Apps,
    /// Show what an app or website is and which routes it has. Opens nothing.
    Inspect { target: String },
    /// Check that a browser or app keeps profiles apart. Opens temporary windows.
    Check {
        /// For example google-chrome, microsoft-edge or vs-code.
        adapter: String,
        /// How many browser profiles to test together (2 to 5).
        #[arg(long, default_value_t = 2)]
        profiles: usize,
    },
    /// Create empty profiles for an app, a website or a terminal tool.
    Create {
        /// A catalog name such as "chatgpt", an https address, or the path of an app.
        target: String,
        /// Profile names, separated by commas.
        #[arg(long, value_delimiter = ',', default_value = "Personal,Work,Client")]
        names: Vec<String>,
        /// Browser for websites. The first ready one is used if this is left out.
        #[arg(long)]
        browser: Option<String>,
        /// Name to show for a website.
        #[arg(long)]
        title: Option<String>,
    },
    /// Open a profile.
    Open {
        profile: String,
        /// Project folder, for editors.
        #[arg(long)]
        folder: Option<PathBuf>,
    },
    /// Run a terminal tool with a profile. Everything after -- goes to the tool.
    Run {
        profile: String,
        #[arg(last = true)]
        args: Vec<OsString>,
    },
    /// Put a profile away. Its data stays.
    Archive { profile: String },
    /// Bring an archived profile back.
    Restore { profile: String },
    /// Remove an archived profile and its data.
    Remove {
        profile: String,
        /// Confirm the removal.
        #[arg(long)]
        yes: bool,
        /// Delete for good instead of moving to the bin.
        #[arg(long)]
        permanently: bool,
    },
    /// List workspaces, or open one by name.
    Workspace {
        name: Option<String>,
        /// Show what would open, without opening it.
        #[arg(long)]
        preview: bool,
    },
    /// Create a shortcut: on the desktop (Windows) or in Applications/RunApart (macOS).
    Shortcut { profile: String },
    /// Show versions and route states for a support request. No names or addresses.
    Doctor,
}

fn main() -> ExitCode {
    #[cfg(unix)]
    // SAFETY: called before any other thread exists. Restores the usual quiet exit when the
    // reader of a pipe goes away.
    unsafe {
        libc::signal(libc::SIGPIPE, libc::SIG_DFL);
    }
    let cli = Cli::parse();
    match run(&cli) {
        Ok(code) => code,
        Err(e) => {
            eprintln!("{e}");
            if let Error::CheckNeeded { adapter, .. } = &e {
                eprintln!("Run: runapart-cli check {adapter}");
            }
            ExitCode::from(match e {
                Error::Invalid(_) | Error::NotFound(_) => 2,
                Error::Blocked(_) | Error::CheckNeeded { .. } => 3,
                _ => 1,
            })
        }
    }
}

fn run(cli: &Cli) -> Result<ExitCode> {
    let engine = Engine::open_default()?;
    match &cli.command {
        Command::List { all } => {
            let metadata = engine.metadata()?;
            let profiles: Vec<_> = metadata.profiles.iter().filter(|p| *all || p.archived_at.is_none()).collect();
            if cli.json {
                print_json(&profiles)?;
            } else if profiles.is_empty() {
                println!("No profiles yet. Start with: runapart-cli create chatgpt");
            } else {
                for p in profiles {
                    println!("{}", describe(&metadata, p));
                }
            }
        }
        Command::Status => {
            let metadata = engine.metadata()?;
            let states = engine.states()?;
            let mut rows = Vec::new();
            for p in metadata.profiles.iter().filter(|p| p.archived_at.is_none()) {
                let state = match states.get(&p.id) {
                    Some(RunState::Running(pid)) => format!("open (process {pid})"),
                    Some(RunState::Stopped) => "closed".into(),
                    Some(RunState::Unknown(why)) => format!("unknown: {why}"),
                    None => "unknown".into(),
                };
                if cli.json {
                    rows.push(serde_json::json!({ "id": p.id, "state": state }));
                } else {
                    println!("{}  {state}", describe(&metadata, p));
                }
            }
            if cli.json {
                print_json(&rows)?;
            }
        }
        Command::Search { query } => {
            for entry in Catalog::built_in().search(query).into_iter().take(15) {
                println!("{:<28} {:<14} {}", entry.id, entry.surface.label(), entry.review.summary());
            }
        }
        Command::Apps => {
            for app in runapart_core::platform::installed_apps() {
                println!("{}\n    {}", app.name, app.path.display());
            }
        }
        Command::Inspect { target } => inspect(&engine, target)?,
        Command::Check { adapter, profiles } => {
            let evidence = engine.check(adapter, *profiles, &|step| eprintln!("{step}"))?;
            if cli.json {
                print_json(&evidence)?;
            } else {
                println!("{}: {}", evidence.outcome.label(), evidence.detail);
            }
            return Ok(if evidence.outcome == Outcome::Pass { ExitCode::SUCCESS } else { ExitCode::from(3) });
        }
        Command::Create { target, names, browser, title } => {
            let source = source_for(&engine, target, browser.as_deref(), title.as_deref())?;
            let mut drafts = Draft::suggestions(names.len());
            for (draft, name) in drafts.iter_mut().zip(names) {
                draft.label.clone_from(name);
            }
            let created = engine.create(&source, &drafts)?;
            let metadata = engine.metadata()?;
            if cli.json {
                print_json(&created)?;
            } else {
                for p in &created {
                    println!("{}", describe(&metadata, p));
                }
            }
        }
        Command::Open { profile, folder } => {
            let id = find(&engine, profile, false)?;
            let folder = folder.as_deref().map(runapart_core::paths::canonical).transpose()?;
            match engine.open(id, folder.as_deref())? {
                Opened::Started(pid) => println!("Opened (process {pid})."),
                Opened::AlreadyOpen { focused: true } => {
                    println!("Already open. Brought to the front.")
                }
                Opened::AlreadyOpen { focused: false } => println!("Already open."),
            }
        }
        Command::Run { profile, args } => {
            let code = engine.run_terminal(find(&engine, profile, false)?, args)?;
            return Ok(ExitCode::from(u8::try_from(code).unwrap_or(1)));
        }
        Command::Archive { profile } => {
            engine.archive(find(&engine, profile, false)?)?;
            println!("Archived. Its data is kept.");
        }
        Command::Restore { profile } => {
            engine.restore(find(&engine, profile, true)?)?;
            println!("Restored.");
        }
        Command::Remove { profile, yes, permanently } => {
            let id = find(&engine, profile, true)?;
            let size = human_size(engine.size_of(id)?);
            let what = if *permanently { "deleted for good" } else { "moved to the bin" };
            if !yes {
                println!(
                    "This profile and its {size} of data would be {what}. The sign-in on this computer is lost. Add --yes to continue."
                );
                return Ok(ExitCode::from(2));
            }
            engine.remove(id, *permanently)?;
            println!("Removed. {size} {what}.");
        }
        Command::Shortcut { profile } => {
            let app = if cfg!(windows) { "RunApart.exe" } else { "runapart" };
            let program = std::env::current_exe().ok().map(|p| p.with_file_name(app)).filter(|p| p.is_file());
            let program = program.ok_or_else(|| Error::NotFound("The RunApart app next to this command".into()))?;
            println!("Created {}", engine.create_shortcut(find(&engine, profile, false)?, &program)?.display());
        }
        Command::Workspace { name, preview } => workspace(&engine, name.as_deref(), *preview)?,
        Command::Doctor => {
            let lines = engine.doctor()?;
            if cli.json {
                print_json(&lines.into_iter().collect::<std::collections::BTreeMap<_, _>>())?;
            } else {
                for (name, value) in lines {
                    println!("{name}: {value}");
                }
            }
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn print_json(value: &impl serde::Serialize) -> Result<()> {
    println!("{}", serde_json::to_string_pretty(value).map_err(|e| Error::launch(e.to_string()))?);
    Ok(())
}

fn describe(metadata: &Metadata, p: &Profile) -> String {
    let archived = if p.archived_at.is_some() { "  archived" } else { "" };
    format!("{}  {:<18} {:<16} {}{archived}", p.id, metadata.app_name(&p.app), p.label, p.route.kind().label())
}

/// By id, by name, or by "app/name" when a name is used for several apps.
fn find(engine: &Engine, text: &str, archived: bool) -> Result<Uuid> {
    let metadata = engine.metadata()?;
    if let Ok(id) = text.parse::<Uuid>() {
        return metadata.profile(id).map(|p| p.id).ok_or_else(|| Error::NotFound("The profile".into()));
    }
    let want = text.to_lowercase();
    let hits: Vec<&Profile> = metadata
        .profiles
        .iter()
        .filter(|p| p.archived_at.is_some() == archived)
        .filter(|p| {
            let label = p.label.to_lowercase();
            label == want || format!("{}/{label}", p.app) == want
        })
        .collect();
    match hits.as_slice() {
        [one] => Ok(one.id),
        [] => Err(Error::NotFound(format!("A profile called {text}"))),
        many => Err(Error::invalid(format!(
            "Several profiles are called {text}. Use one of: {}",
            many.iter().map(|p| format!("{}/{}", p.app, p.label)).collect::<Vec<_>>().join(", ")
        ))),
    }
}

fn is_path(text: &str) -> bool {
    Path::new(text).is_absolute() || text.starts_with('.') || text.contains('\\')
}

fn pick_browser(engine: &Engine, wanted: Option<&str>) -> Result<String> {
    if let Some(id) = wanted {
        return Ok(id.to_owned());
    }
    let options = engine.browsers()?;
    options
        .iter()
        .find(|b| matches!(b.readiness, Readiness::Ready(_)))
        .or_else(|| options.iter().find(|b| b.app.is_some()))
        .map(|b| b.adapter.id.to_owned())
        .ok_or_else(|| Error::NotFound("Google Chrome or Microsoft Edge".into()))
}

fn source_for(engine: &Engine, target: &str, browser: Option<&str>, title: Option<&str>) -> Result<Source> {
    if is_path(target) {
        return Ok(Source::App(target.into()));
    }
    let id = target.to_lowercase();
    if let Some(adapter) = adapter::get(&id) {
        return match adapter.route {
            RouteKind::Terminal => Ok(Source::Terminal { adapter: id }),
            RouteKind::Desktop => Ok(Source::App(engine.locate(&engine.metadata()?, adapter)?.path)),
            RouteKind::Web => {
                Err(Error::invalid("That is a browser. Name the website or service you want to open in it."))
            }
        };
    }
    if REVIEWED_WEB.contains(&id.as_str()) {
        return Ok(Source::Preset { id, browser: pick_browser(engine, browser)? });
    }
    if let Some(entry) = Catalog::built_in().get(&id) {
        return Err(Error::invalid(match (&entry.candidate_url, entry.surface) {
            (Some(url), Surface::Web) => {
                format!("Check this address yourself first, then use it directly: {url}")
            }
            _ => format!("{}: {}", entry.name, entry.review.summary()),
        }));
    }
    let site = Site::parse(target)?;
    for notice in &site.notices {
        eprintln!("{notice}");
    }
    let name = title.unwrap_or_else(|| site.host.strip_prefix("www.").unwrap_or(&site.host)).to_owned();
    Ok(Source::Website { name, browser: pick_browser(engine, browser)?, site })
}

fn inspect(engine: &Engine, target: &str) -> Result<()> {
    if !is_path(target) {
        let site = Site::parse(target)?;
        println!("Website:  {}\nAddress:  {}", site.host, site.url);
        site.notices.iter().for_each(|n| println!("Note:     {n}"));
        return Ok(());
    }
    let Inspection { app, adapter, readiness, website } = engine.inspect(Path::new(target))?;
    println!(
        "App:       {}\nVersion:   {}\nMade by:   {}",
        app.name,
        app.version,
        app.signer.as_deref().unwrap_or("no valid signature found")
    );
    println!("Program:   {}", app.path.display());
    println!("Route:     {}", adapter.map_or("none", |a| a.route.label()));
    println!("State:     {}", readiness.summary());
    if let Some(site) = website {
        println!("Website:   {} is also available as a website: runapart-cli create {}", site.name, site.id);
    }
    if let Some(adapter) = adapter {
        println!("\nWhat stays separate?");
        for (area, (boundary, why)) in adapter::AREAS.iter().zip(adapter.boundaries) {
            println!("  {area:<28} {:<15} {why}", boundary.label());
        }
    }
    Ok(())
}

fn workspace(engine: &Engine, name: Option<&str>, preview: bool) -> Result<()> {
    let metadata = engine.metadata()?;
    let Some(name) = name else {
        if metadata.workspaces.is_empty() {
            println!("No workspaces yet. Create one in the RunApart window.");
        }
        for w in &metadata.workspaces {
            println!("{}  {} profiles", w.name, w.items.len());
        }
        return Ok(());
    };
    let found = metadata
        .workspaces
        .iter()
        .find(|w| w.name.to_lowercase() == name.to_lowercase())
        .ok_or_else(|| Error::NotFound(format!("A workspace called {name}")))?;
    let plan = engine.preview_workspace(found.id)?;
    plan.warnings.iter().for_each(|w| println!("Note: {w}"));
    if preview {
        for item in &plan.items {
            let state = item
                .problem
                .clone()
                .unwrap_or_else(|| if item.running { "already open".into() } else { "will open".into() });
            println!("{} {}: {state}", item.app_name, item.profile.label);
        }
        return Ok(());
    }
    engine.open_workspace(found.id, None, |item, result| {
        let text = match result {
            Ok(Opened::Started(_)) => "opened".to_owned(),
            Ok(Opened::AlreadyOpen { .. }) => "already open".to_owned(),
            Err(e) => e.to_string(),
        };
        println!("{} {}: {text}", item.app_name, item.profile.label);
    })
}
