//! What a profile row says and does. Pure logic, so every case is tested without a window.
//!
//! Three things are kept apart on purpose: whether the profile is open, whether its app passed
//! the check, and whether the person finished setting it up.

use runapart_core::engine::Readiness;
use runapart_core::model::{Profile, RouteKind, SignIn};
use runapart_core::process::RunState;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowAction {
    Open,
    SetUp,
    Opening,
    Focus,
    ShowDetails,
    CheckStatus,
    ReviewUpdate,
    RunCheck,
    ViewLimitation,
    ReviewProblem,
    CopyCommand,
}

impl RowAction {
    pub fn label(self) -> &'static str {
        match self {
            Self::Open => "Open",
            Self::SetUp => "Set up",
            Self::Opening => "Opening…",
            Self::Focus => "Focus",
            Self::ShowDetails => "Show details",
            Self::CheckStatus => "Check status",
            Self::ReviewUpdate => "Review update",
            Self::RunCheck => "Run check",
            Self::ViewLimitation => "View limitation",
            Self::ReviewProblem => "Review problem",
            Self::CopyCommand => "Copy command",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Closed,
    Opening,
    Running,
    Unknown,
    /// Terminal tools run in the person's own terminal.
    InTerminal,
}

impl Status {
    pub fn label(self) -> &'static str {
        match self {
            Self::Closed => "Not open",
            Self::Opening => "Opening…",
            Self::Running => "Open",
            Self::Unknown => "Can't confirm",
            Self::InTerminal => "In use",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RowView {
    pub status: Status,
    pub action: RowAction,
    /// Something to know before using it. Replaces the quiet second line.
    pub caution: Option<String>,
}

pub struct RowInput<'a> {
    pub profile: &'a Profile,
    pub state: &'a RunState,
    pub readiness: Option<&'a Readiness>,
    pub opening: bool,
    /// The system refused to bring its window forward last time.
    pub cannot_focus: bool,
    pub failed: bool,
}

pub fn view(input: &RowInput<'_>) -> RowView {
    let RowInput { profile, state, readiness, opening, cannot_focus, failed } = *input;
    let terminal = profile.route.kind() == RouteKind::Terminal;
    let status = match state {
        _ if opening => Status::Opening,
        RunState::Running(_) => Status::Running,
        RunState::Unknown(_) if terminal => Status::InTerminal,
        RunState::Unknown(_) => Status::Unknown,
        RunState::Stopped => Status::Closed,
    };
    let caution = match readiness {
        _ if profile.sign_in == SignIn::WrongWindow => Some("A sign-in arrived in another window".to_owned()),
        Some(Readiness::NeedsCheck { previous: Some(_) }) => Some("App updated, needs a new check".to_owned()),
        Some(Readiness::Failed(_)) => Some("The last check failed".to_owned()),
        Some(Readiness::Held(_)) => Some("Separate accounts are unavailable".to_owned()),
        Some(Readiness::NotInstalled) => Some("The app was not found on this computer".to_owned()),
        _ => None,
    };
    let action = match (status, readiness) {
        (Status::Opening, _) => RowAction::Opening,
        // A window that is already open can always be brought forward, whatever the check says.
        (Status::Running, _) if cannot_focus => RowAction::ShowDetails,
        (Status::Running, _) => RowAction::Focus,
        (Status::Unknown, _) => RowAction::CheckStatus,
        _ if terminal => RowAction::CopyCommand,
        (_, Some(Readiness::Held(_))) => RowAction::ViewLimitation,
        (_, Some(Readiness::Failed(_) | Readiness::NotInstalled)) => RowAction::ReviewProblem,
        (_, Some(Readiness::NeedsCheck { previous: Some(_) })) => RowAction::ReviewUpdate,
        _ if failed => RowAction::ReviewProblem,
        _ if profile.last_opened.is_none() && profile.sign_in == SignIn::NotConfirmed => RowAction::SetUp,
        (_, Some(Readiness::NeedsCheck { previous: None })) => RowAction::RunCheck,
        _ => RowAction::Open,
    };
    RowView { status, action, caution }
}

#[cfg(test)]
mod tests {
    use super::*;
    use runapart_core::model::{Evidence, Method, Outcome, ProfileColor, ProfileIcon, Route};
    use uuid::Uuid;

