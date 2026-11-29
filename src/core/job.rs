//! The OS job that runs `themectl auto`: launchd on macOS, Task Scheduler on
//! Windows, a systemd user timer on Linux.

use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, bail};

pub const LAUNCHD_LABEL: &str = "io.github.nico-mayer.themectl";
pub const TASK_NAME: &str = "themectl-auto";
pub const SYSTEMD_UNIT: &str = "themectl-auto";

#[derive(Debug, PartialEq)]
pub struct JobStatus {
    pub registered: bool,
    pub exe: Option<PathBuf>,
}

/// What the job is called on this OS, for messages.
pub fn description() -> String {
    if cfg!(target_os = "macos") {
        format!("launchd agent {LAUNCHD_LABEL}")
    } else if cfg!(windows) {
        format!("Task Scheduler task {TASK_NAME}")
    } else {
        format!("systemd user timer {SYSTEMD_UNIT}.timer")
    }
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn xml_unescape(s: &str) -> String {
    s.replace("&quot;", "\"")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

/// Text between the first `open` after `after` and the next `close`.
fn between<'a>(text: &'a str, after: &str, open: &str, close: &str) -> Option<&'a str> {
    let rest = &text[text.find(after)? + after.len()..];
    let rest = &rest[rest.find(open)? + open.len()..];
    Some(&rest[..rest.find(close)?])
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn launchd_plist(exe: &Path, path_var: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key>
  <string>{LAUNCHD_LABEL}</string>
  <key>ProgramArguments</key>
  <array>
    <string>{}</string>
    <string>auto</string>
  </array>
  <key>EnvironmentVariables</key>
  <dict>
    <key>PATH</key>
    <string>{}</string>
  </dict>
  <key>StartInterval</key>
  <integer>300</integer>
  <key>RunAtLoad</key>
  <true/>
  <key>ProcessType</key>
  <string>Background</string>
</dict>
</plist>
"#,
        xml_escape(&exe.display().to_string()),
        xml_escape(path_var)
    )
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn launchd_exe(plist: &str) -> Option<PathBuf> {
    between(
        plist,
        "<key>ProgramArguments</key>",
        "<string>",
        "</string>",
    )
    .map(|s| PathBuf::from(xml_unescape(s)))
}

#[cfg_attr(not(windows), allow(dead_code))]
pub fn windows_task(exe: &Path, user: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo>
    <Description>Runs themectl auto for the theme schedule</Description>
  </RegistrationInfo>
  <Triggers>
    <LogonTrigger>
      <Enabled>true</Enabled>
      <UserId>{user}</UserId>
    </LogonTrigger>
    <TimeTrigger>
      <Repetition>
        <Interval>PT5M</Interval>
        <StopAtDurationEnd>false</StopAtDurationEnd>
      </Repetition>
      <StartBoundary>2026-01-01T00:00:00</StartBoundary>
      <Enabled>true</Enabled>
    </TimeTrigger>
  </Triggers>
  <Principals>
    <Principal id="Author">
      <UserId>{user}</UserId>
      <LogonType>InteractiveToken</LogonType>
      <RunLevel>LeastPrivilege</RunLevel>
    </Principal>
  </Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <StartWhenAvailable>true</StartWhenAvailable>
    <ExecutionTimeLimit>PT5M</ExecutionTimeLimit>
    <Enabled>true</Enabled>
  </Settings>
  <Actions Context="Author">
    <Exec>
      <Command>conhost.exe</Command>
      <Arguments>--headless "{}" auto</Arguments>
    </Exec>
  </Actions>
</Task>
"#,
        xml_escape(&exe.display().to_string()),
        user = xml_escape(user),
    )
}

#[cfg_attr(not(windows), allow(dead_code))]
pub fn windows_exe(task_xml: &str) -> Option<PathBuf> {
    let args = xml_unescape(between(task_xml, "<Exec>", "<Arguments>", "</Arguments>")?);
    between(&args, "--headless", "\"", "\"").map(PathBuf::from)
}

#[cfg_attr(any(target_os = "macos", windows), allow(dead_code))]
fn systemd_quote(s: &str) -> String {
    format!(
        "\"{}\"",
        s.replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace('%', "%%")
    )
}

#[cfg_attr(any(target_os = "macos", windows), allow(dead_code))]
pub fn systemd_service(exe: &Path, path_var: &str) -> String {
    format!(
        "[Unit]\nDescription=Apply the themectl theme schedule\n\n[Service]\nType=oneshot\nEnvironment={}\nExecStart={} auto\n",
        systemd_quote(&format!("PATH={path_var}")),
        systemd_quote(&exe.display().to_string())
    )
}

