use super::Wish;

#[derive(Debug, PartialEq)]
pub enum Command {
    /// The user opened or left the page.
    Show(bool),
    Pick(String, Wish),
    /// Closes a program without asking it.
    End(String),
    /// Starts a closed program again, now and from now on together with Windows.
    Undo(String),
    /// Wakes all programs, and pauses none any more.
    KeepAll,
    /// Windows is telling all programs something, and waits for each of them.
    Stir,
    /// The PC is about to shut down, or not after all.
    ShutDown(bool),
}
