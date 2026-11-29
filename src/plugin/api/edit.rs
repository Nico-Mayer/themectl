use anyhow::{Context, bail};
use jsonc_parser::cst::{CstInputValue, CstObject, CstRootNode};
use serde_json::{Map, Value};
use toml_edit::{DocumentMut, Item, Table, TableLike};

/// Key that `edit.replace(obj)` wraps a value in.
pub const REPLACE_KEY: &str = "__themectl_replace__";

enum Change<'a> {
    Delete,
    Merge(&'a Map<String, Value>),
    Replace(&'a Value),
    Set(&'a Value),
}

fn change(value: &Value) -> Change<'_> {
    match value {
        Value::Null => Change::Delete,
        Value::Object(map) if map.len() == 1 && map.contains_key(REPLACE_KEY) => {
            Change::Replace(&map[REPLACE_KEY])
        }
        Value::Object(map) => Change::Merge(map),
        other => Change::Set(other),
    }
}

/// Applies `changes` to TOML `text`, keeping comments and formatting.
pub fn edit_toml(text: &str, changes: &Map<String, Value>) -> anyhow::Result<String> {
    let mut doc: DocumentMut = text.parse().context("invalid TOML")?;
    merge_toml(doc.as_table_mut(), changes)?;
    Ok(keep_line_endings(text, doc.to_string()))
}

fn merge_toml(table: &mut dyn TableLike, changes: &Map<String, Value>) -> anyhow::Result<()> {
    for (key, value) in changes {
        match change(value) {
            Change::Delete => delete_toml(table, key),
            Change::Merge(map) => {
                let is_table = table.get(key).is_some_and(|i| i.is_table_like());
                if !is_table {
                    table.insert(key, Item::Table(Table::new()));
                }
                let inner = table
                    .get_mut(key)
                    .and_then(|i| i.as_table_like_mut())
                    .expect("table was just ensured");
                merge_toml(inner, map)?;
            }
            Change::Replace(v) | Change::Set(v) => {
                let mut item = toml_item(v)?;
                let existing = table.get_mut(key);
                if let Some(Item::Value(old)) = existing {
                    if let Item::Table(t) = item {
                        item = Item::Value(toml_edit::Value::InlineTable(t.into_inline_table()));
                    }
                    if let Item::Value(mut new) = item {
                        *new.decor_mut() = old.decor().clone();
                        *old = new;
                        continue;
                    }
                }
                if let Some(Item::Table(old)) = table.get_mut(key)
                    && let Item::Table(new) = &mut item
                {
                    *new.decor_mut() = old.decor().clone();
                }
                table.insert(key, item);
            }
        }
    }
    Ok(())
}

/// Removes `key` but moves the comment lines above it to the next entry.
fn delete_toml(table: &mut dyn TableLike, key: &str) {
    let next = table
        .iter()
        .map(|(k, _)| k.to_string())
        .skip_while(|k| k != key)
        .nth(1);
    let comment = table
        .key(key)
        .and_then(|k| k.leaf_decor().prefix())
        .and_then(|p| p.as_str())
        .filter(|p| p.contains('#'))
        .map(str::to_owned);
    if table.remove(key).is_none() {
        return;
    }
    let (Some(comment), Some(next)) = (comment, next) else {
        return;
    };
    if let Some(Item::Table(t)) = table.get_mut(&next) {
        prepend(t.decor_mut(), &comment);
    } else if let Some(mut k) = table.key_mut(&next) {
        prepend(k.leaf_decor_mut(), &comment);
    }
}

fn prepend(decor: &mut toml_edit::Decor, comment: &str) {
    let old = decor
        .prefix()
        .and_then(|p| p.as_str())
        .unwrap_or("")
        .to_owned();
    decor.set_prefix(format!("{comment}{old}"));
}

fn toml_item(value: &Value) -> anyhow::Result<Item> {
    Ok(match value {
        Value::Object(map) => {
            let mut t = Table::new();
            for (k, v) in map {
                t.insert(k, toml_item(v)?);
            }
            Item::Table(t)
        }
        other => Item::Value(toml_value(other)?),
    })
}

fn toml_value(value: &Value) -> anyhow::Result<toml_edit::Value> {
    Ok(match value {
        Value::Null => bail!("TOML has no null inside arrays or values"),
        Value::Bool(b) => (*b).into(),
        Value::Number(n) => match n.as_i64() {
            Some(i) => i.into(),
            None => n.as_f64().unwrap_or_default().into(),
        },
        Value::String(s) => s.as_str().into(),
        Value::Array(items) => {
            let mut arr = toml_edit::Array::new();
            for item in items {
                arr.push(toml_value(item)?);
            }
            arr.into()
        }
        Value::Object(map) => {
            let mut t = toml_edit::InlineTable::new();
            for (k, v) in map {
                t.insert(k, toml_value(v)?);
            }
            t.into()
        }
    })
}

/// Applies `changes` to JSONC `text`, keeping comments and formatting.
pub fn edit_jsonc(text: &str, changes: &Map<String, Value>) -> anyhow::Result<String> {
    let source = if text.trim().is_empty() { "{}" } else { text };
    let root = CstRootNode::parse(source, &Default::default())
        .map_err(|e| anyhow::anyhow!("invalid JSON: {e}"))?;
    let Some(obj) = root.object_value_or_create() else {
        bail!("the top level is not a JSON object");
    };
    merge_jsonc(&obj, changes);
    Ok(keep_line_endings(text, root.to_string()))
}

fn merge_jsonc(obj: &CstObject, changes: &Map<String, Value>) {
    for (key, value) in changes {
        match change(value) {
            Change::Delete => {
                if let Some(prop) = obj.get(key) {
                    prop.remove();
                }
            }
            Change::Merge(map) => merge_jsonc(&obj.object_value_or_set(key), map),
            Change::Replace(v) | Change::Set(v) => match obj.get(key) {
                Some(prop) => prop.set_value(cst_value(v)),
                None => {
                    obj.append(key, cst_value(v));
                }
            },
        }
    }
}

fn cst_value(value: &Value) -> CstInputValue {
    match value {
        Value::Null => CstInputValue::Null,
        Value::Bool(b) => CstInputValue::Bool(*b),
        Value::Number(n) => CstInputValue::Number(n.to_string()),
        Value::String(s) => CstInputValue::String(s.clone()),
        Value::Array(items) => CstInputValue::Array(items.iter().map(cst_value).collect()),
        Value::Object(map) => {
            CstInputValue::Object(map.iter().map(|(k, v)| (k.clone(), cst_value(v))).collect())
        }
    }
}

/// Both editors insert `\n`; files that used CRLF get CRLF everywhere.
fn keep_line_endings(original: &str, edited: String) -> String {
    if !original.contains("\r\n") {
        return edited;
    }
    edited.replace("\r\n", "\n").replace('\n', "\r\n")
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn obj(v: Value) -> Map<String, Value> {
        v.as_object().unwrap().clone()
    }

    fn replace(v: Value) -> Value {
        json!({ REPLACE_KEY: v })
    }

    const TOML: &str = "# my config\nfont = \"Iosevka\" # keep\n\n[colors]\n# accents\nprimary = \"#000\"\nsecondary = \"#111\"\n";

    #[test]
    fn toml_nested_merge_keeps_comments() {
        let out = edit_toml(
            TOML,
            &obj(json!({ "colors": { "primary": "#fff" }, "theme": "themectl" })),
        )
        .unwrap();
        insta::assert_snapshot!(out);
    }

    #[test]
    fn toml_replace_and_delete() {
        let out = edit_toml(
            TOML,
            &obj(json!({ "colors": replace(json!({ "a": 1 })), "font": null })),
        )
        .unwrap();
        insta::assert_snapshot!(out);
    }

    #[test]
    fn toml_delete_keeps_comment_above() {
        let text = "# my settings
theme = \"themectl\"
font = \"Iosevka\"
";
        let out = edit_toml(text, &obj(json!({ "theme": null }))).unwrap();
        assert_eq!(
            out,
            "# my settings
font = \"Iosevka\"
"
        );
        let text = "# header
theme = \"x\"

[colors]
a = 1
";
        let out = edit_toml(text, &obj(json!({ "theme": null }))).unwrap();
        assert!(
            out.starts_with(
                "# header
"
            ),
            "{out}"
        );
    }

    #[test]
    fn toml_parse_error() {
        assert!(edit_toml("a = ", &obj(json!({ "b": 1 }))).is_err());
    }

    const JSONC: &str = "{\n  // editor\n  \"editor.fontSize\": 14,\n  \"workbench.colorCustomizations\": {\n    \"old.key\": \"#123456\", // previous theme\n  },\n}\n";

    #[test]
    fn jsonc_set_keeps_comments() {
        let out = edit_jsonc(JSONC, &obj(json!({ "workbench.colorTheme": "themectl" }))).unwrap();
        insta::assert_snapshot!(out);
    }

    #[test]
    fn jsonc_replace_drops_old_keys() {
        let changes = obj(json!({ "workbench.colorCustomizations": replace(json!({ "a": 1 })) }));
        let out = edit_jsonc(JSONC, &changes).unwrap();
        assert!(!out.contains("old.key"));
        insta::assert_snapshot!(out);
    }

    #[test]
    fn jsonc_merge_and_delete() {
        let changes = obj(json!({
            "workbench.colorCustomizations": { "new.key": "#fff" },
            "editor.fontSize": null,
        }));
        let out = edit_jsonc(JSONC, &changes).unwrap();
        assert!(out.contains("old.key") && out.contains("new.key") && !out.contains("fontSize"));
        assert!(out.contains("// editor"));
    }

    #[test]
    fn jsonc_empty_file() {
        let out = edit_jsonc("", &obj(json!({ "a": 1 }))).unwrap();
        assert_eq!(
            serde_json::from_str::<Value>(&out).unwrap(),
            json!({ "a": 1 })
        );
    }

    #[test]
    fn jsonc_parse_error() {
        assert!(edit_jsonc("{ \"a\": ", &obj(json!({ "b": 1 }))).is_err());
    }

    #[test]
    fn crlf_is_kept() {
        let crlf = JSONC.replace('\n', "\r\n");
        let out = edit_jsonc(&crlf, &obj(json!({ "x": { "y": 1 } }))).unwrap();
        assert!(!out.replace("\r\n", "").contains('\n'), "{out:?}");
        let crlf = TOML.replace('\n', "\r\n");
        let out = edit_toml(&crlf, &obj(json!({ "x": { "y": 1 } }))).unwrap();
        assert!(!out.replace("\r\n", "").contains('\n'), "{out:?}");
    }
}