    fn profile(used: bool, route: Route) -> Profile {
        Profile {
            id: Uuid::nil(),
            app: "a".into(),
            label: "Work".into(),
            color: ProfileColor::Blue,
            icon: ProfileIcon::Letter,
            route,
            dir: "abcdefghjk".into(),
            created_at: 0,
            archived_at: None,
            last_opened: used.then_some(1),
            sign_in: SignIn::NotConfirmed,
            favorite: false,
            shortcut: None,
        }
    }

    fn result(outcome: Outcome) -> Evidence {
        Evidence {
            adapter: "x".into(),
            revision: 1,
            app_version: "1".into(),
            os: "macos".into(),
            arch: "x".into(),
            method: Method::BrowserFixture,
            outcome,
            detail: String::new(),
            at: 0,
        }
    }

    #[test]
    fn every_condition_has_its_own_action() {
        let web = || Route::Web { adapter: "google-chrome".into(), url: "https://example.com/".into() };
        let ready = Readiness::Ready(result(Outcome::Pass));
        let failed = Readiness::Failed(result(Outcome::Fail));
        let held = Readiness::Held("why".into());
        let updated = Readiness::NeedsCheck { previous: Some("1".into()) };
        let fresh = Readiness::NeedsCheck { previous: None };
        let (stopped, running, unknown) = (RunState::Stopped, RunState::Running(1), RunState::Unknown("?".into()));
        let case = |used, state, readiness, opening, cannot_focus, failed| {
            let profile = profile(used, web());
            view(&RowInput { profile: &profile, state, readiness: Some(readiness), opening, cannot_focus, failed })
        };
        use RowAction as A;
        for (view, action, status) in [
            (case(true, &stopped, &ready, false, false, false), A::Open, Status::Closed),
            (case(false, &stopped, &ready, false, false, false), A::SetUp, Status::Closed),
            (case(false, &stopped, &fresh, false, false, false), A::SetUp, Status::Closed),
            (case(true, &stopped, &fresh, false, false, false), A::RunCheck, Status::Closed),
            (case(true, &stopped, &ready, true, false, false), A::Opening, Status::Opening),
            (case(true, &running, &ready, false, false, false), A::Focus, Status::Running),
            (case(true, &running, &ready, false, true, false), A::ShowDetails, Status::Running),
            (case(true, &running, &updated, false, false, false), A::Focus, Status::Running),
            (case(true, &unknown, &ready, false, false, false), A::CheckStatus, Status::Unknown),
            (case(true, &stopped, &updated, false, false, false), A::ReviewUpdate, Status::Closed),
            (case(true, &stopped, &held, false, false, false), A::ViewLimitation, Status::Closed),
            (case(true, &stopped, &failed, false, false, false), A::ReviewProblem, Status::Closed),
            (case(true, &stopped, &ready, false, false, true), A::ReviewProblem, Status::Closed),
        ] {
            assert_eq!((view.action, view.status), (action, status));
        }
        assert!(case(true, &stopped, &updated, false, false, false).caution.is_some());
        assert!(case(true, &stopped, &ready, false, false, false).caution.is_none());

        let tool = profile(true, Route::Terminal { adapter: "codex-cli".into() });
        let input = RowInput {
            profile: &tool,
            state: &unknown,
            readiness: Some(&Readiness::Documented),
            opening: false,
            cannot_focus: false,
            failed: false,
        };
        assert_eq!(view(&input).action, A::CopyCommand);
        assert_eq!(view(&input).status, Status::InTerminal);
    }
}
