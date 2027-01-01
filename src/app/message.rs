use std::sync::Arc;

/// What the window has to hear from other threads, or can only do once the controller is free.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Message {
    /// The sensors have been read.
    Reading,
    /// The list of programs has changed.
    Programs,
    /// The user wants a reading that needs their permission.
    #[cfg(target_os = "linux")]
    AskForPower,
    DriverDone,
    UpdateDone,
    Restart,
    Uninstall,
}

/// Leaves a message for the window, from any thread.
pub type Tell = Arc<dyn Fn(Message) + Send + Sync>;
