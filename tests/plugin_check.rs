use std::path::Path;

use assert_cmd::Command;

fn write(dir: &Path, files: &[(&str, &str)]) {
    for (name, content) in files {
        std::fs::write(dir.join(name), content).unwrap();
    }
}

fn check(dir: &Path) -> (bool, String) {
    let out = Command::cargo_bin("themectl")
        .unwrap()
        .args(["plugin", "check"])
        .arg(dir)
        .output()
        .unwrap();
    let text =
        String::from_utf8_lossy(&out.stdout).to_string() + &String::from_utf8_lossy(&out.stderr);
    (
        out.status.success(),
        text.replace(&dir.display().to_string(), "<dir>"),
    )
}

const MANIFEST: &str = "name = \"ghostty\"\napi = 1\ndescription = \"Ghostty terminal\"\n";

#[test]
fn valid_plugin() {
    let dir = tempfile::tempdir().unwrap();
    write(
        dir.path(),
        &[
            ("plugin.toml", MANIFEST),
            ("index.js", "export function apply() {}"),
        ],
    );
    let (ok, out) = check(dir.path());
    assert!(ok);
    insta::assert_snapshot!(out);
}

#[test]
fn several_problems() {
    let dir = tempfile::tempdir().unwrap();
    write(
        dir.path(),
        &[
            ("plugin.toml", &MANIFEST.replace("ghostty", "Ghostty_Theme")),
            (
                "index.js",
                "export function check() {}\nexport const reset = 1;",
            ),
            ("theme.schema.json", "{ nope"),
        ],
    );
    let (ok, out) = check(dir.path());
    assert!(!ok);
    insta::assert_snapshot!(out);
}

#[test]
fn load_error_and_missing_manifest() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), &[("index.js", "export function apply( {")]);
    let (ok, out) = check(dir.path());
    assert!(!ok);
    insta::assert_snapshot!(out);
}

#[test]
fn no_side_effects() {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("written.txt");
    let js = format!(
        "import {{ fs }} from 'themectl';\nexport function apply() {{ fs.write({:?}, 'x'); }}",
        target.to_string_lossy()
    );
    write(dir.path(), &[("plugin.toml", MANIFEST), ("index.js", &js)]);
    let (ok, _) = check(dir.path());
    assert!(ok);
    assert!(!target.exists());
}

#[test]
fn not_a_directory() {
    let dir = tempfile::tempdir().unwrap();
    let (ok, out) = check(&dir.path().join("missing"));
    assert!(!ok);
    assert!(out.contains("not a directory"), "{out}");
}

#[test]
fn documented_example_is_valid() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/example-plugin");
    let (ok, out) = check(&dir);
    assert!(ok, "{out}");
}
