use anyhow::{Context, bail};
use jiff::civil::Time;
use jiff::{Timestamp, ZonedDateTime};

use super::store::{self, Appearance, Store, Theme};

/// `[schedule]` in `themectl.toml`.
#[derive(Debug, Clone, PartialEq)]
pub struct Schedule {
    pub light: Slot,
    pub dark: Slot,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Slot {
    pub at: Time,
    pub theme: Choice,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Choice {
    Id(String),
    Random,
    List(Vec<String>),
}

impl std::fmt::Display for Choice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Id(id) => f.write_str(id),
            Self::Random => f.write_str("random"),
            Self::List(ids) => f.write_str(&ids.join(", ")),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Active {
    pub appearance: Appearance,
    pub start: ZonedDateTime,
}

impl Schedule {
    pub fn parse(table: toml::Table) -> anyhow::Result<Self> {
        let mut light = None;
        let mut dark = None;
        for (key, value) in table {
            let slot = match key.as_str() {
                "light" => &mut light,
                "dark" => &mut dark,
                _ => bail!("unknown key \"schedule.{key}\"; use \"light\" and \"dark\""),
            };
            *slot = Some(parse_slot(&key, value)?);
        }
        let missing = if light.is_none() { "light" } else { "dark" };
        let (Some(light), Some(dark)) = (light, dark) else {
            bail!(
                "[schedule] needs a \"{missing}\" slot, for example {missing} = {{ at = \"07:00\", theme = \"random\" }}"
            );
        };
        if light.at == dark.at {
            bail!("schedule.light.at and schedule.dark.at need different times");
        }
        Ok(Self { light, dark })
    }

    pub fn slot(&self, appearance: Appearance) -> &Slot {
        match appearance {
            Appearance::Light => &self.light,
            Appearance::Dark => &self.dark,
        }
    }

    /// The slot whose most recent start is the latest.
    pub fn active(&self, now: &ZonedDateTime) -> anyhow::Result<Active> {
        let light = last_start(self.light.at, now)?;
        let dark = last_start(self.dark.at, now)?;
        Ok(if light.timestamp() > dark.timestamp() {
            Active {
                appearance: Appearance::Light,
                start: light,
            }
        } else {
            Active {
                appearance: Appearance::Dark,
                start: dark,
            }
        })
    }

    /// The next slot start after `now`.
    pub fn next(&self, now: &ZonedDateTime) -> anyhow::Result<Active> {
        let active = self.active(now)?;
        let appearance = match active.appearance {
            Appearance::Light => Appearance::Dark,
            Appearance::Dark => Appearance::Light,
        };
        let at = self.slot(appearance).at;
        let mut start = on_day(now.date(), at, now)?;
        if start.timestamp() <= now.timestamp() {
            start = on_day(now.date().tomorrow()?, at, now)?;
        }
        Ok(Active { appearance, start })
    }
}

fn parse_slot(name: &str, value: toml::Value) -> anyhow::Result<Slot> {
    let toml::Value::Table(table) = value else {
        bail!("schedule.{name} must be a table like {{ at = \"07:00\", theme = \"random\" }}");
    };
    let mut at = None;
    let mut theme = None;
    for (key, value) in table {
        match key.as_str() {
            "at" => at = Some(parse_time(name, &value)?),
            "theme" => theme = Some(parse_choice(name, value)?),
            _ => bail!("unknown key \"schedule.{name}.{key}\"; use \"at\" and \"theme\""),
        }
    }
    let Some(at) = at else {
        bail!("schedule.{name}.at is missing; set a time like \"07:00\"");
    };
    let Some(theme) = theme else {
        bail!("schedule.{name}.theme is missing; set a theme id, \"random\" or a list of ids");
    };
    Ok(Slot { at, theme })
}

fn parse_time(name: &str, value: &toml::Value) -> anyhow::Result<Time> {
    let bad =
        || anyhow::anyhow!("schedule.{name}.at must be a 24-hour time as \"HH:MM\", found {value}");
    let text = value.as_str().ok_or_else(bad)?;
    let b = text.as_bytes();
    if b.len() != 5 || b[2] != b':' || ![0, 1, 3, 4].iter().all(|&i| b[i].is_ascii_digit()) {
        return Err(bad());
    }
    let hour: i8 = text[..2].parse()?;
    let minute: i8 = text[3..].parse()?;
    Time::new(hour, minute, 0, 0).map_err(|_| bad())
}

fn parse_choice(name: &str, value: toml::Value) -> anyhow::Result<Choice> {
    let bad = || {
        anyhow::anyhow!(
            "schedule.{name}.theme must be a theme id (name or name:variant, like \"nord:night\"), \"random\" or a list of ids"
        )
    };
    let id = |v: toml::Value| match v {
        toml::Value::String(s) if s != "random" && store::parse_id(&s).is_some() => Ok(s),
        _ => Err(bad()),
    };
    match value {
        toml::Value::String(s) if s == "random" => Ok(Choice::Random),
        toml::Value::Array(items) if !items.is_empty() => Ok(Choice::List(
            items.into_iter().map(id).collect::<anyhow::Result<_>>()?,
        )),
        other => Ok(Choice::Id(id(other)?)),
    }
}

fn on_day(day: jiff::civil::Date, at: Time, now: &ZonedDateTime) -> anyhow::Result<ZonedDateTime> {
    day.to_datetime(at)
        .to_zoned_datetime(now.time_zone().clone())
        .context("cannot place the slot time in the local time zone")
}

fn last_start(at: Time, now: &ZonedDateTime) -> anyhow::Result<ZonedDateTime> {
    let today = on_day(now.date(), at, now)?;
    if today.timestamp() <= now.timestamp() {
        return Ok(today);
    }
    on_day(now.date().yesterday()?, at, now)
}

/// Whether `auto` has to apply the slot that started at `start`. A
/// recorded start after `now` means the clock moved back and counts as none.
pub fn needs_apply(start: Timestamp, recorded: Option<Timestamp>, now: Timestamp) -> bool {
    !recorded.is_some_and(|r| start <= r && r <= now)
}

/// The theme for a slot; list entries that do not resolve are skipped with
/// a warning.
pub fn choose(
    store: &Store,
    choice: &Choice,
    appearance: Appearance,
    current: Option<&str>,
) -> anyhow::Result<Theme> {
    match choice {
        Choice::Id(id) => store.resolve(id),
        Choice::Random => store.random(Some(appearance), current),
        Choice::List(ids) => {
            let mut themes = Vec::new();
            for id in ids {
                match store.resolve(id) {
                    Ok(t) => themes.push(t),
                    Err(e) => {
                        tracing::warn!("{id} in schedule.{appearance}.theme is skipped: {e:#}")
                    }
                }
            }
            if themes.len() > 1 {
                themes.retain(|t| Some(t.id.as_str()) != current);
            }
            if themes.is_empty() {
                bail!(
                    "no theme in schedule.{appearance}.theme resolves; run `themectl list` to see themes"
                );
            }
            Ok(themes.swap_remove(fastrand::usize(..themes.len())))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> anyhow::Result<Schedule> {
        let table: toml::Table = text.parse().unwrap();
        Schedule::parse(table)
    }

    fn err(text: &str) -> String {
        format!("{:#}", parse(text).unwrap_err())
    }

    const BASIC: &str = "light = { at = \"07:00\", theme = \"random\" }\ndark = { at = \"19:00\", theme = [\"nord:night\", \"tokyo-night:storm\"] }\n";

    fn at(s: &str) -> ZonedDateTime {
        s.parse().unwrap()
    }

    #[test]
    fn readme_example_parses() {
        let readme = include_str!("../../README.md");
        let start = readme
            .find(
                "```toml
[schedule]
",
            )
            .unwrap()
            + "```toml
"
            .len();
        let block = &readme[start..start + readme[start..].find("```").unwrap()];
        let table: toml::Table = block.parse().unwrap();
        let schedule = table["schedule"].as_table().unwrap().clone();
        Schedule::parse(schedule).unwrap();
    }

    #[test]
    fn valid_schedule() {
        let s = parse(BASIC).unwrap();
        assert_eq!(s.light.at, Time::new(7, 0, 0, 0).unwrap());
        assert_eq!(s.light.theme, Choice::Random);
        assert_eq!(
            s.dark.theme,
            Choice::List(vec!["nord:night".into(), "tokyo-night:storm".into()])
        );
        let single = parse("light = { at = \"06:30\", theme = \"nord:day\" }\ndark = { at = \"23:59\", theme = \"nord:night\" }").unwrap();
        assert_eq!(single.light.theme, Choice::Id("nord:day".into()));
    }

    #[test]
    fn bad_times() {
        for t in ["7am", "7:00", "07:00:00", "24:00", "12:60", "ab:cd"] {
            let e = err(&BASIC.replace("07:00", t));
            assert!(
                e.contains("schedule.light.at") && e.contains("HH:MM"),
                "{t}: {e}"
            );
        }
    }

    #[test]
    fn missing_slot_and_same_time() {
        let e = err("light = { at = \"07:00\", theme = \"random\" }");
        assert!(e.contains("\"dark\" slot"), "{e}");
        let e = err(&BASIC.replace("19:00", "07:00"));
        assert!(e.contains("different times"), "{e}");
    }

    #[test]
    fn bad_themes_and_keys() {
        for theme in ["[]", "[\"random\"]", "1", "\"a:b:c\"", "\"nord/night\""] {
            let e = err(&BASIC.replace("\"random\"", theme));
            assert!(e.contains("schedule.light.theme"), "{theme}: {e}");
        }
        let e = err(&BASIC.replace("\"random\"", "\"nord/night\""));
        assert!(e.contains("name or name:variant"), "{e}");
        for theme in [
            "\"nord\"",
            "\"everforest\"",
            "\"nord:night\"",
            "[\"nord\", \"x:y\"]",
        ] {
            assert!(
                parse(&BASIC.replace("\"random\"", theme)).is_ok(),
                "{theme}"
            );
        }
        assert!(err(&format!("{BASIC}noon = 1\n")).contains("schedule.noon"));
        let e = err(&BASIC.replace("theme = \"random\"", "theme = \"random\", when = 1"));
        assert!(e.contains("schedule.light.when"), "{e}");
    }

    #[test]
    fn active_slot() {
        let s = parse(BASIC).unwrap();
        let evening = s
            .active(&at("2026-11-29T22:30:00+01:00[Europe/Berlin]"))
            .unwrap();
        assert_eq!(evening.appearance, Appearance::Dark);
        assert_eq!(
            evening.start,
            at("2026-11-29T19:00:00+01:00[Europe/Berlin]")
        );

        let night = s
            .active(&at("2026-11-30T02:00:00+01:00[Europe/Berlin]"))
            .unwrap();
        assert_eq!(night.appearance, Appearance::Dark);
        assert_eq!(night.start, at("2026-11-29T19:00:00+01:00[Europe/Berlin]"));

        let exact = s
            .active(&at("2026-11-30T07:00:00+01:00[Europe/Berlin]"))
            .unwrap();
        assert_eq!(exact.appearance, Appearance::Light);
        assert_eq!(exact.start, at("2026-11-30T07:00:00+01:00[Europe/Berlin]"));

        let next = s
            .next(&at("2026-11-29T22:30:00+01:00[Europe/Berlin]"))
            .unwrap();
        assert_eq!(next.appearance, Appearance::Light);
        assert_eq!(next.start, at("2026-11-30T07:00:00+01:00[Europe/Berlin]"));
    }

    #[test]
    fn dst_gap_and_repeat() {
        // Berlin skips 02:00-03:00 on 2026-03-29 and repeats it on 2026-10-25.
        let s = parse(&BASIC.replace("07:00", "02:30")).unwrap();
        let gap = s
            .active(&at("2026-03-29T03:10:00+02:00[Europe/Berlin]"))
            .unwrap();
        assert_eq!(
            gap.appearance,
            Appearance::Dark,
            "02:30 moves to 03:30, not yet passed"
        );
        let after = s
            .active(&at("2026-03-29T03:40:00+02:00[Europe/Berlin]"))
            .unwrap();
        assert_eq!(after.appearance, Appearance::Light);
        assert_eq!(after.start, at("2026-03-29T03:30:00+02:00[Europe/Berlin]"));

        let first = at("2026-10-25T02:30:00+02:00[Europe/Berlin]");
        let second = at("2026-10-25T02:45:00+01:00[Europe/Berlin]");
        let a = s.active(&first).unwrap();
        let b = s.active(&second).unwrap();
        assert_eq!(a.start, b.start, "the repeated hour starts the slot once");
        assert!(!needs_apply(
            b.start.timestamp(),
            Some(a.start.timestamp()),
            second.timestamp()
        ));
    }

    fn store() -> (tempfile::TempDir, Store) {
        use crate::core::{dirs::Dirs, lock::Lock, store::tests};
        let tmp = tempfile::tempdir().unwrap();
        let dirs = Dirs::under(tmp.path());
        tests::write_theme(&dirs.own_themes(), "catppuccin", &tests::catppuccin());
        let store = Store::new(&dirs, &Lock::default());
        (tmp, store)
    }

    #[test]
    fn choose_by_id_random_and_list() {
        let (_tmp, store) = store();
        let id = Choice::Id("catppuccin:latte".into());
        let t = choose(&store, &id, Appearance::Dark, None).unwrap();
        assert_eq!(t.id, "catppuccin:latte");

        let t = choose(&store, &Choice::Random, Appearance::Light, None).unwrap();
        assert_eq!(t.id, "catppuccin:latte");

        let list = Choice::List(vec![
            "catppuccin:mocha".into(),
            "gone:x".into(),
            "catppuccin:latte".into(),
        ]);
        for _ in 0..20 {
            let t = choose(&store, &list, Appearance::Dark, Some("catppuccin:mocha")).unwrap();
            assert_eq!(t.id, "catppuccin:latte");
        }
        let only_current = Choice::List(vec!["catppuccin:mocha".into()]);
        let t = choose(
            &store,
            &only_current,
            Appearance::Dark,
            Some("catppuccin:mocha"),
        )
        .unwrap();
        assert_eq!(t.id, "catppuccin:mocha");
    }

    #[test]
    fn choose_nothing_resolves() {
        let (_tmp, store) = store();
        let list = Choice::List(vec!["gone:x".into()]);
        let e = choose(&store, &list, Appearance::Dark, None)
            .unwrap_err()
            .to_string();
        assert!(
            e.contains("schedule.dark.theme") && e.contains("themectl list"),
            "{e}"
        );
    }

    #[test]
    fn apply_check() {
        let start: Timestamp = "2026-11-29T18:00:00Z".parse().unwrap();
        let now: Timestamp = "2026-11-29T20:00:00Z".parse().unwrap();
        let earlier: Timestamp = "2026-11-29T06:00:00Z".parse().unwrap();
        let future: Timestamp = "2026-11-30T06:00:00Z".parse().unwrap();
        assert!(needs_apply(start, None, now));
        assert!(needs_apply(start, Some(earlier), now));
        assert!(!needs_apply(start, Some(start), now));
        assert!(needs_apply(start, Some(future), now), "clock moved back");
    }
}
