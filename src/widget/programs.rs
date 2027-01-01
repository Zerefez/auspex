//! The page with the programs: what each one costs, and what to do with it.

use super::header::{self, HEADER};
use super::{Button, Snapshot, Style};
use crate::design_system::components::{
    background, on_push_button, push_button, segment_at, segments, value_with_note, Pick, Push,
};
use crate::design_system::tokens::{size, text, Color};
use crate::design_system::{icons, Canvas, Tone};
use crate::features::memory;
use crate::features::programs::{List, Row, Status, Use, Wish};
use tiny_skia::Pixmap;

const RIGHT: f32 = size::PANEL_WIDTH - size::MARGIN;

const INTRO: f32 = 92.0;
const COLUMNS: f32 = HEADER + INTRO;
const ROWS: f32 = COLUMNS + 36.0;
const LOWEST_ROW: f32 = 60.0;
const FOOTER: f32 = 52.0;

/// What the choices do, for whoever sees them for the first time.
const MEANINGS: [(&str, &str); 2] = [("Pause", "No alerts, sync or hotkeys until opened"), ("Close", say::CLOSE_MEANS)];
/// How this system calls what starts when the user signs in, and what is not in the list.
#[cfg(windows)]
mod say {
    pub const CLOSE_MEANS: &str = "Won't start with Windows any more";
    pub const KEPT_OFF: &str = "Closed, won't start with Windows";
    pub const NOT_KEPT_OFF: &str = "Closed, still starts with Windows";
    pub const LEFT_ALONE: &str = "Windows, security, drivers, sound and input";
}

#[cfg(target_os = "linux")]
mod say {
    pub const CLOSE_MEANS: &str = "Won't start at sign-in any more";
    pub const KEPT_OFF: &str = "Closed, won't start at sign-in";
    pub const NOT_KEPT_OFF: &str = "Closed, still starts at sign-in";
    pub const LEFT_ALONE: &str = "The desktop, security, sound and input";
}

const MEANING_LEFT: f32 = size::MARGIN + 46.0;

/// Where the numbers of a row end, and the widest amount of memory with a gap before it.
const MEMORY_RIGHT: f32 = RIGHT - 46.0;
const MEMORY_WIDTH: f32 = 66.0;
const NAME_WIDTH: f32 = MEMORY_RIGHT - MEMORY_WIDTH - size::MARGIN;

/// The part of a row below the name.
const CHOICES_TOP: f32 = 25.0;
const CHOICES_MIDDLE: f32 = 40.0;
const CHOICES_END: f32 = 55.0;
const STATUS_GAP: f32 = 8.0;

/// The arrows that move the list.
const ARROW: f32 = 36.0;
const UP_LEFT: f32 = 8.0;
const DOWN_LEFT: f32 = UP_LEFT + ARROW;

/// The rows that fit on a page of this height.
fn rows_shown(height: f32) -> usize {
    ((height - ROWS - FOOTER) / LOWEST_ROW).max(1.0) as usize
}

/// How high each of them is, so that they fill the page.
fn row_height(height: f32) -> f32 {
    (height - ROWS - FOOTER) / rows_shown(height) as f32
}

/// The furthest that the list can go up. Its last row is not a program, but says how many
/// are not listed.
pub fn last_first_row(list: &List, height: f32) -> usize {
    (list.rows.len() + 1).saturating_sub(rows_shown(height))
}

/// Something that the user can press in a row, drawn from left to right.
struct Choice {
    name: &'static str,
    pick: Pick,
    button: Button,
}

