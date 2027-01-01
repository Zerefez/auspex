//! The menu, and a few lines of text with buttons. Windows has its own for both.

use crate::design_system::components::{on_push_button, push_button, Push};
use crate::design_system::tokens::{size, text};
use crate::design_system::{icons, Canvas, Theme};
use tiny_skia::Pixmap;

const RADIUS: f32 = 12.0;
const EDGE: f32 = 6.0;
const INDENT: f32 = 16.0;
/// Room for the ticks in a menu.
const TICKS: f32 = 22.0;
const ROW: f32 = 34.0;
const ROW_RADIUS: f32 = 7.0;
const LINE: f32 = 20.0;
const LINES_EDGE: f32 = 10.0;
/// The most room for text from left to right.
const WIDEST: f32 = 320.0;
/// The room for the buttons, and for each of them with the gap to the next.
const BUTTONS: f32 = 48.0;
const BUTTON: f32 = 92.0;
const NARROWEST_QUESTION: f32 = 260.0;

pub struct Popup {
    title: Option<String>,
    lines: Vec<String>,
    /// The text of each, and whether it has a tick.
    choices: Vec<(String, bool)>,
}

impl Popup {
    pub fn menu(choices: impl IntoIterator<Item = (&'static str, bool)>) -> Self {
        let choices = choices.into_iter().map(|(text, is_ticked)| (text.into(), is_ticked)).collect();
        Popup { title: None, lines: Vec::new(), choices }
    }

    pub fn question(title: &str, text: &str, answers: &[&str]) -> Self {
        let choices = answers.iter().map(|answer| (answer.to_string(), false)).collect();
        Popup { title: Some(title.into()), lines: wrap(text), choices }
    }

    fn is_menu(&self) -> bool {
        self.title.is_none()
    }

    fn width(&self) -> f32 {
        let wide = |text: &String, style| Canvas::text_width(text, style);
        let title = self.title.iter().map(|title| wide(title, text::TITLE));
        let lines = self.lines.iter().map(|line| wide(line, text::BODY));
        let choices =
            self.choices.iter().filter(|_| self.is_menu()).map(|(choice, _)| wide(choice, text::BODY) + TICKS);
        let narrowest = if self.is_menu() { 0.0 } else { NARROWEST_QUESTION };
        (title.chain(lines).chain(choices).fold(0.0, f32::max) + 2.0 * INDENT).ceil().max(narrowest)
    }

    /// Where the choices start, below the text.
    fn top(&self) -> f32 {
        let lines = self.title.iter().count() + self.lines.len();
        EDGE + if lines == 0 { 0.0 } else { lines as f32 * LINE + 2.0 * LINES_EDGE }
    }

    fn height(&self) -> f32 {
        self.top() + if self.is_menu() { self.choices.len() as f32 * ROW + EDGE } else { BUTTONS }
    }

    /// The right end and the middle of a button. They stand side by side, the last one in the
    /// corner.
    fn button(&self, place: usize) -> (f32, f32) {
        let after = (self.choices.len() - 1 - place) as f32;
        (self.width() - INDENT - after * BUTTON, self.top() + 16.0)
    }

    /// `scale` turns design pixels into those of the screen. The mouse is on the `marked` one.
    pub fn draw(&self, theme: Theme, scale: f32, marked: Option<usize>) -> Pixmap {
        let (width, height) = (self.width(), self.height());
        let mut c = Canvas::new(width, height, scale, theme);
        let colors = c.colors();
        // The line around it keeps the shape visible on any wallpaper.
        c.round_rect(0.0, 0.0, width, height, RADIUS, colors.line);
        let line = size::HAIRLINE;
        c.round_rect(line, line, width - 2.0 * line, height - 2.0 * line, RADIUS - line, colors.surface);
        let mut baseline = EDGE + LINES_EDGE + 14.5;
        if let Some(title) = &self.title {
            c.text(INDENT, baseline, title, text::TITLE, colors.ink);
            baseline += LINE;
        }
        for line in &self.lines {
            c.text(INDENT, baseline, line, text::BODY, colors.muted);
            baseline += LINE;
        }
        for (place, (choice, is_ticked)) in self.choices.iter().enumerate() {
            if !self.is_menu() {
                let (right, middle) = self.button(place);
                push_button(&mut c, right, middle, choice, Push::Quiet);
                continue;
            }
            let top = self.top() + place as f32 * ROW;
            if marked == Some(place) {
                c.round_rect(EDGE, top, width - 2.0 * EDGE, ROW, ROW_RADIUS, colors.track);
            }
            let middle = top + ROW / 2.0;
            if *is_ticked {
                icons::tick(&mut c, INDENT + 7.0, middle, colors.cool);
            }
            c.text(INDENT + TICKS, middle + 5.0, choice, text::BODY, colors.ink);
        }
        c.into_pixels()
    }

    /// Which choice is at a point of the picture, in design pixels.
    pub fn choice_at(&self, x: f32, y: f32) -> Option<usize> {
        if !self.is_menu() {
            return (0..self.choices.len()).find(|place| {
                let (right, middle) = self.button(*place);
                on_push_button(right, middle, x, y)
            });
        }
        let place = ((y - self.top()) / ROW).floor();
        let is_inside = (0.0..self.width()).contains(&x) && (0.0..self.choices.len() as f32).contains(&place);
        is_inside.then_some(place as usize)
    }
}

/// Lines that are short enough. An empty line stays one.
fn wrap(text: &str) -> Vec<String> {
    let mut lines = Vec::new();
    for paragraph in text.lines() {
        let mut line = String::new();
        for word in paragraph.split_whitespace() {
            let longer = if line.is_empty() { word.into() } else { format!("{line} {word}") };
            if Canvas::text_width(&longer, text::BODY) > WIDEST && !line.is_empty() {
                lines.push(std::mem::replace(&mut line, word.into()));
            } else {
                line = longer;
            }
        }
        lines.push(line);
    }
    // A path can be longer than a line.
    lines.iter().map(|line| Canvas::text_within(line, text::BODY, WIDEST)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_choice_of_a_menu_answers_in_its_middle() {
        let menu = Popup::menu([("Open", false), ("Left screen edge", true), ("Quit", false)]);
        for place in 0..3 {
            let y = menu.top() + (place as f32 + 0.5) * ROW;
            assert_eq!(menu.choice_at(30.0, y), Some(place));
            assert_eq!(menu.choice_at(-1.0, y), None);
        }
        assert_eq!(menu.choice_at(30.0, EDGE - 1.0), None);
        assert_eq!(menu.choice_at(30.0, menu.height() - 1.0), None);
    }

    #[test]
    fn only_the_buttons_of_a_question_answer() {
        let question = Popup::question("Sure?", "Really.", &["Yes", "No"]);
        for place in 0..2 {
            let (right, middle) = question.button(place);
            assert_eq!(question.choice_at(right - 20.0, middle), Some(place));
            assert_eq!(question.choice_at(right + 2.0, middle), None);
        }
        assert_eq!(question.choice_at(INDENT, question.button(0).1), None);
        assert!(question.button(1).0 < question.width());
    }

    #[test]
    fn long_text_is_wrapped_and_nothing_is_lost() {
        let text = "Could not change this setting because the folder for it can't be written by this user.";
        let lines = wrap(text);
        assert!(lines.len() > 1);
        assert!(lines.iter().all(|line| Canvas::text_width(line, text::BODY) <= WIDEST));
        assert_eq!(lines.join(" "), text);
        assert_eq!(wrap("one\n\ntwo"), ["one", "", "two"]);
    }
}
