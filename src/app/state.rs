use crate::widget::{Button, View};
use std::time::Duration;

/// How long the mouse rests on the strip before it opens. Long enough that brushing past the
/// edge, or using a scrollbar there, does nothing.
pub const HOVER: Duration = Duration::from_millis(120);

/// How long the mouse is gone before the widget hides.
pub const AWAY: Duration = Duration::from_millis(600);

/// The same after the user has sent an open page to the other screen edge, so that the mouse
/// can follow it there.
pub const FOLLOW: Duration = Duration::from_secs(3);

/// What the user did, after hovering and clicking have been told apart.
#[derive(Clone, Copy, Debug)]
pub enum Action {
    Hovered,
    MovedAway,
    Clicked(Option<Button>),
    Toggled,
    AskedToOpen,
    AskedForSettings,
    AskedForPrograms,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct State {
    pub view: View,
    pub pinned: bool,
}

impl State {
    pub fn after(self, action: Action) -> State {
        let hidden = State::default();
        match (action, self.view) {
            (Action::Hovered, View::Hidden) => State { view: View::Peek, ..self },
            (Action::MovedAway, _) if !self.pinned => hidden,
            (Action::Clicked(Some(Button::Hide)) | Action::Toggled, view) if view.is_page() => hidden,
            (Action::Clicked(Some(Button::Pin)), view) if view.is_page() => State { pinned: !self.pinned, ..self },
            (Action::Clicked(Some(Button::Settings)), View::Open) | (Action::AskedForSettings, _) => {
                State { view: View::Settings, ..self }
            }
            (Action::Clicked(Some(Button::Programs)), View::Open) | (Action::AskedForPrograms, _) => {
                State { view: View::Programs, ..self }
            }
            (Action::Clicked(Some(Button::Back)), View::Settings | View::Programs) => {
                State { view: View::Open, ..self }
            }
            // The page's own buttons do not change which page is open.
            (Action::Clicked(_), View::Settings | View::Programs) => self,
            (Action::Clicked(_) | Action::Toggled | Action::AskedToOpen, _) => State { view: View::Open, ..self },
            _ => self,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HIDDEN: State = State { view: View::Hidden, pinned: false };
    const PEEK: State = State { view: View::Peek, pinned: false };
    const OPEN: State = State { view: View::Open, pinned: false };
    const SETTINGS: State = State { view: View::Settings, pinned: false };
    const PINNED_SETTINGS: State = State { view: View::Settings, pinned: true };
    const PROGRAMS: State = State { view: View::Programs, pinned: false };
    const PINNED_PROGRAMS: State = State { view: View::Programs, pinned: true };
    const PINNED: State = State { view: View::Open, pinned: true };

    #[test]
    fn every_step() {
        let steps = [
            (HIDDEN, Action::Hovered, PEEK),
            (HIDDEN, Action::Clicked(None), OPEN),
            (PEEK, Action::Clicked(None), OPEN),
            (PEEK, Action::MovedAway, HIDDEN),
            (OPEN, Action::Hovered, OPEN),
            (OPEN, Action::Clicked(None), OPEN),
            (OPEN, Action::MovedAway, HIDDEN),
            (OPEN, Action::Clicked(Some(Button::Pin)), PINNED),
            (PINNED, Action::Clicked(Some(Button::Pin)), OPEN),
            (PINNED, Action::MovedAway, PINNED),
            (PINNED, Action::Clicked(Some(Button::Hide)), HIDDEN),
            (PINNED, Action::Toggled, HIDDEN),
            (HIDDEN, Action::Toggled, OPEN),
            (HIDDEN, Action::AskedToOpen, OPEN),
            (HIDDEN, Action::AskedForSettings, SETTINGS),
            (OPEN, Action::Clicked(Some(Button::Settings)), SETTINGS),
            (PINNED, Action::Clicked(Some(Button::Settings)), PINNED_SETTINGS),
            (SETTINGS, Action::Clicked(None), SETTINGS),
            (SETTINGS, Action::Clicked(Some(Button::StartWithWindows)), SETTINGS),
            (SETTINGS, Action::Clicked(Some(Button::Pin)), PINNED_SETTINGS),
            (SETTINGS, Action::Clicked(Some(Button::Back)), OPEN),
            (SETTINGS, Action::Clicked(Some(Button::Hide)), HIDDEN),
            (SETTINGS, Action::Toggled, HIDDEN),
            (SETTINGS, Action::MovedAway, HIDDEN),
            (SETTINGS, Action::AskedToOpen, OPEN),
            (PINNED_SETTINGS, Action::MovedAway, PINNED_SETTINGS),
            (OPEN, Action::Clicked(Some(Button::Programs)), PROGRAMS),
            (HIDDEN, Action::AskedForPrograms, PROGRAMS),
            (SETTINGS, Action::AskedForPrograms, PROGRAMS),
            (PROGRAMS, Action::AskedForSettings, SETTINGS),
            (PROGRAMS, Action::Clicked(None), PROGRAMS),
            (PROGRAMS, Action::Clicked(Some(Button::Pin)), PINNED_PROGRAMS),
            (PROGRAMS, Action::Clicked(Some(Button::Back)), OPEN),
            (PROGRAMS, Action::Clicked(Some(Button::Hide)), HIDDEN),
            (PROGRAMS, Action::MovedAway, HIDDEN),
            (PINNED_PROGRAMS, Action::MovedAway, PINNED_PROGRAMS),
        ];
        for (before, action, expected) in steps {
            assert_eq!(before.after(action), expected, "{before:?} after {action:?}");
        }
    }
}
