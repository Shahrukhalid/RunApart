//! New versions of RunApart itself, as the window sees them. The work is done beside the window by
//! `runapart-update`; here is what came of it and what the person may do next.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use eframe::egui::Context;
use runapart_update::install::{Failed, Unfit};
use runapart_update::{Checked, Installed, Memory, Offer, Outcome, Refused, Trouble, Updater, Wishes, state};

/// The start of RunApart is for the person. This comes after.
const REST: Duration = Duration::from_secs(5);
const DAY: u64 = 24 * 3600;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Step {
    #[default]
    Idle,
    Checking,
    Newest,
    Found(Offer),
    /// And how much of it is there.
    Loading(Offer, u64),
    Ready(Offer),
    Installing(Offer),
    Restarting,
    /// What went wrong, and the version it was about.
    Wrong(Wrong, Option<Offer>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Wrong {
    Trouble(Trouble),
    Refused(Refused),
    Failed(Failed),
}

/// What the person asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Wish {
    /// Shows the dialog, and looks if nothing is known yet.
    Show,
    Hide,
    Check,
    Download,
    Stop,
    Install,
    Later,
    Skip,
    Set(Wishes),
}

enum Told {
    Checked(Checked),
    Have(u64),
    Loaded(Offer, Result<(), Trouble>),
    Installed(Offer, Result<Installed, Failed>),
}

pub struct News {
    updater: Option<Arc<Updater>>,
    pub step: Step,
    pub open: bool,
    pub memory: Memory,
    /// What came of the last change. Said once.
    pub outcome: Option<Outcome>,
    /// The person asked, so the answer is shown whatever it is.
    by_hand: bool,
    stop: Arc<AtomicBool>,
    to: Sender<Told>,
    from: Receiver<Told>,
    begin: Instant,
    frames: u8,
    installed: Option<Installed>,
    pretend: bool,
}

impl Default for News {
    fn default() -> Self {
        let (to, from) = channel();
        Self {
            updater: None,
            step: Step::Idle,
            open: false,
            memory: Memory::default(),
            outcome: None,
            by_hand: false,
            stop: Arc::default(),
            to,
            from,
            begin: Instant::now(),
            frames: 0,
            installed: None,
            pretend: false,
        }
    }
}

impl News {
    pub fn new(updater: Option<Updater>) -> Self {
        let mut news = Self { updater: updater.map(Arc::new), ..Self::default() };
        if let Some(updater) = &news.updater {
            news.memory = updater.memory();
            if let Some(offer) = news.memory.ready.clone().filter(|o| o.version > runapart_update::version()) {
                news.step = Step::Ready(offer);
            }
        }
        news
    }

    /// For pictures and tests: a state without anything behind it.
    #[doc(hidden)]
    pub fn preview(step: Step, memory: Memory) -> Self {
        Self { step, memory, open: true, pretend: true, ..Self::default() }
    }

    /// Whether this RunApart looks for new versions at all.
    pub fn is_on(&self) -> bool {
        self.updater.is_some() || self.pretend
    }

    /// Why it cannot replace itself where it is, if so.
    pub fn unfit(&self) -> Option<Unfit> {
        self.updater.as_ref()?.place().err()
    }

    /// Called with every frame. Costs nothing while there is nothing to do.
    pub fn tick(&mut self, ctx: &Context) {
        while let Ok(told) = self.from.try_recv() {
            self.hear(told, ctx);
        }
        let Some(updater) = &self.updater else { return };
        self.frames = self.frames.saturating_add(1);
        if self.frames == 3 {
            // The window was drawn and shown, so this version works here.
            updater.arrived();
            self.outcome = updater.outcome();
            self.memory = updater.memory();
        } else if self.frames < 3 {
            ctx.request_repaint();
        }
        let waited = self.begin.elapsed();
        if waited < REST {
            ctx.request_repaint_after(REST - waited);
        } else if matches!(self.step, Step::Idle | Step::Newest | Step::Ready(_) | Step::Wrong(..))
            && !self.open
            && self.memory.is_due(state::now())
        {
            self.check(ctx, false);
        } else {
            // A window that is open for days hears of it too.
            ctx.request_repaint_after(Duration::from_secs(3600));
        }
    }

    pub fn wish(&mut self, wish: Wish, ctx: &Context) {
        match wish {
            Wish::Show => {
                self.open = true;
                if matches!(self.step, Step::Idle | Step::Newest | Step::Wrong(..)) {
                    self.check(ctx, true);
                }
            }
            Wish::Hide => self.open = false,
            Wish::Check => self.check(ctx, true),
            Wish::Download => self.download(ctx),
            Wish::Stop => self.stop.store(true, Ordering::Relaxed),
            Wish::Install => self.install(ctx),
            Wish::Later => {
                self.open = false;
                self.remember(|m| m.later = Some(state::now() + DAY));
            }
            Wish::Skip => {
                self.open = false;
                let version = self.offer().map(|o| o.version.clone());
                self.remember(|m| m.skipped = version);
            }
            Wish::Set(wishes) => self.remember(|m| m.wishes = wishes),
        }
    }

    fn remember(&mut self, change: impl FnOnce(&mut Memory)) {
        match &self.updater {
            Some(updater) => {
                updater.remember(change);
                self.memory = updater.memory();
            }
            None => change(&mut self.memory),
        }
    }

    pub fn offer(&self) -> Option<&Offer> {
        match &self.step {
            Step::Found(offer)
            | Step::Loading(offer, _)
            | Step::Ready(offer)
            | Step::Installing(offer)
            | Step::Wrong(_, Some(offer)) => Some(offer),
            _ => None,
        }
    }

    /// Whether the person wants to hear of what was found.
    pub fn may_tell(&self) -> bool {
        self.offer().is_some_and(|o| self.memory.may_tell(&o.version, state::now()))
    }

    fn work(&self, ctx: &Context, job: impl FnOnce(&Updater) -> Told + Send + 'static) {
        let Some(updater) = self.updater.clone() else { return };
        let (to, ctx) = (self.to.clone(), ctx.clone());
        std::thread::spawn(move || {
            let _ = to.send(job(&updater));
            ctx.request_repaint();
        });
    }

    fn check(&mut self, ctx: &Context, by_hand: bool) {
        self.by_hand |= by_hand;
        if self.updater.is_none() || matches!(self.step, Step::Checking | Step::Loading(..) | Step::Installing(_)) {
            return;
        }
        if by_hand {
            self.step = Step::Checking;
        }
        self.memory.tried = Some(state::now());
        self.work(ctx, |updater| Told::Checked(updater.check()));
    }

    fn download(&mut self, ctx: &Context) {
        let Some(offer) = self.offer().cloned() else { return };
        if self.updater.is_none() || matches!(self.step, Step::Loading(..) | Step::Installing(_)) {
            return;
        }
        self.step = Step::Loading(offer.clone(), 0);
        self.stop = Arc::default();
        let (stop, to, repaint) = (self.stop.clone(), self.to.clone(), ctx.clone());
        self.work(ctx, move |updater| {
            let last = std::cell::Cell::new(Instant::now());
            let done = updater.download(&offer, &|have| {
                if last.get().elapsed() > Duration::from_millis(100) {
                    last.set(Instant::now());
                    let _ = to.send(Told::Have(have));
                    repaint.request_repaint();
                }
                !stop.load(Ordering::Relaxed)
            });
            Told::Loaded(offer, done)
        });
    }

    fn install(&mut self, ctx: &Context) {
        let Step::Ready(offer) = &self.step else { return };
        let offer = offer.clone();
        self.step = Step::Installing(offer.clone());
        self.work(ctx, move |updater| {
            let done = updater.install(&offer);
            Told::Installed(offer, done)
        });
    }

    fn hear(&mut self, told: Told, ctx: &Context) {
        match told {
            Told::Have(have) => {
                if let Step::Loading(_, had) = &mut self.step {
                    *had = have;
                }
            }
            Told::Checked(checked) => {
                let by_hand = std::mem::take(&mut self.by_hand);
                self.memory = self.updater.as_ref().map(|u| u.memory()).unwrap_or_default();
                let ready = |offer: &Offer| self.memory.ready.as_ref() == Some(offer);
                match checked {
                    Checked::Newest => self.step = Step::Newest,
                    Checked::New(offer) => {
                        self.step = if ready(&offer) { Step::Ready(offer) } else { Step::Found(offer) };
                        let quietly = self.memory.wishes.download && self.unfit().is_none();
                        if matches!(self.step, Step::Found(_)) && !by_hand && quietly && self.may_tell() {
                            self.download(ctx);
                        }
                    }
                    // Nobody asked, and nothing is lost: it is tried again later.
                    Checked::Trouble(_) | Checked::Refused(Refused::NoPackage | Refused::NotForUs) if !by_hand => {}
                    Checked::Trouble(e) => self.step = Step::Wrong(Wrong::Trouble(e), None),
                    Checked::Refused(e) => self.step = Step::Wrong(Wrong::Refused(e), None),
                }
            }
            Told::Loaded(offer, done) => {
                self.memory = self.updater.as_ref().map(|u| u.memory()).unwrap_or_default();
                self.step = match done {
                    Ok(()) => Step::Ready(offer),
                    Err(Trouble::Stopped) => Step::Found(offer),
                    Err(e) => Step::Wrong(Wrong::Trouble(e), Some(offer)),
                };
            }
            Told::Installed(offer, done) => match done {
                Ok(installed) => {
                    self.installed = Some(installed);
                    self.step = Step::Restarting;
                    ctx.send_viewport_cmd(eframe::egui::ViewportCommand::Close);
                }
                Err(e) => self.step = Step::Wrong(Wrong::Failed(e), Some(offer)),
            },
        }
        #[cfg(feature = "trial-updates")]
        if std::env::var_os("RUNAPART_TRIAL_GO").is_some() && (self.may_tell() || self.offer().is_none()) {
            match self.step {
                Step::Found(_) => self.download(ctx),
                Step::Ready(_) => self.install(ctx),
                Step::Wrong(..) => eprintln!("TRIAL {:?}", self.step),
                _ => {}
            }
        }
    }

    /// Whether something is left to do after the window is closed.
    pub fn has_more(&self) -> bool {
        self.installed.is_some() || (matches!(self.step, Step::Ready(_)) && self.memory.wishes.install)
    }

    /// The end of this program: starts the new version, or puts it in place for the next start.
    pub fn finish(&mut self) {
        let Some(updater) = &self.updater else { return };
        if let Some(installed) = self.installed.take() {
            updater.hand_over(installed);
        } else if self.memory.wishes.install
            && let Step::Ready(offer) = &self.step
            && self.memory.may_tell(&offer.version, state::now())
        {
            let _ = updater.install(offer);
        }
    }
}

impl Wrong {
    /// A title, what happened, and what helps.
    pub fn words(&self) -> (&'static str, String) {
        let (title, words) = match self {
            Self::Trouble(Trouble::Offline) => {
                ("No connection", "RunApart cannot reach GitHub. Check your internet connection and try again.")
            }
            Self::Trouble(Trouble::Server(_)) => {
                ("Nothing to read", "GitHub did not have the file. Try again later, or look at the downloads page.")
            }
            Self::Trouble(Trouble::CutOff) => {
                ("Download not finished", "The connection was cut off. What was there is deleted. Try again.")
            }
            Self::Trouble(Trouble::Disk(why)) => return ("Download not saved", why.clone()),
            Self::Trouble(Trouble::Stopped) => ("Stopped", "The download was stopped."),
            Self::Trouble(Trouble::Changed | Trouble::Elsewhere) | Self::Failed(Failed::NotGenuine) => (
                "Not the real file",
                "The download is not what Nexonic Technologies published. It was deleted, and nothing was changed.",
            ),
            Self::Refused(Refused::Untrusted | Refused::Malformed) => (
                "Answer not trusted",
                "What came back is not signed by Nexonic Technologies. RunApart ignores it, and nothing was changed.",
            ),
            Self::Refused(Refused::Replayed) => (
                "Answer out of date",
                "What came back is older than what RunApart saw before. It is ignored, and nothing was changed.",
            ),
            Self::Refused(Refused::NotForUs | Refused::NoPackage) => {
                ("Nothing for this computer", "There is no new version for this system. Look at the downloads page.")
            }
            Self::Refused(Refused::TooOld) => (
                "Download it once by hand",
                "This version is too old to update by itself. Download the new one and install it over this one. Your profiles stay.",
            ),
            Self::Failed(Failed::Busy) => {
                ("Already at it", "Another RunApart is being updated right now. Close this one and open it again.")
            }
            Self::Failed(Failed::Unfit(why)) => return ("Download it by hand", unfit(*why).to_owned()),
            Self::Failed(Failed::Step(why)) => {
                return ("Not installed", format!("{why} The version you have goes on working."));
            }
        };
        (title, words.to_owned())
    }

    /// Whether trying once more could help.
    pub fn may_help(&self) -> bool {
        !matches!(
            self,
            Self::Refused(Refused::TooOld | Refused::NoPackage | Refused::NotForUs) | Self::Failed(Failed::Unfit(_))
        )
    }
}

pub fn unfit(why: Unfit) -> &'static str {
    match why {
        Unfit::NotInstalled => {
            "RunApart was not moved to your Applications folder, so it cannot replace itself. Move it there, or download the new version."
        }
        Unfit::NoRight => {
            "RunApart may not write where it is installed. Download the new version and install it over this one. Your profiles stay."
        }
        Unfit::Unknown => {
            "This RunApart was not installed in the usual way. Download the new version. Your profiles stay."
        }
    }
}
