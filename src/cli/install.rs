use std::fs::File;
use std::path::Path;
use std::process::ExitCode;

use anyhow::{Context, bail};

use super::{feedback, output};
use crate::core::dirs::Dirs;
use crate::core::install::{self, Change, PluginInfo, Report, short};
use crate::core::lock::{self, Kind, Lock};
use crate::core::state::State;
use crate::core::store;

/// The lock file is read only after `hold` succeeds, so a run that waited
/// sees the entries of the run before it.
fn load() -> anyhow::Result<(Dirs, Lock, File)> {
    let dirs = Dirs::detect()?;
    let held = lock::hold(&dirs)?;
    let lock = Lock::load(&dirs.lock_file())?;
    Ok((dirs, lock, held))
}

pub fn trust_text(info: &PluginInfo) -> String {
    let m = &info.manifest;
    let version = m
        .version
        .as_deref()
        .map(|v| format!(" {v}"))
        .unwrap_or_default();
    let commit = info
        .commit
        .as_deref()
        .map(|c| format!(" ({})", short(c)))
        .unwrap_or_default();
    let platforms: Vec<_> = m.platforms.iter().map(|p| p.to_string()).collect();
    format!(
        "Plugin {}{version}\n  {}\n  from {}{commit}\n  platforms: {}\nPlugins run code with your user's rights. Only install plugins you trust.",
        m.name,
        m.description,
        info.source,
        platforms.join(", ")
    )
}

fn wait(title: &dyn Fn() -> String, work: &mut (dyn FnMut() + Send)) {
    feedback::wait_live(title, work)
}

fn ask(title: &str, description: &str) -> anyhow::Result<bool> {
    match demand::Confirm::new(title).description(description).run() {
        Ok(answer) => Ok(answer),
        Err(e) if e.kind() == std::io::ErrorKind::Interrupted => Ok(false),
        Err(e) => Err(e).context("confirmation failed"),
    }
}

pub fn install(
    source: &str,
    subdir: Option<&str>,
    name: Option<&str>,
    yes: bool,
) -> anyhow::Result<ExitCode> {
    let (dirs, mut lock, _held) = load()?;
    let mut trust = |info: &PluginInfo| -> anyhow::Result<bool> {
        let text = trust_text(info);
        if yes {
            println!("{text}");
            return Ok(true);
        }
        if !output::interactive() {
            bail!(
                "installing plugin {} needs your confirmation; rerun with --yes",
                info.manifest.name
            );
        }
        ask(&format!("Install plugin {}?", info.manifest.name), &text)
    };
    let Some(done) = install::install(&dirs, &mut lock, source, subdir, name, &mut trust, &wait)?
    else {
        println!("Nothing was installed.");
        return Ok(ExitCode::SUCCESS);
    };
    let at = done
        .commit
        .as_deref()
        .map(|c| format!(" ({})", short(c)))
        .unwrap_or_default();
    match done.kind {
        Kind::Theme => {
            println!("Installed theme {}{at}.", done.name);
            if let Some(first) = done.ids.first() {
                println!("Apply it with `themectl set {first}`.");
            }
        }
        Kind::Plugin => println!("Installed plugin {}{at}.", done.name),
    }
    Ok(ExitCode::SUCCESS)
}

pub fn uninstall(name: &str, kind: Option<Kind>, yes: bool) -> anyhow::Result<ExitCode> {
    let (dirs, mut lock, _held) = load()?;
    let (kind, _) = install::uninstall(&dirs, &mut lock, name, kind, &mut confirm_discard(yes))?;
    println!("Uninstalled {kind} {name}.");
    let current = State::load(&dirs.state_file()).ok().and_then(|s| s.theme);
    if kind == Kind::Theme
        && current
            .as_deref()
            .is_some_and(|id| store::parse_id(id).is_some_and(|(theme, _)| theme == name))
    {
        tracing::warn!(
            "the current theme {} was part of {name}; run `themectl set` to choose another",
            current.unwrap_or_default()
        );
    }
    Ok(ExitCode::SUCCESS)
}

