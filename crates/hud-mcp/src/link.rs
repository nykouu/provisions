//! Connects the program that an AI app starts with the editor's window.
//!
//! An AI app runs `provisions --mcp` and talks to it through its input and
//! output. If the window is open and the person allowed it there, messages are
//! passed on to it, so both work on the same HUD. The window listens on this
//! computer only, and expects a secret that only this person's programs can
//! read.

use std::fs::{self, OpenOptions};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use hud_core::Hud;
use serde_json::{json, Value};

use crate::Server;

/// Longer than any HUD file, but not endless.
const LONGEST: u64 = 32 * 1024 * 1024;

/// The file that says how to reach the window.
fn address_file(data: &Path) -> PathBuf {
    data.join("window.json")
}

/// A window that's listening. It stops when this is dropped.
pub struct Listening {
    stop: Arc<AtomicBool>,
    port: u16,
    file: PathBuf,
}

impl Drop for Listening {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        // Wakes it up, so that it notices.
        let _ = TcpStream::connect((Ipv4Addr::LOCALHOST, self.port));
        let _ = fs::remove_file(&self.file);
    }
}

/// Starts listening for this person's AI apps. `answer` gets each message.
pub fn listen<F>(data: &Path, answer: F) -> io::Result<Listening>
where
    F: Fn(&str) -> Option<String> + Send + Sync + 'static,
{
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    let port = listener.local_addr()?.port();
    let secret = secret()?;
    let file = address_file(data);
    fs::create_dir_all(data)?;
    let _ = fs::remove_file(&file);
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let address = json!({ "port": port, "secret": secret });
    options
        .open(&file)?
        .write_all(address.to_string().as_bytes())?;

    let stop = Arc::new(AtomicBool::new(false));
    let stopping = Arc::clone(&stop);
    let answer = Arc::new(answer);
    thread::spawn(move || {
        for stream in listener.incoming() {
            if stopping.load(Ordering::SeqCst) {
                break;
            }
            let Ok(stream) = stream else { continue };
            let (secret, answer) = (secret.clone(), Arc::clone(&answer));
            let stopping = Arc::clone(&stopping);
            thread::spawn(move || {
                // Whoever was there has gone away, which is fine.
                let _ = talk(&stream, &secret, &stopping, &*answer);
            });
        }
    });
    Ok(Listening { stop, port, file })
}

fn talk(
    stream: &TcpStream,
    secret: &str,
    stopping: &AtomicBool,
    answer: &dyn Fn(&str) -> Option<String>,
) -> io::Result<()> {
    // Strangers don't get to keep a connection open.
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    let mut reader = BufReader::new(stream);
    let mut first = String::new();
    reader.by_ref().take(200).read_line(&mut first)?;
    if !same(first.trim_end(), secret) {
        return Ok(());
    }
    stream.set_read_timeout(None)?;
    let mut writer = stream;
    writer.write_all(b"hello\n")?;
    while let Some(message) = next_line(&mut reader)? {
        if stopping.load(Ordering::SeqCst) {
            break;
        }
        if let Some(answer) = answer(&message) {
            writer.write_all(format!("{answer}\n").as_bytes())?;
        }
    }
    Ok(())
}

/// Compares without giving away how much of it was right.
fn same(a: &str, b: &str) -> bool {
    let differences = a
        .bytes()
        .zip(b.bytes())
        .fold(0, |all, (a, b)| all | (a ^ b));
    a.len() == b.len() && differences == 0
}