/// The buttons say which row they are in. That is enough, since no row moves while the page
/// is open.
fn choices(place: usize, row: &Row) -> Vec<Choice> {
    let is_refusing = matches!(row.status, Status::WantsToStay | Status::StillRuns);
    let now = match row.status {
        Status::Ended => return Vec::new(),
        Status::Closed { .. } | Status::ClosedForNow => {
            return vec![Choice { name: "Undo", pick: Pick::Free, button: Button::Undo(place) }];
        }
        Status::Closing => Some(Wish::Close),
        // It does not do what the user wanted, so nothing counts as picked.
        Status::WantsToStay | Status::StillRuns | Status::Back(_) => None,
        _ => Some(row.wish),
    };
    let choice = |name, wish, is_possible| {
        let pick = match now {
            Some(now) if now == wish => Pick::Picked,
            _ if is_possible && row.status != Status::Closing => Pick::Free,
            _ => Pick::Locked,
        };
        Choice { name, pick, button: Button::Wish(place, wish) }
    };
    let close = if is_refusing {
        Choice { name: "End", pick: Pick::Free, button: Button::End(place) }
    } else {
        choice("Close", Wish::Close, row.can_close)
    };
    vec![choice("Keep", Wish::Keep, true), choice("Pause", Wish::Pause, row.can_pause), close]
}

fn choices_left(count: usize) -> f32 {
    RIGHT - count as f32 * size::SMALL_SEGMENT.0
}

/// What the program does now, in a few words, and whether the user should take a look.
fn status(row: &Row) -> (String, bool) {
    let (text, is_odd) = match &row.status {
        Status::Runs(Use::Nothing) if row.wish == Wish::Pause => ("Pauses soon", false),
        Status::Runs(Use::Nothing) => ("Not in use", false),
        Status::Runs(Use::OnScreen) => ("On the screen", false),
        Status::Runs(Use::Sound) => ("Uses sound", false),
        Status::Runs(Use::Commands) => ("Runs commands", false),
        Status::Runs(Use::Clipboard) => ("Has what you copied", false),
        Status::Runs(Use::StartedOther) => ("Needed by another", false),
        Status::Runs(Use::Unknown) if row.wish == Wish::Pause => ("Pauses soon", false),
        Status::Runs(Use::Unknown) => ("May be in use", false),
        Status::Runs(Use::Busy) => ("Busy", false),
        Status::Paused => ("Paused", false),
        Status::CantPause => ("Can't be paused", false),
        Status::Closing => ("Closing", false),
        Status::WantsToStay => ("Unsaved work?", true),
        Status::StillRuns => ("Did not close", true),
        Status::Back(Some(starter)) => return (format!("Started by {starter}"), true),
        Status::Back(None) => ("Started again", true),
        Status::Closed { kept_off: true } => (say::KEPT_OFF, false),
        Status::Closed { kept_off: false } => ("Closed", false),
        Status::ClosedForNow => (say::NOT_KEPT_OFF, true),
        Status::Ended => ("Ended", false),
    };
    (text.into(), is_odd)
}

/// "536 MB" or "3.0 GB"
fn amount(bytes: u64) -> String {
    const STEP: f64 = 1024.0;
    let megabytes = bytes as f64 / STEP / STEP;
    if megabytes < 999.5 {
        format!("{megabytes:.0} MB")
    } else {
        format!("{:.1} GB", megabytes / STEP)
    }
}

/// Finer for the small ones, to tell those that rest from those that never do.
fn percent(part: f64) -> String {
    match part * 100.0 {
        percent if percent < 0.05 => "0%".into(),
        percent if percent < 9.95 => format!("{percent:.1}%"),
        percent => format!("{percent:.0}%"),
    }
}

fn is_any_paused(list: &List) -> bool {
    list.rows.iter().any(|row| row.wish == Wish::Pause)
}

pub fn button_at(list: &List, first_row: usize, height: f32, x: f32, y: f32) -> Option<Button> {
    if y >= height - FOOTER {
        if is_any_paused(list) && on_push_button(RIGHT, height - FOOTER / 2.0, x, y) {
            return Some(Button::WakeAll);
        }
        // One row stays, to see where one was.
        let step = rows_shown(height).saturating_sub(1).max(1) as isize;
        let arrows = [(UP_LEFT, first_row > 0, -step), (DOWN_LEFT, first_row < last_first_row(list, height), step)];
        let is_pressed = |(left, _, _): &(f32, bool, isize)| (*left..left + ARROW).contains(&x);
        let (_, is_possible, rows) = arrows.into_iter().find(is_pressed)?;
        return is_possible.then_some(Button::Scroll(rows));
    }
    if y < ROWS {
        return None;
    }
    let line = ((y - ROWS) / row_height(height)).floor();
    let from_top = y - ROWS - line * row_height(height);
    let place = first_row + line as usize;
    let choices = choices(place, list.rows.get(place)?);
    let choice = segment_at(choices_left(choices.len()), size::SMALL_SEGMENT.0, choices.len(), x)?;
    let is_on_choice = (CHOICES_TOP..CHOICES_END).contains(&from_top);
    (is_on_choice && choices[choice].pick != Pick::Locked).then_some(choices[choice].button)
}