fn confirm_discard(yes: bool) -> impl FnMut(&Path) -> bool {
    move |dir: &Path| {
        yes || (output::interactive()
            && ask(
                &format!("Discard local changes in {}?", dir.display()),
                "Your edits in this folder will be lost.",
            )
            .unwrap_or(false))
    }
}

pub fn update(name: Option<&str>, yes: bool) -> anyhow::Result<ExitCode> {
    let (dirs, mut lock, _held) = load()?;
    let width = label_width(&lock, name)?;
    let reports = install::update(
        &dirs,
        &mut lock,
        name,
        &mut confirm_discard(yes),
        &wait,
        &mut |r| println!("{}", report_line(r, width)),
    )?;
    Ok(finish(&reports, "Nothing is installed from git."))
}

pub fn sync(yes: bool) -> anyhow::Result<ExitCode> {
    let (dirs, lock, _held) = load()?;
    let width = label_width(&lock, None)?;
    let reports = install::sync(&dirs, &lock, &mut confirm_discard(yes), &wait, &mut |r| {
        println!("{}", report_line(r, width))
    })?;
    Ok(finish(
        &reports,
        "Nothing to sync: themectl.lock has no git entries.",
    ))
}

fn label(kind: Kind, name: &str) -> String {
    format!("{kind} {name}")
}

/// Lines print one by one, so the column width comes from the lock.
fn label_width(lock: &Lock, only: Option<&str>) -> anyhow::Result<usize> {
    Ok(install::git_entries(lock, only)?
        .iter()
        .map(|(kind, name, ..)| label(*kind, name).len())
        .max()
        .unwrap_or(0))
}

fn report_line(r: &Report, width: usize) -> String {
    let status = match &r.change {
        Change::UpToDate => "up to date".to_string(),
        Change::Moved {
            from: Some(from),
            to,
        } => format!("{} -> {}", short(from), short(to)),
        Change::Moved { from: None, to } => format!("installed at {}", short(to)),
        Change::Skipped(why) => format!("skipped: {why}"),
        Change::Failed(why) => format!("failed: {why}"),
    };
    format!("{:<width$}  {status}", label(r.kind, &r.name))
}

fn finish(reports: &[Report], empty: &str) -> ExitCode {
    if reports.is_empty() {
        println!("{empty}");
    }
    if reports
        .iter()
        .any(|r| matches!(r.change, Change::Failed(_)))
    {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugin::manifest;

    #[test]
    fn trust_prompt_text() {
        let m = manifest::parse(
            "name = \"ghostty\"\napi = 1\ndescription = \"Ghostty terminal\"\nversion = \"1.0.0\"\nplatforms = [\"macos\", \"linux\"]\n",
        )
        .unwrap();
        let info = PluginInfo {
            source: "https://github.com/x/ghostty".into(),
            commit: Some("3f2a9c1b3f2a9c1b".into()),
            manifest: m,
        };
        insta::assert_snapshot!(trust_text(&info));
    }

    #[test]
    fn result_lines_align_before_all_reports_exist() {
        let mut lock = Lock::default();
        for name in ["nord", "rose-pine"] {
            lock.themes.insert(
                name.into(),
                lock::Entry::Git {
                    url: format!("https://github.com/x/{name}"),
                    subdir: None,
                    commit: "3f2a9c1b3f2a9c1b".into(),
                },
            );
        }
        let width = label_width(&lock, None).unwrap();
        let line = |name: &str, change| {
            let report = Report {
                kind: Kind::Theme,
                name: name.into(),
                change,
            };
            report_line(&report, width)
        };
        assert_eq!(
            line("nord", Change::UpToDate),
            "theme nord       up to date"
        );
        assert_eq!(
            line("rose-pine", Change::Skipped("why".into())),
            "theme rose-pine  skipped: why"
        );
        assert_eq!(
            label_width(&lock, Some("nord")).unwrap(),
            "theme nord".len()
        );
        assert!(label_width(&lock, Some("nope")).is_err());
    }
}
