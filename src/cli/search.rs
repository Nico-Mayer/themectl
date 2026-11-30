use std::process::ExitCode;

use anyhow::{Context, bail};
use serde::{Deserialize, Serialize};

use super::feedback;

const API: &str = "https://api.github.com/search/repositories";

#[derive(Debug, Clone, Deserialize)]
struct Repo {
    full_name: String,
    description: Option<String>,
    html_url: String,
    stargazers_count: u64,
}

#[derive(Deserialize)]
struct Page {
    items: Vec<Repo>,
}

#[derive(Debug)]
struct Hit {
    kinds: Vec<&'static str>,
    repo: Repo,
}

#[derive(Serialize)]
struct HitJson<'a> {
    kinds: &'a [&'static str],
    repo: &'a str,
    description: Option<&'a str>,
    url: &'a str,
    stars: u64,
}

fn to_json(hits: &[Hit]) -> serde_json::Result<String> {
    let rows: Vec<_> = hits
        .iter()
        .map(|h| HitJson {
            kinds: &h.kinds,
            repo: &h.repo.full_name,
            description: h.repo.description.as_deref(),
            url: &h.repo.html_url,
            stars: h.repo.stargazers_count,
        })
        .collect();
    serde_json::to_string_pretty(&rows)
}

pub fn search(query: Option<String>, json: bool) -> anyhow::Result<ExitCode> {
    let query = query.unwrap_or_default();
    let found = feedback::wait("Searching GitHub", || -> anyhow::Result<_> {
        let mut found = Vec::new();
        for (kind, topic) in [("theme", "themectl-theme"), ("plugin", "themectl-plugin")] {
            let body = fetch(&format!("topic:{topic} {query}"))?;
            found.push((kind, parse(&body)?));
        }
        Ok(found)
    })?;
    let hits = merge(found);
    if json {
        println!("{}", to_json(&hits)?);
        return Ok(ExitCode::SUCCESS);
    }
    if hits.is_empty() {
        println!("No themes or plugins found.");
        return Ok(ExitCode::SUCCESS);
    }
    let width = hits
        .iter()
        .map(|h| h.repo.full_name.len())
        .max()
        .unwrap_or(0);
    for h in hits {
        let kind = h.kinds.join(", ");
        let description = h.repo.description.unwrap_or_default();
        println!("{kind:<13}  {:<width$}  {description}", h.repo.full_name);
        println!(
            "{:<13}  {:<width$}  themectl install {}",
            "", "", h.repo.html_url
        );
    }
    Ok(ExitCode::SUCCESS)
}

fn fetch(q: &str) -> anyhow::Result<String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .timeout_global(Some(std::time::Duration::from_secs(20)))
        .build()
        .into();
    let mut req = agent
        .get(API)
        .query("q", q)
        .query("sort", "stars")
        .query("per_page", "50")
        .header("User-Agent", "themectl")
        .header("Accept", "application/vnd.github+json");
    if let Ok(token) = std::env::var("GITHUB_TOKEN") {
        req = req.header("Authorization", format!("Bearer {token}"));
    }
    let mut resp = req.call().context("cannot reach GitHub")?;
    let status = resp.status().as_u16();
    let remaining = resp
        .headers()
        .get("x-ratelimit-remaining")
        .and_then(|v| v.to_str().ok())
        .map(str::to_string);
    let body = resp.body_mut().read_to_string()?;
    check_status(status, remaining.as_deref())?;
    Ok(body)
}

fn check_status(status: u16, remaining: Option<&str>) -> anyhow::Result<()> {
    match status {
        200 => Ok(()),
        403 | 429 if remaining == Some("0") => {
            bail!(
                "GitHub's search limit is reached; set GITHUB_TOKEN to a GitHub token and try again"
            )
        }
        _ => bail!("GitHub search failed with HTTP {status}"),
    }
}

fn parse(body: &str) -> anyhow::Result<Vec<Repo>> {
    Ok(serde_json::from_str::<Page>(body)
        .context("unexpected answer from GitHub")?
        .items)
}

/// One hit per repository, most stars first.
fn merge(found: Vec<(&'static str, Vec<Repo>)>) -> Vec<Hit> {
    let mut hits: Vec<Hit> = Vec::new();
    for (kind, repos) in found {
        for repo in repos {
            match hits.iter_mut().find(|h| h.repo.full_name == repo.full_name) {
                Some(h) => h.kinds.push(kind),
                None => hits.push(Hit {
                    kinds: vec![kind],
                    repo,
                }),
            }
        }
    }
    hits.sort_by_key(|h| std::cmp::Reverse(h.repo.stargazers_count));
    hits
}

#[cfg(test)]
mod tests {
    use super::*;

    const THEMES: &str = r#"{"total_count":2,"items":[
        {"full_name":"themectl/nord","description":"Nord","html_url":"https://github.com/themectl/nord","stargazers_count":3,"topics":["themectl-theme"]},
        {"full_name":"x/both","description":null,"html_url":"https://github.com/x/both","stargazers_count":9}
    ]}"#;
    const PLUGINS: &str = r#"{"total_count":1,"items":[
        {"full_name":"x/both","description":null,"html_url":"https://github.com/x/both","stargazers_count":9}
    ]}"#;

    #[test]
    fn merges_and_sorts() {
        let hits = merge(vec![
            ("theme", parse(THEMES).unwrap()),
            ("plugin", parse(PLUGINS).unwrap()),
        ]);
        assert_eq!(hits.len(), 2);
        assert_eq!(hits[0].repo.full_name, "x/both");
        assert_eq!(hits[0].kinds, ["theme", "plugin"]);
        assert_eq!(hits[1].kinds, ["theme"]);

        let json: serde_json::Value = serde_json::from_str(&to_json(&hits).unwrap()).unwrap();
        assert_eq!(
            json[0],
            serde_json::json!({
                "kinds": ["theme", "plugin"],
                "repo": "x/both",
                "description": null,
                "url": "https://github.com/x/both",
                "stars": 9,
            })
        );
        assert_eq!(json[1]["description"], "Nord");
        assert_eq!(to_json(&[]).unwrap(), "[]");
    }

    #[test]
    fn status_mapping() {
        assert!(check_status(200, None).is_ok());
        let limit = check_status(403, Some("0")).unwrap_err().to_string();
        assert!(limit.contains("GITHUB_TOKEN"), "{limit}");
        assert!(
            check_status(429, Some("0"))
                .unwrap_err()
                .to_string()
                .contains("GITHUB_TOKEN")
        );
        assert!(
            check_status(403, Some("12"))
                .unwrap_err()
                .to_string()
                .contains("HTTP 403")
        );
        assert!(parse("{\"message\":\"x\"}").is_err());
    }
}
