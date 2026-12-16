use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Shortcut {
    pub id: String,
    pub scope: String,
    pub keys: Vec<String>,
    pub action: String,
    pub source: String,
    #[serde(default = "enabled")]
    pub enabled: bool,
}
fn enabled() -> bool {
    true
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Document {
    schema_version: u32,
    shortcuts: Vec<Shortcut>,
}

#[derive(Default)]
pub struct Catalog {
    entries: BTreeMap<String, Shortcut>,
}

const NAMED_KEYS: &[&str] = &[
    "Enter",
    "Escape",
    "Tab",
    "Space",
    "Backspace",
    "Delete",
    "Insert",
    "Home",
    "End",
    "PageUp",
    "PageDown",
    "Left",
    "Right",
    "Up",
    "Down",
    "Plus",
    "Minus",
    "Equal",
    "Comma",
    "Period",
    "Slash",
    "Backslash",
    "Semicolon",
    "Apostrophe",
    "Grave",
    "BracketLeft",
    "BracketRight",
    "Print",
    "Menu",
    "KpAdd",
    "KpSubtract",
    "Question",
    "Dollar",
    "ParenLeft",
    "ParenRight",
    "BraceLeft",
    "BraceRight",
    "DoubleQuote",
    "At",
    "Exclamation",
    "Colon",
    "Less",
    "Greater",
    "Percent",
    "Ampersand",
    "Asterisk",
    "Caret",
    "Underscore",
    "Pipe",
    "Tilde",
    "Hash",
    "XF86AudioRaiseVolume",
    "XF86AudioLowerVolume",
    "XF86AudioMute",
    "XF86AudioMicMute",
    "XF86AudioPlay",
    "XF86AudioStop",
    "XF86AudioPrev",
    "XF86AudioNext",
    "XF86MonBrightnessUp",
    "XF86MonBrightnessDown",
    "XF86KbdBrightnessUp",
    "XF86KbdBrightnessDown",
    "WheelScrollUp",
    "WheelScrollDown",
    "WheelScrollLeft",
    "WheelScrollRight",
    "TouchpadScrollUp",
    "TouchpadScrollDown",
    "TouchpadScrollLeft",
    "TouchpadScrollRight",
];

pub fn chord(value: &str, modifiers_only: bool) -> Result<BTreeSet<String>> {
    let mut result = BTreeSet::new();
    let mut key_count = 0;
    for part in value.split('+') {
        let token = part.trim();
        ensure!(!token.is_empty(), "empty key in {value:?}");
        let modifier = matches!(token, "Ctrl" | "Shift" | "Alt" | "Super");
        if !modifier {
            ensure!(
                !modifiers_only,
                "prefix must contain only Ctrl/Shift/Alt/Super"
            );
            ensure!(
                token.chars().count() == 1 && token.chars().all(|c| c.is_ascii_alphanumeric())
                    || NAMED_KEYS.contains(&token)
                    || token
                        .strip_prefix('F')
                        .and_then(|s| s.parse::<u8>().ok())
                        .is_some_and(|n| (1..=24).contains(&n)),
                "unsupported key {token:?}"
            );
            ensure!(
                token.chars().count() != 1 || !token.chars().any(|c| c.is_ascii_lowercase()),
                "use uppercase key names: {token}"
            );
            key_count += 1;
        }
        ensure!(result.insert(token.to_owned()), "duplicate key {token}");
    }
    ensure!(
        modifiers_only || key_count == 1,
        "a stroke requires exactly one non-modifier key"
    );
    Ok(result)
}

impl Catalog {
    pub fn load(dir: &Path) -> Result<Self> {
        let mut catalog = Self::default();
        for (name, body) in [
            ("kitty.toml", include_str!("../assets/shortcuts/kitty.toml")),
            (
                "desktop.toml",
                include_str!("../assets/shortcuts/desktop.toml"),
            ),
        ] {
            catalog.merge(body, name)?;
        }
        if dir.exists() {
            ensure!(dir.is_dir(), "{} is not a directory", dir.display());
            let mut paths = fs::read_dir(dir)?
                .map(|p| p.map(|p| p.path()))
                .collect::<std::io::Result<Vec<_>>>()?;
            paths.sort();
            let mut user_ids = BTreeSet::new();
            for path in paths
                .into_iter()
                .filter(|p| p.extension().is_some_and(|x| x == "toml"))
            {
                let entries = parse(&fs::read_to_string(&path)?, &path.display().to_string())?;
                for entry in entries {
                    ensure!(
                        user_ids.insert(entry.id.clone()),
                        "duplicate user id {} in {}",
                        entry.id,
                        path.display()
                    );
                    catalog.entries.insert(entry.id.clone(), entry);
                }
            }
        }
        Ok(catalog)
    }
    fn merge(&mut self, body: &str, name: &str) -> Result<()> {
        for entry in parse(body, name)? {
            ensure!(
                !self.entries.contains_key(&entry.id),
                "duplicate built-in id {}",
                entry.id
            );
            self.entries.insert(entry.id.clone(), entry);
        }
        Ok(())
    }
    pub fn select(&self, scopes: &[String], prefix: &BTreeSet<String>) -> Vec<Shortcut> {
        self.entries
            .values()
            .filter(|s| {
                s.enabled
                    && (s.scope == "desktop" || scopes.contains(&s.scope))
                    && chord(&s.keys[0], false).is_ok_and(|keys| prefix.is_subset(&keys))
            })
            .cloned()
            .collect()
    }
    #[cfg(any(windows, feature = "gui"))]
    pub fn all(&self) -> Vec<Shortcut> {
        self.entries
            .values()
            .filter(|s| s.enabled)
            .cloned()
            .collect()
    }
    pub fn len(&self) -> usize {
        self.entries.len()
    }
}

fn parse(body: &str, name: &str) -> Result<Vec<Shortcut>> {
    let doc: Document =
        toml::from_str(body).with_context(|| format!("invalid shortcut document: {name}"))?;
    ensure!(
        doc.schema_version == 1,
        "{name}: unsupported schema_version {}",
        doc.schema_version
    );
    let mut ids = BTreeSet::new();
    for s in &doc.shortcuts {
        ensure!(
            !s.id.is_empty()
                && s.id
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || ".-_".contains(c)),
            "{name}: invalid id {}",
            s.id
        );
        ensure!(ids.insert(&s.id), "{name}: duplicate id {}", s.id);
        ensure!(
            s.scope == "desktop"
                || ["app:", "tool:"].iter().any(|p| s
                    .scope
                    .strip_prefix(p)
                    .is_some_and(|v| !v.is_empty() && !v.chars().any(char::is_whitespace))),
            "{name}: invalid scope {}",
            s.scope
        );
        ensure!(
            !s.action.trim().is_empty() && !s.source.trim().is_empty(),
            "{name}: action/source must not be empty"
        );
        if s.keys.is_empty() {
            bail!("{name}: {} requires at least one stroke", s.id);
        }
        for key in &s.keys {
            chord(key, false).with_context(|| format!("{name}: {}", s.id))?;
        }
    }
    Ok(doc.shortcuts)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn structured_chords() {
        for valid in [
            "Enter",
            "Ctrl+Space",
            "Super+Equal",
            "Print",
            "XF86AudioMute",
            "Super+WheelScrollDown",
            "Ctrl+Shift+KpAdd",
        ] {
            assert!(chord(valid, false).is_ok(), "{valid}");
        }
        assert_eq!(
            chord("Shift+Ctrl+C", false).unwrap(),
            chord("Ctrl+Shift+C", false).unwrap()
        );
        for invalid in ["Ctrl+", "Ctrl+Ctrl+C", "Ctrl+c", "Ctrl+Shift", "Ctrl+A+B"] {
            assert!(chord(invalid, false).is_err(), "{invalid}");
        }
    }
    #[test]
    fn overrides_and_filters() {
        let mut c = Catalog::load(Path::new("/nonexistent-whynome-test")).unwrap();
        assert_eq!(
            c.select(&["app:kitty".into()], &chord("Ctrl+Shift", true).unwrap())
                .len(),
            3
        );
        c.merge("schema_version=1\n[[shortcuts]]\nid='custom.copy'\nscope='app:kitty'\nkeys=['Ctrl+Shift+C']\naction='custom'\nsource='test'", "test").unwrap();
        let mut s = c.entries["kitty.copy"].clone();
        s.enabled = false;
        c.entries.insert(s.id.clone(), s);
        assert!(
            !c.select(&["app:kitty".into()], &BTreeSet::new())
                .iter()
                .any(|s| s.id == "kitty.copy")
        );
        assert!(
            c.select(&["app:other".into()], &BTreeSet::new())
                .iter()
                .all(|s| s.scope == "desktop")
        );
    }
}
