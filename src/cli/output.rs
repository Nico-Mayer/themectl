use std::io::IsTerminal;

use crate::plugin::target::{Outcome, SkipReason};

/// Pickers only run when a person can answer them.
pub fn interactive() -> bool {
    std::io::stdin().is_terminal() && std::io::stdout().is_terminal()
}

/// One line per target that ran, plus what changed when `verbose`.
pub fn outcome_lines(outcomes: &[(String, Outcome)], verbose: bool) -> Vec<String> {
    let width = outcomes.iter().map(|(n, _)| n.len()).max().unwrap_or(0);
    let mut lines = Vec::new();
    for (name, outcome) in outcomes {
        let status = match outcome {
            Outcome::Applied { .. } => "updated".to_string(),
            Outcome::Unchanged => "unchanged".to_string(),
            Outcome::Skipped {
                reason: SkipReason::Unsupported,
            } if name == "wallpaper" => "skipped: no wallpaper for this theme".to_string(),
            Outcome::Skipped {
                reason: SkipReason::Unsupported,
            } => format!("skipped: theme has no {name} section"),
            Outcome::Skipped {
                reason: SkipReason::Unhealthy(msg),
            } => format!("skipped: {msg}"),
            Outcome::Failed { error } => format!("failed: {error}"),
        };
        lines.push(format!("{name:<width$}  {status}"));
        if verbose && let Outcome::Applied { changed } = outcome {
            lines.extend(changed.iter().map(|c| format!("{:width$}    {c}", "")));
        }
    }
    lines
}

pub fn any_failed(outcomes: &[(String, Outcome)]) -> bool {
    outcomes
        .iter()
        .any(|(_, o)| matches!(o, Outcome::Failed { .. }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<(String, Outcome)> {
        vec![
            (
                "ghostty".into(),
                Outcome::Applied {
                    changed: vec!["~/.config/ghostty/themes/themectl".into()],
                },
            ),
            ("helix".into(), Outcome::Unchanged),
            (
                "nvim".into(),
                Outcome::Skipped {
                    reason: SkipReason::Unsupported,
                },
            ),
            (
                "wallpaper".into(),
                Outcome::Skipped {
                    reason: SkipReason::Unsupported,
                },
            ),
            (
                "zed".into(),
                Outcome::Skipped {
                    reason: SkipReason::Unhealthy("zed is not installed".into()),
                },
            ),
            (
                "vscode".into(),
                Outcome::Failed {
                    error: "settings.json is not valid JSON".into(),
                },
            ),
        ]
    }

    #[test]
    fn lines() {
        insta::assert_snapshot!(outcome_lines(&sample(), false).join("\n"));
    }

    #[test]
    fn verbose_lines() {
        insta::assert_snapshot!(outcome_lines(&sample(), true).join("\n"));
    }

    #[test]
    fn failed_detected() {
        assert!(any_failed(&sample()));
        assert!(!any_failed(&sample()[..2]));
    }
}
