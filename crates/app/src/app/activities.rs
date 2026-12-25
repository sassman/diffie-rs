//! The footer's background-activity indicator: a reusable chip per kind of
//! long-running background work. Symbol loading is the first and only user
//! so far; reloads and PR operations are meant to follow.

use super::*;

/// Long-running background work the footer announces while it runs. Keyed
/// so each kind shows at most once.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Activity {
    Symbols,
}

impl Activity {
    fn label(self) -> &'static str {
        match self {
            Activity::Symbols => "Loading Symbols",
        }
    }
}

impl ReviewApp {
    /// Turn a footer background-activity indicator on or off. Keyed, so a
    /// re-dispatch while one is already showing is a no-op and a stale task
    /// clearing its own key cannot hide a newer one of a different kind.
    pub(super) fn set_activity(&mut self, activity: Activity, on: bool, cx: &mut Context<Self>) {
        let shown = self.activities.contains(&activity);
        if on && !shown {
            self.activities.push(activity);
        } else if !on && shown {
            self.activities.retain(|&held| held != activity);
        } else {
            return;
        }
        cx.notify();
    }

    /// One right-aligned footer chip per activity in flight: its label and
    /// an indeterminate bar.
    pub(super) fn activity_chips(&self) -> Vec<AnyElement> {
        self.activities
            .iter()
            .enumerate()
            .map(|(index, activity)| {
                h_flex()
                    .flex_none()
                    .gap_2()
                    .child(activity.label())
                    .child(
                        Progress::new(("bg-activity", index))
                            .loading(true)
                            .xsmall()
                            .w(px(60.)),
                    )
                    .into_any_element()
            })
            .collect()
    }
}
