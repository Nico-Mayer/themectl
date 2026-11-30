use std::io::{self, IsTerminal, Write};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

const DELAY: Duration = Duration::from_millis(200);
const FRAME: Duration = Duration::from_millis(100);
const FRAMES: [char; 4] = ['|', '/', '-', '\\'];

/// The spinner line on screen. The spinner and the log writer share it, so
/// a log line never lands inside a frame.
static LINE: Mutex<Option<String>> = Mutex::new(None);

fn line() -> MutexGuard<'static, Option<String>> {
    LINE.lock().unwrap_or_else(|e| e.into_inner())
}

/// Runs `work` and shows a spinner on stderr when it takes longer than a
/// moment. Never call it around a prompt.
pub fn wait<T: Send>(title: &str, work: impl FnOnce() -> T + Send) -> T {
    if !io::stderr().is_terminal() {
        return work();
    }
    spin(title, work)
}

fn spin<T: Send>(title: &str, work: impl FnOnce() -> T + Send) -> T {
    std::thread::scope(|s| {
        let (tx, rx) = mpsc::channel();
        let handle = s.spawn(move || {
            let _ = tx.send(work());
        });
        let mut timeout = DELAY;
        let mut frames = FRAMES.iter().cycle();
        let out = loop {
            match rx.recv_timeout(timeout) {
                Ok(out) => break Some(out),
                Err(RecvTimeoutError::Disconnected) => break None,
                Err(RecvTimeoutError::Timeout) => {
                    let frame = frames.next().expect("cycle never ends");
                    draw(Some(format!("{frame} {title}")));
                    timeout = FRAME;
                }
            }
        };
        draw(None);
        match (handle.join(), out) {
            (Ok(()), Some(out)) => out,
            (Err(panic), _) => std::panic::resume_unwind(panic),
            (Ok(()), None) => unreachable!("the work sends its result before it ends"),
        }
    })
}

fn draw(next: Option<String>) {
    let mut line = line();
    let mut err = io::stderr().lock();
    let _ = erase(&mut err, line.as_deref());
    if let Some(next) = &next {
        let _ = write!(err, "{next}");
    }
    let _ = err.flush();
    *line = next;
}

fn erase(out: &mut impl Write, line: Option<&str>) -> io::Result<()> {
    match line {
        Some(line) => write!(out, "\r{:width$}\r", "", width = line.chars().count()),
        None => Ok(()),
    }
}

fn write_log(out: &mut impl Write, line: Option<&str>, buf: &[u8]) -> io::Result<()> {
    erase(out, line)?;
    out.write_all(buf)
}

/// stderr for log lines: clears the spinner line first, and the spinner
/// draws again on its next frame.
pub struct LogWriter;

impl Write for LogWriter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let line = line();
        write_log(&mut io::stderr().lock(), line.as_deref(), buf)?;
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        io::stderr().flush()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spin_returns_the_value_of_fast_work() {
        let text = String::from("borrowed");
        assert_eq!(spin("Working", || text.len()), 8);
    }

    #[test]
    fn spin_passes_a_panic_on() {
        let caught = std::panic::catch_unwind(|| spin("Working", || panic!("boom")));
        let panic = caught.expect_err("the panic reaches the caller");
        assert_eq!(panic.downcast_ref::<&str>(), Some(&"boom"));
    }

    #[test]
    fn spin_leaves_no_line_behind_after_slow_work() {
        spin("Working", || std::thread::sleep(DELAY + FRAME * 2));
        assert!(line().is_none());
    }

    #[test]
    fn log_writer_clears_the_spinner_line_first() {
        let mut out = Vec::new();
        write_log(&mut out, Some("| abc"), b"warn\n").unwrap();
        assert_eq!(out, b"\r     \rwarn\n");

        let mut out = Vec::new();
        write_log(&mut out, None, b"warn\n").unwrap();
        assert_eq!(out, b"warn\n");
    }
}
