//! Linux has drivers for the sensors. It only keeps the energy counter of the CPU to
//! administrators: programs have used that to guess at the secrets of others, see
//! https://platypusattack.com. The user can allow it for their own programs.

use crate::features::cpu;
use crate::platform::paths;
use std::fs::File;
use std::io::{Error, Result, Write};
use std::process::{Command, Stdio};
use std::thread::JoinHandle;

/// All but the power of the CPU works without it.
pub const IS_NEEDED: bool = false;

/// Gives the counters to the user again with every start of the PC.
const RULE: &str = "/etc/udev/rules.d/70-zervitor.rules";

/// Both run as administrator, so nothing from outside gets into them but the number of the
/// user, which `pkexec` sets itself. Nobody else can read the counters after that, since only
/// their owner can. Parts of a chip have a second number and stay as they are.
///
/// The brackets keep the shell from starting before it has read all of it.
const ALLOW: &str = r#"{
set -e
umask 022
user=$((PKEXEC_UID))
mkdir -p /etc/udev/rules.d
cat > /etc/udev/rules.d/70-zervitor.rules <<END
# Lets one user read the power of the CPU, for Zervitor. Uninstalling that removes this file.
ACTION!="remove", SUBSYSTEM=="powercap", KERNEL=="intel-rapl:[0-9]|intel-rapl:[0-9][0-9]", RUN+="/bin/chown $user /sys%p/energy_uj"
END
udevadm control --reload || true
for chip in /sys/class/powercap/intel-rapl:[0-9] /sys/class/powercap/intel-rapl:[0-9][0-9]; do
  if [ -e "$chip/energy_uj" ]; then chown "$user" "$chip/energy_uj"; fi
done
}
"#;
const TAKE_BACK: &str = r#"{
set -e
rm -f /etc/udev/rules.d/70-zervitor.rules
udevadm control --reload || true
for chip in /sys/class/powercap/intel-rapl:[0-9] /sys/class/powercap/intel-rapl:[0-9][0-9]; do
  if [ -e "$chip/energy_uj" ]; then chown 0 "$chip/energy_uj"; fi
done
}
"#;

const ASK_FOR_PASSWORD: &str = "pkexec";

const NO_AGENT: &str =
    "Your desktop can't ask for a password. Install a polkit agent, such as polkit-gnome, and try again.";

/// Whether there is a counter, and a way to ask for the password of an administrator.
pub fn is_possible() -> bool {
    let can_ask = || paths::programs().iter().any(|folder| folder.join(ASK_FOR_PASSWORD).exists());
    !cpu::energy_counters().is_empty() && can_ask()
}

/// Whether the counters can be read, for whatever reason.
pub fn is_installed() -> bool {
    cpu::energy_counters().iter().all(|counter| File::open(counter).is_ok())
}

/// Lets the user read the counters. Calls `on_done` at the end.
pub fn install(on_done: impl FnOnce() + Send + 'static) -> JoinHandle<Result<()>> {
    std::thread::spawn(move || {
        let result = as_administrator("Zervitor: show the CPU power", ALLOW);
        on_done();
        result.map(drop)
    })
}

/// Whether `uninstall` has something to do, and will ask for a password.
pub fn was_allowed() -> bool {
    let user = rustix::process::getuid().as_raw();
    std::fs::read_to_string(RULE).is_ok_and(|rule| is_for(&rule, user))
}

fn is_for(rule: &str, user: u32) -> bool {
    rule.contains(&format!("chown {user} "))
}

/// Takes back what `install` did.
pub fn uninstall() -> Result<()> {
    if was_allowed() && !as_administrator("Zervitor: no longer show the CPU power", TAKE_BACK)? {
        return Err(Error::other("It needs your password to take back the access to the CPU power."));
    }
    Ok(())
}

/// Whether the user has agreed. The window for the password shows the whole command, so that has
/// the `reason` in it, which the shell ignores, and not the script.
fn as_administrator(reason: &str, script: &str) -> Result<bool> {
    const CLOSED: i32 = 126;
    let mut asking = Command::new(ASK_FOR_PASSWORD)
        .args(["--disable-internal-agent", "/bin/sh", "-s", reason])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()?;
    // If it has ended already, its answer says more than an error here.
    let _ = asking.stdin.take().map(|mut input| input.write_all(script.as_bytes()));
    let output = asking.wait_with_output()?;
    match output.status.code() {
        Some(0) => Ok(true),
        Some(CLOSED) => Ok(false),
        _ => {
            let why = String::from_utf8_lossy(&output.stderr);
            // Every large desktop has one. Without it there is no window for the password.
            let has_agent = !why.contains("authentication agent");
            Err(Error::other(if has_agent { why.trim() } else { NO_AGENT }))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_runs_if_a_part_of_a_script_is_missing() {
        for script in [ALLOW, TAKE_BACK] {
            let check = |script: &str| {
                let mut shell = Command::new("/bin/sh");
                shell.args(["-n", "-s", "a reason"]).stdin(Stdio::piped());
                let mut shell = shell.stderr(Stdio::null()).spawn().unwrap();
                shell.stdin.take().unwrap().write_all(script.as_bytes()).unwrap();
                shell.wait().unwrap().success()
            };
            assert!(check(script));
            let lines: Vec<&str> = script.lines().collect();
            for length in 1..lines.len() {
                assert!(!check(&lines[..length].join("\n")), "{length} lines");
            }
        }
    }

    #[test]
    fn the_scripts_and_the_rule_belong_together() {
        assert!(ALLOW.contains(RULE) && TAKE_BACK.contains(RULE));
        let line = ALLOW.lines().find(|line| line.starts_with("ACTION")).unwrap();
        assert!(is_for(&line.replace("$user", "1000"), 1000));
        assert!(!is_for(&line.replace("$user", "1000"), 100));
    }
}
