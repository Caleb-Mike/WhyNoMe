//! Query input state: releases retain the last chord so results stay readable.
use std::collections::BTreeSet;

#[derive(Default)]
pub struct KeyCapture {
    held: BTreeSet<String>,
    pub chord: BTreeSet<String>,
}
impl KeyCapture {
    pub fn modifiers(&mut self, modifiers: BTreeSet<String>) {
        if !modifiers.is_subset(&self.held) {
            self.chord = modifiers.clone();
        }
        self.held = modifiers;
    }
    pub fn press(&mut self, modifiers: BTreeSet<String>, key: String) {
        self.held = modifiers.clone();
        self.chord = modifiers;
        self.chord.insert(key);
    }
    pub fn label(&self) -> String {
        ["Ctrl", "Alt", "Shift", "Super"]
            .into_iter()
            .filter(|key| self.chord.contains(*key))
            .map(str::to_owned)
            .chain(
                self.chord
                    .iter()
                    .filter(|key| !matches!(key.as_str(), "Ctrl" | "Alt" | "Shift" | "Super"))
                    .cloned(),
            )
            .collect::<Vec<_>>()
            .join(" + ")
    }
}

#[cfg(feature = "gui")]
pub fn modifiers(m: gpui::Modifiers) -> BTreeSet<String> {
    [
        (m.control, "Ctrl"),
        (m.alt, "Alt"),
        (m.shift, "Shift"),
        (m.platform, "Super"),
    ]
    .into_iter()
    .filter(|(pressed, _)| *pressed)
    .map(|(_, key)| key.to_owned())
    .collect()
}

#[cfg(feature = "gui")]
pub fn key_name(key: &str) -> Option<String> {
    let key = match key {
        "enter" | "return" => "Enter",
        "escape" => "Escape",
        "tab" | "iso_left_tab" => "Tab",
        "space" | " " => "Space",
        "backspace" => "Backspace",
        "delete" => "Delete",
        "insert" => "Insert",
        "home" => "Home",
        "end" => "End",
        "pageup" | "page_up" => "PageUp",
        "pagedown" | "page_down" => "PageDown",
        "left" => "Left",
        "right" => "Right",
        "up" => "Up",
        "down" => "Down",
        "+" | "plus" => "Plus",
        "-" | "minus" => "Minus",
        "=" | "equal" => "Equal",
        "," | "comma" => "Comma",
        "." | "period" => "Period",
        "/" | "slash" => "Slash",
        "\\" | "backslash" => "Backslash",
        ";" | "semicolon" => "Semicolon",
        "'" | "apostrophe" => "Apostrophe",
        "`" | "grave" => "Grave",
        "[" | "bracketleft" => "BracketLeft",
        "]" | "bracketright" => "BracketRight",
        "?" | "question" => "Question",
        "$" => "Dollar",
        "(" => "ParenLeft",
        ")" => "ParenRight",
        "{" => "BraceLeft",
        "}" => "BraceRight",
        "\"" => "DoubleQuote",
        "@" => "At",
        "!" => "Exclamation",
        ":" => "Colon",
        "<" => "Less",
        ">" => "Greater",
        "%" => "Percent",
        "&" => "Ampersand",
        "*" => "Asterisk",
        "^" => "Caret",
        "_" => "Underscore",
        "|" => "Pipe",
        "~" => "Tilde",
        "#" => "Hash",
        "printscreen" | "print" => "Print",
        "menu" => "Menu",
        other => other,
    };
    let candidate = if key.chars().count() == 1 || key.starts_with('f') {
        key.to_uppercase()
    } else {
        key.to_owned()
    };
    crate::catalog::chord(&candidate, false)
        .ok()
        .map(|_| candidate)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn keys(s: &[&str]) -> BTreeSet<String> {
        s.iter().map(|s| (*s).into()).collect()
    }
    #[test]
    fn records_incrementally_retains_release_and_replaces_next_chord() {
        let mut c = KeyCapture::default();
        c.modifiers(keys(&["Ctrl"]));
        assert_eq!(c.label(), "Ctrl");
        c.modifiers(keys(&["Ctrl", "Shift"]));
        assert_eq!(c.label(), "Ctrl + Shift");
        c.press(keys(&["Ctrl", "Shift"]), "T".into());
        c.modifiers(keys(&["Shift"]));
        c.modifiers(keys(&[]));
        assert_eq!(c.label(), "Ctrl + Shift + T");
        c.modifiers(keys(&["Alt"]));
        assert_eq!(c.label(), "Alt");
        c.press(keys(&[]), "G".into());
        assert_eq!(c.label(), "G");
    }
    #[cfg(feature = "gui")]
    #[test]
    fn maps_gpui_keys_to_catalog_without_treating_unknowns_as_text() {
        for (key, expected) in [
            ("t", "T"),
            ("f12", "F12"),
            ("tab", "Tab"),
            ("/", "Slash"),
            ("backspace", "Backspace"),
            ("space", "Space"),
            ("left", "Left"),
        ] {
            assert_eq!(key_name(key).as_deref(), Some(expected));
        }
        assert!(key_name("Unidentified").is_none());
    }
}
