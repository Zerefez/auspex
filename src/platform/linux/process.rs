use std::ffi::OsString;
use std::io::{Error, Result};
use std::os::linux::net::SocketAddrExt;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::fs::MetadataExt;
use std::os::unix::net::{SocketAddr, UnixListener, UnixStream};
use std::os::unix::process::CommandExt;
use std::path::PathBuf;

/// Hands memory that is not in use back to Linux.
pub fn trim_memory() {
    #[cfg(target_env = "gnu")]
    {
        extern "C" {
            fn malloc_trim(keep: usize) -> std::ffi::c_int;
        }
        unsafe { malloc_trim(0) };
    }
}

/// The path of this program. Linux adds a note to it if the file has been replaced since.
pub fn own_file() -> Result<PathBuf> {
    const NOTE: &[u8] = b" (deleted)";
    let path = std::env::current_exe()?;
    Ok(match path.as_os_str().as_bytes().strip_suffix(NOTE) {
        Some(before) if !path.exists() => OsString::from_vec(before.to_vec()).into(),
        _ => path,
    })
}

/// Puts a new start of this program in its place. Only returns if that fails.
pub fn start_again() -> Error {
    match own_file() {
        Ok(file) => std::process::Command::new(file).exec(),
        Err(why) => why,
    }
}

/// Starts a program that has nothing to do with this one any more, as if the desktop had done it.
pub fn start(command: &[String]) -> Result<()> {
    if command.is_empty() {
        return Err(Error::other("There is nothing to start."));
    }
    // It ends at once, and leaves the program to whoever looks after those without a parent.
    let mut starter = std::process::Command::new("setsid");
    starter.arg("--fork").arg("--").args(command).current_dir(super::paths::home().unwrap_or("/".into()));
    let nothing = std::process::Stdio::null;
    let status = starter.stdin(nothing()).stdout(nothing()).stderr(nothing()).status()?;
    if status.success() {
        Ok(())
    } else {
        Err(Error::other("It could not be started."))
    }
}

/// Held by the only copy of this program that shows the widget on a screen.
pub struct OnlyCopy(UnixListener);

impl OnlyCopy {
    /// `None` means that another copy is there, which now knows that it was called.
    pub fn claim(name: &str) -> Result<Option<Self>> {
        let address = address(name)?;
        match UnixListener::bind_addr(&address) {
            Ok(listener) => Ok(Some(OnlyCopy(listener))),
            Err(why) => UnixStream::connect_addr(&address).map(|_| None).map_err(|_| why),
        }
    }

    /// Calls `on_call` whenever another copy was started.
    pub fn listen(self, on_call: impl Fn() + Send + 'static) {
        std::thread::spawn(move || self.0.incoming().flatten().for_each(|_| on_call()));
    }
}

/// A name that is free again as soon as the program ends, for each user and screen.
fn address(name: &str) -> Result<SocketAddr> {
    let user = std::fs::metadata("/proc/self")?.uid();
    let display = std::env::var("DISPLAY").unwrap_or_default();
    // ":0.0" is the same as ":0".
    let display = display.rsplit_once('.').map_or(display.as_str(), |(display, _)| display);
    SocketAddr::from_abstract_name(format!("{name}-{user}-{display}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;
    use std::time::Duration;

    #[test]
    fn a_second_copy_calls_the_first() {
        let name = format!("zervitor-test-{}", std::process::id());
        let (sender, calls) = channel();
        let first = OnlyCopy::claim(&name).unwrap().expect("nobody else has this name");
        first.listen(move || sender.send(()).unwrap());
        assert!(OnlyCopy::claim(&name).unwrap().is_none());
        calls.recv_timeout(Duration::from_secs(5)).expect("the first copy hears of it");
    }

    #[test]
    fn this_program_has_a_file() {
        assert!(own_file().unwrap().is_file());
    }
}
