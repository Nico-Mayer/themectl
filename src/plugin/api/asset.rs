use std::path::{Component, Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, bail};
use sha2::{Digest, Sha256};

/// Where a relative `src` is looked up.
pub enum Base<'a> {
    Plugin(&'a Path),
    /// Variant folder first, then family folder, of theme `id`.
    Theme {
        dirs: &'a [PathBuf],
        id: &'a str,
    },
}

/// Resolves `src` to a local file: a relative path inside `base`, or an
/// `https://` URL downloaded once into `cache_dir`.
pub fn asset(
    src: &str,
    base: Base,
    cache_dir: &Path,
    timeout: Duration,
) -> anyhow::Result<PathBuf> {
    if src.starts_with("https://") {
        return download_cached(src, cache_dir, timeout);
    }
    if src.contains("://") {
        bail!("asset \"{src}\" must be a relative path or an https:// URL");
    }
    let (dirs, place) = match base {
        Base::Plugin(dir) => (vec![dir.to_path_buf()], "the plugin directory".to_string()),
        Base::Theme { dirs, id } => (dirs.to_vec(), format!("theme {id}")),
    };
    stays_inside(src, &place)?;
    dirs.iter()
        .map(|d| d.join(src))
        .find(|p| p.is_file())
        .with_context(|| format!("asset \"{src}\" not found in {place}"))
}

fn stays_inside(src: &str, place: &str) -> anyhow::Result<()> {
    let mut depth = 0i32;
    for part in Path::new(src).components() {
        match part {
            Component::Normal(_) => depth += 1,
            Component::CurDir => {}
            Component::ParentDir => depth -= 1,
            Component::RootDir | Component::Prefix(_) => depth = -1,
        }
        if depth < 0 {
            bail!("asset \"{src}\" is outside {place}");
        }
    }
    Ok(())
}

pub fn download_cached(url: &str, cache_dir: &Path, timeout: Duration) -> anyhow::Result<PathBuf> {
    let target = cache_dir.join(cache_name(url));
    if target.is_file() {
        return Ok(target);
    }
    std::fs::create_dir_all(cache_dir)
        .with_context(|| format!("cannot create {}", cache_dir.display()))?;

    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(timeout))
        .build()
        .into();
    let response = agent.get(url).call().map_err(|e| match e {
        ureq::Error::StatusCode(code) => anyhow::anyhow!("download {url} failed: HTTP {code}"),
        other => anyhow::anyhow!("download {url} failed: {other}"),
    })?;

    let tmp = super::fs::temp_path(&target);
    let result = (|| -> anyhow::Result<()> {
        let mut file = std::fs::File::create(&tmp)?;
        std::io::copy(&mut response.into_body().into_reader(), &mut file)?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(&tmp, &target)?;
        Ok(())
    })();
    if let Err(e) = result {
        let _ = std::fs::remove_file(&tmp);
        return Err(e.context(format!("download {url} failed")));
    }
    Ok(target)
}