fn secret() -> io::Result<String> {
    let mut bytes = [0; 32];
    getrandom::fill(&mut bytes).map_err(|error| io::Error::other(error.to_string()))?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

/// `None` at the end.
fn next_line(reader: &mut impl BufRead) -> io::Result<Option<String>> {
    let mut line = String::new();
    let length = reader.by_ref().take(LONGEST).read_line(&mut line)?;
    if length as u64 == LONGEST {
        return Err(io::Error::other("the message is too long"));
    }
    Ok((length > 0).then_some(line))
}

/// Talks to an AI app until it goes away.
pub fn serve(
    data: &Path,
    server: &Server,
    input: impl BufRead,
    mut output: impl Write,
) -> io::Result<()> {
    let mut input = input;
    let mut window: Option<BufReader<TcpStream>> = None;
    let mut hud: Option<Hud> = None;
    while let Some(message) = next_line(&mut input)? {
        if message.trim().is_empty() {
            continue;
        }
        // Work that was started here has to be finished here.
        let busy = hud.as_ref().is_some_and(|hud| hud.status().unsaved);
        if window.is_none() && !busy {
            window = connect(data);
            if window.is_some() {
                hud = None;
            }
        }
        let passed_on = window.as_mut().map(|window| pass_on(window, &message));
        let answer = match passed_on {
            Some(Ok(answer)) => answer,
            // There's no window, or it was closed.
            _ => {
                window = None;
                server.handle(&message, &mut hud).0
            }
        };
        if let Some(answer) = answer {
            writeln!(output, "{}", answer.trim_end())?;
            output.flush()?;
        }
    }
    Ok(())
}

fn connect(data: &Path) -> Option<BufReader<TcpStream>> {
    let address: Value = serde_json::from_slice(&fs::read(address_file(data)).ok()?).ok()?;
    let port = u16::try_from(address["port"].as_u64()?).ok()?;
    let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).ok()?;
    // Something else could have the port now, if the window crashed.
    stream.set_read_timeout(Some(Duration::from_secs(3))).ok()?;
    writeln!(stream, "{}", address["secret"].as_str()?).ok()?;
    let mut reader = BufReader::new(stream);
    let mut hello = String::new();
    reader.by_ref().take(16).read_line(&mut hello).ok()?;
    if hello.trim_end() != "hello" {
        return None;
    }
    reader.get_ref().set_read_timeout(None).ok()?;
    Some(reader)
}

fn pass_on(window: &mut BufReader<TcpStream>, message: &str) -> io::Result<Option<String>> {
    // One line each, whatever the AI app sent.
    let parsed: Option<Value> = serde_json::from_str(message).ok();
    window
        .get_mut()
        .write_all(format!("{}\n", message.trim_end()).as_bytes())?;
    let wants_answer = parsed.as_ref().is_none_or(|message| {
        message["method"].is_string() && message.get("id").is_some_and(|id| !id.is_null())
    });
    if !wants_answer {
        return Ok(None);
    }
    match next_line(window)? {
        Some(answer) => Ok(Some(answer)),
        None => Err(io::ErrorKind::UnexpectedEof.into()),
    }
}

/// The date and time in UTC, in an order that sorts well.
pub fn utc_now() -> String {
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_secs());
    stamp(seconds)
}

fn stamp(seconds: u64) -> String {
    let (days, rest) = (seconds / 86_400, seconds % 86_400);
    let leap = |year: u64| {
        year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400))
    };
    let mut year = 1970;
    let mut day = days;
    while day >= 365 + u64::from(leap(year)) {
        day -= 365 + u64::from(leap(year));
        year += 1;
    }
    let february = 28 + u64::from(leap(year));
    let mut month = 1;
    for length in [31, february, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31] {
        if day < length {
            break;
        }
        day -= length;
        month += 1;
    }
    format!(
        "{year}-{month:02}-{:02} {:02}.{:02}.{:02} UTC",
        day + 1,
        rest / 3600,
        rest / 60 % 60,
        rest % 60
    )
}

#[cfg(test)]
mod tests {
    use super::{same, stamp};

    #[test]
    fn dates_are_right() {
        assert_eq!(stamp(0), "1970-01-01 00.00.00 UTC");
        assert_eq!(stamp(1_709_210_096), "2024-02-29 12.34.56 UTC");
        assert_eq!(stamp(1_798_761_599), "2026-12-31 23.59.59 UTC");
    }

    #[test]
    fn secrets_have_to_match() {
        assert!(same("abc", "abc"));
        assert!(!same("abc", "abd"));
        assert!(!same("", "abc"));
    }
}
