use crate::{catalog::Shortcut, presentation::display_row};

fn canonical(token: &str) -> String {
    match token.to_lowercase().as_str() {
        "control" | "⌃" => "ctrl".into(),
        "meta" | "win" | "⌘" => "super".into(),
        "option" | "⌥" => "alt".into(),
        "⇧" => "shift".into(),
        "esc" => "escape".into(),
        "return" => "enter".into(),
        other => other.to_owned(),
    }
}

pub fn matches(shortcut: &Shortcut, query: &str) -> bool {
    let row = display_row(shortcut.clone());
    let text = format!(
        "{} {} {} {}",
        row.action, row.target, shortcut.action, shortcut.scope
    )
    .to_lowercase();
    let strokes: Vec<Vec<String>> = shortcut
        .keys
        .iter()
        .map(|key| key.split('+').map(canonical).collect())
        .collect();
    // Whitespace around '+' is cosmetic; other spaces separate AND terms.
    let mut normalized = query.trim().to_lowercase();
    while normalized.contains(" +") || normalized.contains("+ ") {
        normalized = normalized.replace(" +", "+").replace("+ ", "+");
    }
    normalized.split_whitespace().all(|term| {
        let keys: Vec<_> = term.split('+').map(canonical).collect();
        if term.contains('+') {
            !keys.iter().any(String::is_empty)
                && strokes.iter().any(|stroke| {
                    keys.iter().all(|key| stroke.contains(key))
                        && (keys
                            .iter()
                            .all(|key| matches!(key.as_str(), "ctrl" | "alt" | "shift" | "super"))
                            || keys.len() == stroke.len())
                })
        } else {
            text.contains(term)
                || strokes
                    .iter()
                    .any(|stroke| stroke.contains(&canonical(term)))
        }
    })
}

#[cfg(any(feature = "gui", test))]
pub fn matches_keys(shortcut: &Shortcut, keys: &std::collections::BTreeSet<String>) -> bool {
    keys.is_empty()
        || shortcut.keys.iter().any(|stroke| {
            crate::catalog::chord(stroke, false).is_ok_and(|stroke| keys.is_subset(&stroke))
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn entry() -> Shortcut {
        Shortcut {
            id: "kitty.tab".into(),
            scope: "app:kitty".into(),
            keys: vec!["Ctrl+Shift+T".into()],
            action: "新建标签页（new_tab）".into(),
            source: "test".into(),
            enabled: true,
        }
    }
    #[test]
    fn searches_apps_actions_and_chords_in_both_directions() {
        let entry = entry();
        for query in [
            "",
            "kitty 新建标签页",
            "KITTY 标签",
            "new_tab",
            "Ctrl+Shift+T",
            "t + control + SHIFT",
            "kitty Ctrl+Shift",
            "ctrl shift t",
        ] {
            assert!(matches(&entry, query), "{query}");
        }
        for query in ["vim 标签", "Ctrl+T", "Alt+T", "Ctrl++T", "Ctrl+Shift+Tab"] {
            assert!(!matches(&entry, query), "{query}");
        }
    }
    #[test]
    fn recorded_keys_match_related_combinations_without_text_false_positives() {
        let entry = entry();
        for keys in [
            vec!["Ctrl"],
            vec!["Ctrl", "Shift"],
            vec!["T"],
            vec!["Ctrl", "T"],
            vec!["Ctrl", "Shift", "T"],
        ] {
            assert!(matches_keys(
                &entry,
                &keys.into_iter().map(str::to_owned).collect()
            ));
        }
        for keys in [vec!["Alt"], vec!["C"], vec!["Tab"]] {
            assert!(!matches_keys(
                &entry,
                &keys.into_iter().map(str::to_owned).collect()
            ));
        }
    }
    #[test]
    fn searches_sequence_strokes_and_mode_targets() {
        let mut e = entry();
        e.scope = "tool:vim".into();
        e.keys = vec!["G".into(), "G".into()];
        e.action = "[普通模式] 回到首行".into();
        assert!(matches(&e, "vim 普通模式 G"));
        e.scope = "desktop".into();
        e.id = "local.dms.test".into();
        assert!(matches(&e, "DMS"));
        assert!(!matches(&e, "niri"));
    }
}
