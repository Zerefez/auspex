//! Downloads with WinHTTP, which is part of Windows. Only over https, also after a redirect.

use super::wide;
use std::ffi::c_void;
use std::fs::File;
use std::io::{Error, Result, Write};
use std::path::Path;
use std::ptr::{null, null_mut};
use std::time::{Duration, Instant};
use windows_sys::core::BOOL;
use windows_sys::Win32::Networking::WinHttp::*;

const TO_CONNECT: Duration = Duration::from_secs(20);
const FOR_TEXT: Duration = Duration::from_secs(30);
const FOR_FILE: Duration = Duration::from_secs(300);

pub fn to_file(address: &str, file: &Path) -> Result<()> {
    let answer = Answer::to("GET", address, FOR_FILE)?;
    answer.read_into(&mut File::create(file)?)
}

pub fn text(address: &str) -> Result<String> {
    let mut text = Vec::new();
    Answer::to("GET", address, FOR_TEXT)?.read_into(&mut text)?;
    Ok(String::from_utf8_lossy(&text).into_owned())
}

/// Where the browser ends up with an address. It can be sent on several times, for example
/// after a project on GitHub got a new name.
pub fn destination(address: &str) -> Result<String> {
    Answer::to("HEAD", address, FOR_TEXT)?.address()
}

/// What a server sent back, once it said that all is well.
struct Answer {
    request: Internet,
    end: Instant,
    // Closed after the request, which needs them.
    _connection: Internet,
    _session: Internet,
}

impl Answer {
    fn to(verb: &str, address: &str, longest: Duration) -> Result<Self> {
        let end = Instant::now() + longest;
        let (server, path) = parts(address).ok_or(failed("The address is not one with https."))?;
        let (agent, server, verb, path) = (wide("Zervitor"), wide(server), wide(verb), wide(&path));
        let milliseconds = |time: Duration| time.as_millis() as i32;
        let (connect, wait) = (milliseconds(TO_CONNECT), milliseconds(FOR_TEXT));
        unsafe {
            let proxy = WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY;
            let session = Internet::new(WinHttpOpen(agent.as_ptr(), proxy, null(), null(), 0))?;
            done(WinHttpSetTimeouts(session.0, connect, connect, wait, wait))?;
            let port = INTERNET_DEFAULT_HTTPS_PORT;
            let connection = Internet::new(WinHttpConnect(session.0, server.as_ptr(), port, 0))?;
            let request = WinHttpOpenRequest(
                connection.0,
                verb.as_ptr(),
                path.as_ptr(),
                null(),
                null(),
                null(),
                WINHTTP_FLAG_SECURE,
            );
            let request = Internet::new(request)?;
            let only_https = WINHTTP_OPTION_REDIRECT_POLICY_DISALLOW_HTTPS_TO_HTTP;
            let size = size_of_val(&only_https) as u32;
            done(WinHttpSetOption(request.0, WINHTTP_OPTION_REDIRECT_POLICY, (&raw const only_https).cast(), size))?;
            done(WinHttpSendRequest(request.0, null(), 0, null(), 0, 0, 0))?;
            done(WinHttpReceiveResponse(request.0, null_mut()))?;
            let answer = Answer { request, end, _connection: connection, _session: session };
            match answer.status()? {
                200..=299 => Ok(answer),
                status => Err(failed(&format!("The server answered with error {status}."))),
            }
        }
    }

    fn status(&self) -> Result<u32> {
        let (mut status, mut size) = (0u32, size_of::<u32>() as u32);
        let what = WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER;
        let into = (&raw mut status).cast();
        done(unsafe { WinHttpQueryHeaders(self.request.0, what, null(), into, &mut size, null_mut()) })?;
        Ok(status)
    }

    fn address(&self) -> Result<String> {
        let mut text = [0u16; 2048];
        let mut size = size_of_val(&text) as u32;
        done(unsafe { WinHttpQueryOption(self.request.0, WINHTTP_OPTION_URL, text.as_mut_ptr().cast(), &mut size) })?;
        let length = text.iter().position(|unit| *unit == 0).unwrap_or(text.len());
        Ok(String::from_utf16_lossy(&text[..length]))
    }

    /// Windows limits how long each step may take, but not all of them together.
    fn read_into(&self, target: &mut impl Write) -> Result<()> {
        let mut part = vec![0u8; 64 * 1024];
        loop {
            if Instant::now() > self.end {
                return Err(failed("It took too long."));
            }
            let mut read = 0;
            let into = part.as_mut_ptr().cast();
            done(unsafe { WinHttpReadData(self.request.0, into, part.len() as u32, &mut read) })?;
            if read == 0 {
                return target.flush();
            }
            target.write_all(&part[..read as usize])?;
        }
    }
}

struct Internet(*mut c_void);

impl Internet {
    fn new(handle: *mut c_void) -> Result<Self> {
        if handle.is_null() {
            return Err(last_error());
        }
        Ok(Internet(handle))
    }
}

impl Drop for Internet {
    fn drop(&mut self) {
        unsafe { WinHttpCloseHandle(self.0) };
    }
}

/// The server and the path of an address with https.
fn parts(address: &str) -> Option<(&str, String)> {
    let rest = address.strip_prefix("https://")?;
    let (server, path) = rest.split_once('/').unwrap_or((rest, ""));
    (!server.is_empty()).then(|| (server, format!("/{path}")))
}

fn done(result: BOOL) -> Result<()> {
    if result == 0 {
        return Err(last_error());
    }
    Ok(())
}

/// Windows has no text of its own for these errors.
fn last_error() -> Error {
    let error = Error::last_os_error();
    match error.raw_os_error().unwrap_or(0) as u32 {
        ERROR_WINHTTP_TIMEOUT => failed("It took too long."),
        ERROR_WINHTTP_NAME_NOT_RESOLVED => failed("The server was not found. Is this PC online?"),
        ERROR_WINHTTP_CANNOT_CONNECT | ERROR_WINHTTP_CONNECTION_ERROR => {
            failed("There is no connection to the server.")
        }
        ERROR_WINHTTP_SECURE_FAILURE => failed("The connection to the server is not secure."),
        code => failed(&format!("Windows reports error {code}.")),
    }
}

fn failed(why: &str) -> Error {
    Error::other(format!("The download failed. {why}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_an_address_apart() {
        let parts = |address| parts(address).map(|(server, path)| (server.to_string(), path));
        assert_eq!(parts("https://github.com/a/b?c=d"), Some(("github.com".into(), "/a/b?c=d".into())));
        assert_eq!(parts("https://github.com"), Some(("github.com".into(), "/".into())));
        assert_eq!(parts("https:///a"), None);
        assert_eq!(parts("http://github.com/a"), None);
    }

    #[test]
    fn an_address_without_https_is_refused() {
        assert!(text("http://github.com/").is_err());
        assert!(destination("ftp://github.com/").is_err());
    }
}