pub fn draw(snapshot: &Snapshot, list: &List, style: Style, height: f32) -> Pixmap {
    let mut c = Canvas::new(size::PANEL_WIDTH, height, style.scale, style.theme);
    header::draw_page(&mut c, "Programs", style);
    draw_intro(&mut c, snapshot);
    draw_columns(&mut c, height);
    let shown = rows_shown(height);
    if list.is_known {
        for (line, place) in (style.first_row..=list.rows.len()).take(shown).enumerate() {
            let top = c.snap(ROWS + line as f32 * row_height(height));
            match list.rows.get(place) {
                Some(row) => draw_row(&mut c, top, place, row),
                None => draw_rest(&mut c, top, list),
            }
        }
    } else {
        let muted = c.colors().muted;
        c.text(size::MARGIN, ROWS + 24.0, "Looking at what runs", text::BODY, muted);
    }
    draw_footer(&mut c, list, style.first_row, height);
    c.into_panel(style.side)
}

/// The memory of the PC, which shows whether any of this helps, and what the choices mean.
fn draw_intro(c: &mut Canvas, snapshot: &Snapshot) {
    const LINE: f32 = 17.0;
    let p = background(c, HEADER, size::PANEL_WIDTH, INTRO, snapshot.memory.tone);
    let (used, total) = memory::amount(snapshot.memory.used, snapshot.memory.installed);
    value_with_note(c, HEADER + 36.0, "RAM", &used, &total, &p);
    for (i, (name, meaning)) in MEANINGS.into_iter().enumerate() {
        let baseline = HEADER + 58.0 + i as f32 * LINE;
        c.text(size::MARGIN, baseline, name, text::CAPTION, p.ink);
        c.text(MEANING_LEFT, baseline, meaning, text::CAPTION, p.muted);
    }
}

fn draw_columns(c: &mut Canvas, height: f32) {
    let p = background(c, COLUMNS, size::PANEL_WIDTH, height - COLUMNS, Tone::Cool);
    let baseline = COLUMNS + 24.0;
    c.text(size::MARGIN, baseline, "Program", text::CAPTION, p.muted);
    c.text_right(MEMORY_RIGHT, baseline, "RAM", text::CAPTION, p.muted);
    c.text_right(RIGHT, baseline, "CPU", text::CAPTION, p.muted);
}

fn draw_row(c: &mut Canvas, top: f32, place: usize, row: &Row) {
    let colors = c.colors();
    let is_gone = matches!(row.status, Status::Closed { .. } | Status::ClosedForNow | Status::Ended);
    let ink = if is_gone { colors.muted } else { colors.ink };
    let baseline = top + 17.0;
    c.text(size::MARGIN, baseline, &Canvas::text_within(&row.name, text::BODY, NAME_WIDTH), text::BODY, ink);
    c.text_right(MEMORY_RIGHT, baseline, &amount(row.memory), text::BODY, ink);
    c.text_right(RIGHT, baseline, &percent(row.processor), text::BODY, ink);

    let choices = choices(place, row);
    let left = choices_left(choices.len());
    let (says, is_odd) = status(row);
    let color: Color = match row.status {
        _ if is_odd => colors.warm,
        Status::Paused => colors.cool,
        _ => colors.muted,
    };
    let says = Canvas::text_within(&says, text::CAPTION, left - STATUS_GAP - size::MARGIN);
    c.text(size::MARGIN, top + CHOICES_MIDDLE + 4.6, &says, text::CAPTION, color);
    if !choices.is_empty() {
        let looks: Vec<_> = choices.iter().map(|choice| (choice.name, choice.pick)).collect();
        segments(c, left, top + CHOICES_MIDDLE, size::SMALL_SEGMENT, &looks);
    }
}

