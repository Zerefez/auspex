use crate::widget::{Button, View};

/// What the user did, after hovering and clicking have been told apart.
#[derive(Clone, Copy, Debug)]
pub enum Action {
    Hovered,
    MovedAway,
    Clicked(Option<Button>),
    Toggled,
    AskedToOpen,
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
            (Action::Clicked(Some(Button::Hide)), View::Open) => hidden,
            (Action::Clicked(Some(Button::Pin)), View::Open) => State { pinned: !self.pinned, ..self },
            (Action::Toggled, View::Open) => hidden,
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
        ];
        for (before, action, expected) in steps {
            assert_eq!(before.after(action), expected, "{before:?} after {action:?}");
        }
    }
}
