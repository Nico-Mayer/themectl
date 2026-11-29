use std::io::Read;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use anyhow::{Context, bail};
use serde::Serialize;

pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(10);
const PIPE_GRACE: Duration = Duration::from_millis(200);

#[derive(Debug, Serialize)]
pub struct Output {
    pub code: i32,
    pub stdout: String,
    pub stderr: String,
}

/// Finds a program on `PATH`; on Windows this honors `PATHEXT`.
pub fn which(name: &str) -> Option<PathBuf> {
    which::which(name).ok()
}

/// Runs `cmd` without a shell. Stops it at `timeout` or `deadline`, whichever
/// comes first.
pub fn exec(
    cmd: &str,
    args: &[String],
    timeout: Option<Duration>,
    deadline: Instant,
) -> anyhow::Result<Output> {
    let program = which(cmd).with_context(|| format!("program \"{cmd}\" not found"))?;
    run(&program, cmd, args, timeout, deadline)
}

fn run(
    program: &std::path::Path,
    cmd: &str,
    args: &[String],
    timeout: Option<Duration>,
    deadline: Instant,
) -> anyhow::Result<Output> {
    let limit = timeout
        .unwrap_or(DEFAULT_TIMEOUT)
        .min(deadline.saturating_duration_since(Instant::now()));

    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .with_context(|| format!("cannot run \"{cmd}\""))?;

    let read = |mut pipe: Box<dyn Read + Send>| {
        let buf = Arc::new(Mutex::new(Vec::new()));
        let (done, finished) = mpsc::channel::<()>();
        let sink = buf.clone();
        std::thread::spawn(move || {
            let mut chunk = [0u8; 8192];
            while let Ok(n @ 1..) = pipe.read(&mut chunk) {
                sink.lock()
                    .expect("pipe buffer")
                    .extend_from_slice(&chunk[..n]);
            }
            let _ = done.send(());
        });
        (buf, finished)
    };
    let stdout = read(Box::new(child.stdout.take().expect("piped")));
    let stderr = read(Box::new(child.stderr.take().expect("piped")));

    let stop = Instant::now() + limit;
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if Instant::now() >= stop {
            let _ = child.kill();
            let _ = child.wait();
            bail!(
                "\"{cmd}\" did not finish within {:.1}s",
                limit.as_secs_f64()
            );
        }
        std::thread::sleep(Duration::from_millis(10));
    };

    // A background child (`waybar &`) can keep the pipes open forever, so
    // take what has arrived instead of waiting for them to close.
    let collect = |(buf, finished): (Arc<Mutex<Vec<u8>>>, mpsc::Receiver<()>)| {
        let wait = PIPE_GRACE.min(stop.saturating_duration_since(Instant::now()));
        let _ = finished.recv_timeout(wait);
        String::from_utf8_lossy(&buf.lock().expect("pipe buffer")).into_owned()
    };
    Ok(Output {
        code: status.code().unwrap_or(-1),
        stdout: collect(stdout),
        stderr: collect(stderr),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn far() -> Instant {
        Instant::now() + Duration::from_secs(60)
    }

    #[test]
    fn runs_git_version() {
        let out = exec("git", &["--version".into()], None, far()).unwrap();
        assert_eq!(out.code, 0);
        assert!(out.stdout.starts_with("git version"));
    }

    #[test]
    fn non_zero_exit_does_not_fail() {
        let out = exec("git", &["--no-such-flag".into()], None, far()).unwrap();
        assert_ne!(out.code, 0);
        assert!(!out.stderr.is_empty());
    }

    #[test]
    fn missing_program() {
        assert!(which("themectl-no-such-program").is_none());
        let err = exec("themectl-no-such-program", &[], None, far()).unwrap_err();
        assert!(err.to_string().contains("not found"));
    }

    #[test]
    fn timeout_is_capped_by_deadline() {
        let (cmd, args): (&str, Vec<String>) = if cfg!(windows) {
            (
                "powershell",
                vec![
                    "-NoProfile".into(),
                    "-Command".into(),
                    "Start-Sleep 10".into(),
                ],
            )
        } else {
            ("sleep", vec!["10".into()])
        };
        let start = Instant::now();
        let deadline = start + Duration::from_millis(500);
        let err = exec(cmd, &args, Some(Duration::from_secs(600)), deadline).unwrap_err();
        assert!(err.to_string().contains("did not finish"));
        assert!(start.elapsed() < Duration::from_secs(5));
    }

    #[cfg(unix)]
    #[test]
    fn background_child_does_not_block() {
        let start = Instant::now();
        let script = "echo started; sleep 30 &";
        let out = exec("sh", &["-c".into(), script.into()], None, far()).unwrap();
        assert_eq!(out.stdout.trim(), "started");
        assert!(start.elapsed() < Duration::from_secs(5));
    }

    #[cfg(windows)]
    #[test]
    fn background_child_does_not_block() {
        let start = Instant::now();
        let script = "echo started & start /b powershell -NoProfile -Command Start-Sleep 30";
        let out = exec("cmd", &["/c".into(), script.into()], None, far()).unwrap();
        assert_eq!(out.stdout.trim(), "started");
        assert!(start.elapsed() < Duration::from_secs(5));
    }

    #[cfg(windows)]
    #[test]
    fn runs_cmd_script_by_bare_name() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("themectl-test-tool.cmd"),
            "@echo hello %1\r\n",
        )
        .unwrap();
        let cwd = std::env::current_dir().unwrap();
        let program = which::which_in("themectl-test-tool", Some(dir.path()), cwd).unwrap();
        let out = run(
            &program,
            "themectl-test-tool",
            &["there".into()],
            None,
            far(),
        )
        .unwrap();
        assert_eq!(out.stdout.trim(), "hello there");
    }
}