fn cache_name(url: &str) -> String {
    let hash: String = Sha256::digest(url.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let path = url.split(['?', '#']).next().unwrap_or_default();
    let ext = path
        .rsplit_once('/')
        .and_then(|(_, file)| file.rsplit_once('.'))
        .map(|(_, ext)| ext)
        .filter(|ext| {
            !ext.is_empty() && ext.len() <= 8 && ext.chars().all(|c| c.is_ascii_alphanumeric())
        });
    match ext {
        Some(ext) => format!("{hash}.{ext}"),
        None => hash,
    }
}

#[cfg(test)]
mod tests {
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    /// Serves `/ok.png` with 200 and everything else with 404; counts requests.
    fn server() -> (String, Arc<AtomicUsize>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let hits = Arc::new(AtomicUsize::new(0));
        let counter = hits.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { continue };
                counter.fetch_add(1, Ordering::SeqCst);
                let mut line = String::new();
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                reader.read_line(&mut line).unwrap();
                while reader.read_line(&mut String::new()).unwrap_or(0) > 2 {}
                let reply = if line.contains("/ok.png") {
                    "HTTP/1.1 200 OK\r\nContent-Length: 5\r\nConnection: close\r\n\r\nimage"
                } else {
                    "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                };
                let _ = stream.write_all(reply.as_bytes());
            }
        });
        (base, hits)
    }

    const T: Duration = Duration::from_secs(5);

    #[test]
    fn download_is_cached() {
        let (base, hits) = server();
        let cache = tempfile::tempdir().unwrap();
        let url = format!("{base}/ok.png");
        let first = download_cached(&url, cache.path(), T).unwrap();
        let second = download_cached(&url, cache.path(), T).unwrap();
        assert_eq!(first, second);
        assert_eq!(std::fs::read(&first).unwrap(), b"image");
        assert_eq!(first.extension().unwrap(), "png");
        assert_eq!(hits.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn failed_download_leaves_no_cache_entry() {
        let (base, _) = server();
        let cache = tempfile::tempdir().unwrap();
        let url = format!("{base}/missing.png");
        let err = download_cached(&url, cache.path(), T)
            .unwrap_err()
            .to_string();
        assert!(err.contains(&url) && err.contains("404"), "{err}");
        assert_eq!(std::fs::read_dir(cache.path()).unwrap().count(), 0);
    }

    fn plugin(dir: &Path) -> Base<'_> {
        Base::Plugin(dir)
    }

    #[test]
    fn only_https_urls() {
        let dir = tempfile::tempdir().unwrap();
        assert!(
            asset(
                "http://example.com/x.png",
                plugin(dir.path()),
                dir.path(),
                T
            )
            .is_err()
        );
    }

    #[test]
    fn theme_files_variant_first() {
        let fam = tempfile::tempdir().unwrap();
        let variant = fam.path().join("latte");
        std::fs::create_dir_all(&variant).unwrap();
        std::fs::write(fam.path().join("nvim.lua"), "family").unwrap();
        std::fs::write(fam.path().join("eza.yml"), "family").unwrap();
        std::fs::write(variant.join("nvim.lua"), "variant").unwrap();
        let dirs = [variant.clone(), fam.path().to_path_buf()];
        let found = asset(
            "nvim.lua",
            Base::Theme {
                dirs: &dirs,
                id: "catppuccin/latte",
            },
            fam.path(),
            T,
        )
        .unwrap();
        assert_eq!(found, variant.join("nvim.lua"));
        let found = asset(
            "eza.yml",
            Base::Theme {
                dirs: &dirs,
                id: "catppuccin/latte",
            },
            fam.path(),
            T,
        )
        .unwrap();
        assert_eq!(found, fam.path().join("eza.yml"));
        let err = asset(
            "x.toml",
            Base::Theme {
                dirs: &dirs,
                id: "catppuccin/latte",
            },
            fam.path(),
            T,
        )
        .unwrap_err()
        .to_string();
        assert!(
            err.contains("x.toml") && err.contains("theme catppuccin/latte"),
            "{err}"
        );
        assert!(
            asset(
                "../../x",
                Base::Theme {
                    dirs: &dirs,
                    id: "catppuccin/latte"
                },
                fam.path(),
                T
            )
            .is_err()
        );
    }

    #[test]
    fn relative_paths_stay_inside() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("img")).unwrap();
        std::fs::write(dir.path().join("img/bg.png"), "x").unwrap();
        assert_eq!(
            asset("./img/bg.png", plugin(dir.path()), dir.path(), T).unwrap(),
            dir.path().join("./img/bg.png")
        );
        let err = asset("../other/x.png", plugin(dir.path()), dir.path(), T).unwrap_err();
        assert!(err.to_string().contains("../other/x.png"));
        assert!(asset("img/../../x", plugin(dir.path()), dir.path(), T).is_err());
    }
}
