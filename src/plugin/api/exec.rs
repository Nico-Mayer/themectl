use std::io::Read;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use anyhow::{Context, bail};
use serde::Serialize;

pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(10);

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
        std::thread::spawn(move || {
            let mut buf = Vec::new();
            let _ = pipe.read_to_end(&mut buf);
            String::from_utf8_lossy(&buf).into_owned()
        })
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

    Ok(Output {
        code: status.code().unwrap_or(-1),
        stdout: stdout.join().unwrap_or_default(),
        stderr: stderr.join().unwrap_or_default(),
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
