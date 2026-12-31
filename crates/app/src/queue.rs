//! Turns for signing in. Every new copy of an app goes through one line, whichever click made it:
//! the next one opens only when the one before it is signed in for certain. Each app has its own
//! line, so one that waits never holds up another app.

use std::collections::{BTreeMap, VecDeque};

use uuid::Uuid;

/// Why a line stands still until the person decides.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Pause {
    /// The one whose turn it is showed the wrong account.
    WrongAccount,
    /// It could not be opened, or was not seen in its own folder.
    Trouble,
    /// RunApart was closed while copies were still waiting.
    Restart,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Line {
    /// The copy that was opened last and is not signed in yet.
    pub turn: Option<Uuid>,
    pub waiting: VecDeque<Uuid>,
    pub paused: Option<Pause>,
}

#[derive(Clone, Debug, Default)]
pub struct Queue {
    lines: BTreeMap<String, Line>,
}

impl Queue {
    pub fn line(&self, app: &str) -> Option<&Line> {
        self.lines.get(app).filter(|l| !l.waiting.is_empty())
    }

    /// Lines that still have somebody waiting.
    pub fn lines(&self) -> impl Iterator<Item = (&str, &Line)> {
        self.lines.iter().filter(|(_, l)| !l.waiting.is_empty()).map(|(app, l)| (app.as_str(), l))
    }

    pub fn is_waiting(&self, app: &str, id: Uuid) -> bool {
        self.lines.get(app).is_some_and(|l| l.waiting.contains(&id))
    }

    /// New copies go to the end, in the order they were made.
    pub fn join(&mut self, app: &str, ids: impl IntoIterator<Item = Uuid>) {
        let line = self.lines.entry(app.to_owned()).or_default();
        for id in ids {
            if line.turn != Some(id) && !line.waiting.contains(&id) {
                line.waiting.push_back(id);
            }
        }
    }

    /// Whose turn is next, if nobody is in the way. `busy` says whether some copy of the app is open
    /// or opening without being signed in.
    pub fn next(&mut self, app: &str, busy: bool) -> Option<Uuid> {
        let line = self.lines.get_mut(app)?;
        if busy || line.turn.is_some() || line.paused.is_some() {
            return None;
        }
        line.turn = line.waiting.pop_front();
        line.turn
    }

    /// The person opened this one, in the line or not. It is its turn then.
    pub fn opened_by_hand(&mut self, app: &str, id: Uuid) {
        let Some(line) = self.lines.get_mut(app) else { return };
        let before = line.waiting.len();
        line.waiting.retain(|w| *w != id);
        if line.waiting.len() < before || line.paused == Some(Pause::Trouble) && line.turn == Some(id) {
            line.turn = Some(id);
        }
    }

    pub fn pause(&mut self, app: &str, id: Uuid, why: Pause) {
        if let Some(line) = self.lines.get_mut(app).filter(|l| l.turn == Some(id) || l.turn.is_none()) {
            line.turn = Some(id);
            line.paused = Some(why);
        }
    }

    pub fn pause_line(&mut self, app: &str, why: Pause) {
        if let Some(line) = self.lines.get_mut(app) {
            line.paused = Some(why);
        }
    }

    pub fn members(&self) -> impl Iterator<Item = Uuid> {
        self.lines.values().flat_map(|l| l.turn.iter().chain(&l.waiting).copied())
    }

    /// Signed in, and saved. A pause stays: it was a reason to look, so the person says when to go on.
    pub fn done(&mut self, app: &str, id: Uuid) {
        if let Some(line) = self.lines.get_mut(app).filter(|l| l.turn == Some(id)) {
            line.turn = None;
        }
        // With nobody left there is nothing to go on with later.
        self.lines.retain(|_, l| l.turn.is_some() || !l.waiting.is_empty());
    }

    /// It opened after all, so there is no trouble left to look at.
    pub fn fine(&mut self, app: &str, id: Uuid) {
        if let Some(line) = self.lines.get_mut(app).filter(|l| l.turn == Some(id)) {
            line.paused = line.paused.take().filter(|p| *p != Pause::Trouble);
        }
    }

    /// The person wants the next one, whatever happened to the one before.
    pub fn go_on(&mut self, app: &str) {
        if let Some(line) = self.lines.get_mut(app) {
            (line.turn, line.paused) = (None, None);
        }
    }

    /// Nobody waits any more. The copies stay in the list.
    pub fn cancel(&mut self, app: &str) {
        self.lines.remove(app);
    }

    /// Left the list, or was put away.
    pub fn forget(&mut self, id: Uuid) {
        for line in self.lines.values_mut() {
            line.waiting.retain(|w| *w != id);
            if line.turn == Some(id) {
                (line.turn, line.paused) = (None, None);
            }
        }
        self.lines.retain(|_, l| l.turn.is_some() || !l.waiting.is_empty());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(n: u128) -> Uuid {
        Uuid::from_u128(n)
    }

    #[test]
    fn three_quick_clicks_make_one_line() {
        let mut q = Queue::default();
        for n in 1..=3 {
            q.join("a", [id(n)]);
            let next = q.next("a", false);
            assert_eq!(next, (n == 1).then(|| id(1)));
        }
        q.join("a", [id(3)]);
        assert_eq!(q.line("a").unwrap().waiting.len(), 2, "nobody stands in it twice");
        q.done("a", id(2));
        assert_eq!(q.next("a", false), None, "only the one whose turn it is can finish");
        q.done("a", id(1));
        assert_eq!(q.next("a", true), None, "another copy without a login is open");
        assert_eq!(q.next("a", false), Some(id(2)));
    }

    #[test]
    fn apps_do_not_hold_each_other_up() {
        let mut q = Queue::default();
        q.join("a", [id(1), id(2)]);
        q.join("b", [id(3)]);
        assert_eq!((q.next("a", false), q.next("b", false)), (Some(id(1)), Some(id(3))));
        q.pause("a", id(1), Pause::WrongAccount);
        q.done("b", id(3));
        q.join("b", [id(4)]);
        assert_eq!(q.next("b", false), Some(id(4)));
    }

    #[test]
    fn a_pause_ends_only_when_the_person_says_so() {
        let mut q = Queue::default();
        q.join("a", [id(1), id(2), id(3)]);
        q.next("a", false);
        q.pause("a", id(9), Pause::Trouble);
        assert_eq!(q.line("a").unwrap().paused, None, "not by a copy outside the line");
        q.pause("a", id(1), Pause::WrongAccount);
        q.done("a", id(1));
        assert_eq!(q.next("a", false), None);
        q.go_on("a");
        assert_eq!(q.next("a", false), Some(id(2)));
        // Removing the one in front frees the line, removing one behind only shortens it.
        q.forget(id(2));
        assert_eq!(q.next("a", false), Some(id(3)));
        q.forget(id(3));
        assert!(q.line("a").is_none() && q.lines().count() == 0);
    }

    #[test]
    fn opening_one_by_hand_gives_it_the_turn() {
        let mut q = Queue::default();
        q.join("a", [id(1), id(2), id(3)]);
        q.next("a", false);
        q.opened_by_hand("a", id(3));
        assert_eq!(q.line("a").unwrap().turn, Some(id(3)));
        q.done("a", id(3));
        assert_eq!(q.next("a", false), Some(id(2)));
        q.cancel("a");
        assert_eq!(q.next("a", false), None);
    }
}