#[cfg_attr(any(target_os = "macos", windows), allow(dead_code))]
pub fn systemd_timer() -> String {
    "[Unit]\nDescription=Run themectl auto every 5 minutes\n\n[Timer]\nOnStartupSec=10s\nOnUnitActiveSec=5min\n\n[Install]\nWantedBy=timers.target\n".into()
}

#[cfg_attr(any(target_os = "macos", windows), allow(dead_code))]
pub fn systemd_exe(service: &str) -> Option<PathBuf> {
    let line = service
        .lines()
        .find_map(|l| l.strip_prefix("ExecStart=\""))?;
    let mut out = String::new();
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => out.push(chars.next()?),
            '"' => return Some(PathBuf::from(out.replace("%%", "%"))),
            c => out.push(c),
        }
    }
    None
}

fn run(cmd: &mut Command) -> anyhow::Result<String> {
    let out = cmd
        .output()
        .with_context(|| format!("cannot run {:?}", cmd.get_program()))?;
    if !out.status.success() {
        bail!(
            "{:?} failed: {}",
            cmd.get_program(),
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn succeeds(cmd: &mut Command) -> bool {
    cmd.output().is_ok_and(|o| o.status.success())
}

#[cfg_attr(windows, allow(dead_code))]
fn path_var() -> String {
    std::env::var("PATH").unwrap_or_default()
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn home() -> anyhow::Result<PathBuf> {
    etcetera::home_dir().context("cannot find the home folder")
}

#[cfg(target_os = "macos")]
mod os {
    use super::*;

    fn plist_path() -> anyhow::Result<PathBuf> {
        Ok(home()?.join(format!("Library/LaunchAgents/{LAUNCHD_LABEL}.plist")))
    }

    fn domain() -> anyhow::Result<String> {
        let uid = run(Command::new("id").arg("-u"))?;
        Ok(format!("gui/{}", uid.trim()))
    }

    pub fn install(exe: &Path) -> anyhow::Result<()> {
        let plist = plist_path()?;
        let domain = domain()?;
        let _ = Command::new("launchctl")
            .args(["bootout", &format!("{domain}/{LAUNCHD_LABEL}")])
            .output();
        crate::plugin::api::fs::write_atomic(&plist, launchd_plist(exe, &path_var()).as_bytes())?;
        // bootout returns before launchd has removed the old job, and an
        // immediate bootstrap then fails with an I/O error.
        let mut tries = 0;
        loop {
            match run(Command::new("launchctl")
                .arg("bootstrap")
                .arg(&domain)
                .arg(&plist))
            {
                Ok(_) => return Ok(()),
                Err(_) if tries < 10 => {
                    tries += 1;
                    std::thread::sleep(std::time::Duration::from_millis(200));
                }
                Err(e) => return Err(e),
            }
        }
    }

    pub fn uninstall() -> anyhow::Result<bool> {
        let plist = plist_path()?;
        let loaded = succeeds(
            Command::new("launchctl").args(["bootout", &format!("{}/{LAUNCHD_LABEL}", domain()?)]),
        );
        let existed = plist.exists();
        if existed {
            std::fs::remove_file(&plist)?;
        }
        Ok(loaded || existed)
    }

    pub fn status() -> anyhow::Result<JobStatus> {
        let exe = std::fs::read_to_string(plist_path()?)
            .ok()
            .and_then(|p| launchd_exe(&p));
        let registered = succeeds(
            Command::new("launchctl").args(["print", &format!("{}/{LAUNCHD_LABEL}", domain()?)]),
        );
        Ok(JobStatus { registered, exe })
    }
}

#[cfg(windows)]
mod os {
    use super::*;

    fn user() -> String {
        let name = std::env::var("USERNAME").unwrap_or_default();
        match std::env::var("USERDOMAIN") {
            Ok(domain) if !domain.is_empty() => format!("{domain}\\{name}"),
            _ => name,
        }
    }

    pub fn install(exe: &Path) -> anyhow::Result<()> {
        let xml = windows_task(exe, &user());
        let mut bytes = vec![0xFF, 0xFE];
        bytes.extend(xml.encode_utf16().flat_map(u16::to_le_bytes));
        let file = std::env::temp_dir().join(format!("{TASK_NAME}-{}.xml", std::process::id()));
        std::fs::write(&file, bytes)?;
        let created = run(Command::new("schtasks")
            .args(["/Create", "/F", "/TN", TASK_NAME, "/XML"])
            .arg(&file));
        let _ = std::fs::remove_file(&file);
        created?;
        run(Command::new("schtasks").args(["/Run", "/TN", TASK_NAME]))?;
        Ok(())
    }

    pub fn uninstall() -> anyhow::Result<bool> {
        if !succeeds(Command::new("schtasks").args(["/Query", "/TN", TASK_NAME])) {
            return Ok(false);
        }
        run(Command::new("schtasks").args(["/Delete", "/F", "/TN", TASK_NAME]))?;
        Ok(true)
    }

    pub fn status() -> anyhow::Result<JobStatus> {
        let out = Command::new("schtasks")
            .args(["/Query", "/XML", "/TN", TASK_NAME])
            .output()
            .context("cannot run schtasks")?;
        if !out.status.success() {
            return Ok(JobStatus {
                registered: false,
                exe: None,
            });
        }
        let xml = String::from_utf8_lossy(&out.stdout);
        Ok(JobStatus {
            registered: true,
            exe: windows_exe(&xml),
        })
    }
}

#[cfg(not(any(target_os = "macos", windows)))]
mod os {
    use super::*;

    fn unit_dir() -> anyhow::Result<PathBuf> {
        let base = etcetera::choose_base_strategy().context("cannot find the config folder")?;
        Ok(etcetera::BaseStrategy::config_dir(&base).join("systemd/user"))
    }

    fn systemctl() -> Command {
        let mut cmd = Command::new("systemctl");
        cmd.arg("--user");
        cmd
    }

    pub fn install(exe: &Path) -> anyhow::Result<()> {
        if which::which("systemctl").is_err() {
            bail!("systemctl not found; the schedule needs systemd user timers on Linux");
        }
        let dir = unit_dir()?;
        let write = crate::plugin::api::fs::write_atomic;
        write(
            &dir.join(format!("{SYSTEMD_UNIT}.service")),
            systemd_service(exe, &path_var()).as_bytes(),
        )?;
        write(
            &dir.join(format!("{SYSTEMD_UNIT}.timer")),
            systemd_timer().as_bytes(),
        )?;
        run(systemctl().arg("daemon-reload"))?;
        run(systemctl().args(["enable", "--now", &format!("{SYSTEMD_UNIT}.timer")]))?;
        run(systemctl().args(["start", "--no-block", &format!("{SYSTEMD_UNIT}.service")]))?;
        Ok(())
    }

    pub fn uninstall() -> anyhow::Result<bool> {
        let dir = unit_dir()?;
        let service = dir.join(format!("{SYSTEMD_UNIT}.service"));
        let timer = dir.join(format!("{SYSTEMD_UNIT}.timer"));
        if !service.exists() && !timer.exists() {
            return Ok(false);
        }
        let _ = systemctl()
            .args(["disable", "--now", &format!("{SYSTEMD_UNIT}.timer")])
            .output();
        for file in [service, timer] {
            if file.exists() {
                std::fs::remove_file(file)?;
            }
        }
        let _ = systemctl().arg("daemon-reload").output();
        Ok(true)
    }

    pub fn status() -> anyhow::Result<JobStatus> {
        let exe = std::fs::read_to_string(unit_dir()?.join(format!("{SYSTEMD_UNIT}.service")))
            .ok()
            .and_then(|s| systemd_exe(&s));
        let registered =
            succeeds(systemctl().args(["is-enabled", "--quiet", &format!("{SYSTEMD_UNIT}.timer")]));
        Ok(JobStatus { registered, exe })
    }
}

pub use os::{install, status, uninstall};

#[cfg(test)]
mod tests {
    use super::*;

    const EXE: &str = "/opt/my \"tools\"/themectl & co";

    #[test]
    fn launchd_snapshot_and_round_trip() {
        let plist = launchd_plist(Path::new(EXE), "/opt/homebrew/bin:/usr/bin");
        assert_eq!(launchd_exe(&plist), Some(PathBuf::from(EXE)));
        insta::assert_snapshot!(plist);
    }

    #[test]
    fn windows_snapshot_and_round_trip() {
        let exe = r"C:\Users\me\AppData\Local\mise\installs\themectl\1.0.0\themectl.exe";
        let xml = windows_task(Path::new(exe), r"PC\me");
        assert_eq!(windows_exe(&xml), Some(PathBuf::from(exe)));
        insta::assert_snapshot!(xml);
    }

    #[test]
    fn systemd_snapshot_and_round_trip() {
        let exe = "/home/me/bin/theme 100%\\ctl";
        let service = systemd_service(Path::new(exe), "/usr/local/bin:/usr/bin");
        assert_eq!(systemd_exe(&service), Some(PathBuf::from(exe)));
        insta::assert_snapshot!(format!("{service}\n---\n{}", systemd_timer()));
    }
}