/// Below the last program, for whoever looks for one that is not there.
fn draw_rest(c: &mut Canvas, top: f32, list: &List) {
    let muted = c.colors().muted;
    c.text(size::MARGIN, top + 17.0, &format!("{} more are left alone:", list.left_alone), text::CAPTION, muted);
    c.text(size::MARGIN, top + 34.0, say::LEFT_ALONE, text::CAPTION, muted);
}

/// Nothing if everything is visible and awake.
fn draw_footer(c: &mut Canvas, list: &List, first_row: usize, height: f32) {
    let colors = c.colors();
    let middle = height - FOOTER / 2.0;
    let last = last_first_row(list, height);
    if last > 0 || is_any_paused(list) {
        background(c, height - FOOTER, size::PANEL_WIDTH, FOOTER, Tone::Cool);
    }
    if last > 0 {
        let ink = |is_possible| if is_possible { colors.ink } else { colors.faint };
        icons::up(c, UP_LEFT + ARROW / 2.0, middle, ink(first_row > 0));
        icons::down(c, DOWN_LEFT + ARROW / 2.0, middle, ink(first_row < last));
        let to = (first_row + rows_shown(height)).min(list.rows.len());
        let position = format!("{} to {to} of {}", first_row + 1, list.rows.len());
        c.text(DOWN_LEFT + ARROW + 6.0, middle + 4.6, &position, text::CAPTION, colors.muted);
    }
    if is_any_paused(list) {
        push_button(c, RIGHT, middle, "Wake all", Push::Quiet);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEIGHT: f32 = 720.0;

    fn row(wish: Wish, status: Status) -> Row {
        Row { wish, status, can_pause: true, can_close: true, ..Default::default() }
    }

    fn list(rows: Vec<Row>) -> List {
        List { rows, is_known: true, ..Default::default() }
    }

    fn every_status() -> Vec<Status> {
        use Use::*;
        let mut all = vec![Status::Paused, Status::CantPause, Status::Closing, Status::WantsToStay, Status::StillRuns];
        all.extend([OnScreen, Sound, Commands, Clipboard, StartedOther, Busy, Nothing].map(Status::Runs));
        all.extend([true, false].map(|kept_off| Status::Closed { kept_off }));
        all.extend([Status::ClosedForNow, Status::Ended, Status::Back(None)]);
        all
    }

    /// What answers in the middle of each choice, from left to right.
    fn buttons(list: &List, first_row: usize, line: usize) -> [Option<Button>; 3] {
        let y = ROWS + line as f32 * row_height(HEIGHT) + CHOICES_MIDDLE;
        [0.5, 1.5, 2.5].map(|n| button_at(list, first_row, HEIGHT, choices_left(3) + n * size::SMALL_SEGMENT.0, y))
    }

    #[test]
    fn every_choice_answers_for_its_own_row() {
        let list = list(vec![row(Wish::Keep, Status::Runs(Use::Nothing)); 20]);
        for first_row in [0, 7] {
            for line in 0..rows_shown(HEIGHT) {
                let expected = [Wish::Keep, Wish::Pause, Wish::Close].map(|wish| Button::Wish(first_row + line, wish));
                assert_eq!(buttons(&list, first_row, line), expected.map(Some));
            }
        }
    }

    #[test]
    fn only_what_is_possible_can_be_pressed() {
        let at = |row: Row| buttons(&list(vec![row]), 0, 0);
        let idle = || row(Wish::Keep, Status::Runs(Use::Nothing));
        assert_eq!(at(Row { can_pause: false, ..idle() })[1], None);
        assert_eq!(at(Row { can_close: false, ..idle() })[2], None);
        assert_eq!(at(row(Wish::Keep, Status::Closing))[..2], [None, None]);
        assert_eq!(at(row(Wish::Keep, Status::Ended)), [None; 3]);
        for refuses in [Status::WantsToStay, Status::StillRuns] {
            let refuses = Row { can_close: false, ..row(Wish::Keep, refuses) };
            assert_eq!(at(refuses)[2], Some(Button::End(0)));
        }
        for closed in [Status::Closed { kept_off: true }, Status::ClosedForNow] {
            assert_eq!(at(row(Wish::Close, closed)), [None, None, Some(Button::Undo(0))]);
        }
        assert_eq!(at(row(Wish::Close, Status::Back(None)))[2], Some(Button::Wish(0, Wish::Close)));
    }

    #[test]
    fn nothing_happens_beside_the_choices() {
        let list = list(vec![row(Wish::Keep, Status::Runs(Use::Nothing)); 3]);
        let at = |x, y| button_at(&list, 0, HEIGHT, x, y);
        assert_eq!(at(RIGHT - 5.0, ROWS + 12.0), None, "on the numbers");
        assert_eq!(at(size::MARGIN + 5.0, ROWS + CHOICES_MIDDLE), None, "on what it does");
        assert_eq!(at(RIGHT - 5.0, ROWS - 5.0), None, "above the list");
        assert_eq!(at(RIGHT - 5.0, ROWS + 3.0 * row_height(HEIGHT) + CHOICES_MIDDLE), None, "below it");
        assert_eq!(at(RIGHT - 5.0, HEIGHT - FOOTER / 2.0), None, "nothing is paused");
    }

    #[test]
    fn the_arrows_work_as_far_as_the_list_goes() {
        let long = list(vec![row(Wish::Pause, Status::Paused); 20]);
        let at = |first_row, x| button_at(&long, first_row, HEIGHT, x, HEIGHT - FOOTER / 2.0);
        let (up, down) = (UP_LEFT + ARROW / 2.0, DOWN_LEFT + ARROW / 2.0);
        assert_eq!((at(0, up), at(0, down)), (None, Some(Button::Scroll(7))));
        assert_eq!((at(5, up), at(5, down)), (Some(Button::Scroll(-7)), Some(Button::Scroll(7))));
        let last = last_first_row(&long, HEIGHT);
        assert_eq!((at(last, up), at(last, down)), (Some(Button::Scroll(-7)), None));
        assert_eq!(at(0, RIGHT - 5.0), Some(Button::WakeAll));
        let short = list(vec![row(Wish::Keep, Status::Ended); 3]);
        assert_eq!(button_at(&short, 0, HEIGHT, down, HEIGHT - FOOTER / 2.0), None);
    }

    #[test]
    fn rows_fill_the_page_whatever_its_height() {
        for height in [596.0, 636.0, 720.0, 788.0, 1000.0] {
            let (rows, high) = (rows_shown(height), row_height(height));
            assert!((LOWEST_ROW..LOWEST_ROW + 10.0).contains(&high), "{rows} rows of {high} on {height}");
            assert_eq!((ROWS + rows as f32 * high + FOOTER).round(), height);
        }
    }

    #[test]
    fn every_text_has_room() {
        for status in every_status() {
            let row = row(Wish::Keep, status);
            let (says, _) = super::status(&row);
            let room = choices_left(choices(0, &row).len()) - STATUS_GAP - size::MARGIN;
            assert!(Canvas::text_width(&says, text::CAPTION) <= room, "{says}");
        }
        for (_, meaning) in MEANINGS {
            assert!(Canvas::text_width(meaning, text::CAPTION) <= RIGHT - MEANING_LEFT, "{meaning}");
        }
        for megabytes in [999, 1000, 9999, 99_999] {
            let amount = amount(megabytes << 20);
            assert!(Canvas::text_width(&amount, text::BODY) <= MEMORY_WIDTH - 10.0, "{amount}");
        }
        for part in [0.099, 0.0994, 0.0996, 1.0] {
            assert!(Canvas::text_width(&percent(part), text::BODY) <= RIGHT - MEMORY_RIGHT - 8.0, "{part}");
        }
    }

    #[test]
    fn small_costs_are_not_hidden() {
        assert_eq!([0.0, 0.0004, 0.004, 0.0996, 0.42].map(percent), ["0%", "0%", "0.4%", "10%", "42%"]);
        assert_eq!(
            [0, 536, 1000, 3049].map(|megabytes| amount(megabytes << 20)),
            ["0 MB", "536 MB", "1.0 GB", "3.0 GB"]
        );
    }
}
