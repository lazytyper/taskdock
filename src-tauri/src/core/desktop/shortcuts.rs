//! Konfigurierbare Tastenkürzel: Aktionen, Standardbelegung, Parsen/Normalisieren von
//! Accelerator-Strings (`Ctrl+Shift+K`) und Konflikterkennung.

use std::fmt;

use serde::{Deserialize, Serialize};
use specta::Type;

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, Type,
)]
#[serde(rename_all = "snake_case")]
pub enum ShortcutAction {
    /// Hauptfenster/Sidebar ein- bzw. ausblenden (global).
    ToggleWindow,
    /// Schnelleingabe-Fenster öffnen (global).
    QuickCapture,
    FocusSearch,
    FocusCapture,
    NewEntry,
    GotoToday,
    GotoTasks,
    GotoCalendar,
    GotoNotes,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum ShortcutScope {
    /// Systemweit, auch wenn TaskDock keinen Fokus hat.
    Global,
    /// Nur innerhalb des fokussierten TaskDock-Fensters.
    App,
}

impl ShortcutAction {
    pub const ALL: [ShortcutAction; 9] = [
        Self::ToggleWindow,
        Self::QuickCapture,
        Self::FocusSearch,
        Self::FocusCapture,
        Self::NewEntry,
        Self::GotoToday,
        Self::GotoTasks,
        Self::GotoCalendar,
        Self::GotoNotes,
    ];

    pub fn scope(self) -> ShortcutScope {
        match self {
            Self::ToggleWindow | Self::QuickCapture => ShortcutScope::Global,
            _ => ShortcutScope::App,
        }
    }

    pub fn default_accelerator(self) -> &'static str {
        match self {
            Self::ToggleWindow => "Ctrl+Space",
            Self::QuickCapture => "Ctrl+Alt+Space",
            Self::FocusSearch => "Ctrl+F",
            Self::FocusCapture => "Ctrl+K",
            Self::NewEntry => "Ctrl+N",
            Self::GotoToday => "Ctrl+1",
            Self::GotoTasks => "Ctrl+2",
            Self::GotoCalendar => "Ctrl+3",
            Self::GotoNotes => "Ctrl+4",
        }
    }
}

/// Eine Belegung; `accelerator: None` bedeutet „deaktiviert“.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct ShortcutBinding {
    pub action: ShortcutAction,
    pub accelerator: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum ShortcutIssueKind {
    /// Nicht lesbar oder unbekannte Taste.
    Invalid,
    /// Globale/Fenster-Kürzel brauchen Strg, Alt oder Super (oder eine F-Taste).
    NeedsModifier,
    /// Vom System oder von Standard-Bearbeitung (Kopieren, Rückgängig …) belegt.
    Reserved,
    /// Gleiche Taste wie eine andere Aktion (`other`).
    Duplicate,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct ShortcutIssue {
    pub action: ShortcutAction,
    pub kind: ShortcutIssueKind,
    pub other: Option<ShortcutAction>,
}

impl fmt::Display for ShortcutIssue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let what = match self.kind {
            ShortcutIssueKind::Invalid => "ungültiges Kürzel",
            ShortcutIssueKind::NeedsModifier => "benötigt Strg, Alt oder Super",
            ShortcutIssueKind::Reserved => "ist vom System oder Editor reserviert",
            ShortcutIssueKind::Duplicate => "ist doppelt belegt",
        };
        write!(f, "{:?}: {what}", self.action)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Accelerator {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub meta: bool,
    pub key: String,
}

const NAMED_KEYS: &[&str] = &[
    "Space",
    "Enter",
    "Tab",
    "Escape",
    "Backspace",
    "Delete",
    "Insert",
    "Home",
    "End",
    "PageUp",
    "PageDown",
    "Up",
    "Down",
    "Left",
    "Right",
    "Comma",
    "Period",
    "Slash",
    "Backslash",
    "Semicolon",
    "Quote",
    "Minus",
    "Equal",
    "BracketLeft",
    "BracketRight",
    "Backquote",
];

fn canonical_key(raw: &str) -> Option<String> {
    let lower = raw.to_ascii_lowercase();
    let alias = match lower.as_str() {
        " " | "space" | "spacebar" => "Space",
        "enter" | "return" => "Enter",
        "esc" | "escape" => "Escape",
        "del" | "delete" => "Delete",
        "ins" | "insert" => "Insert",
        "up" | "arrowup" => "Up",
        "down" | "arrowdown" => "Down",
        "left" | "arrowleft" => "Left",
        "right" | "arrowright" => "Right",
        "," => "Comma",
        "." => "Period",
        "/" => "Slash",
        "\\" => "Backslash",
        ";" => "Semicolon",
        "'" => "Quote",
        "-" => "Minus",
        "=" => "Equal",
        "[" => "BracketLeft",
        "]" => "BracketRight",
        "`" => "Backquote",
        _ => "",
    };
    if !alias.is_empty() {
        return Some(alias.to_string());
    }
    if let Some(named) = NAMED_KEYS.iter().find(|k| k.eq_ignore_ascii_case(raw)) {
        return Some((*named).to_string());
    }
    let mut chars = raw.chars();
    if let (Some(c), None) = (chars.next(), chars.next()) {
        if c.is_ascii_alphanumeric() {
            return Some(c.to_ascii_uppercase().to_string());
        }
    }
    if let Some(num) = lower.strip_prefix('f').and_then(|n| n.parse::<u8>().ok()) {
        if (1..=24).contains(&num) {
            return Some(format!("F{num}"));
        }
    }
    None
}

impl Accelerator {
    pub fn parse(input: &str) -> Option<Self> {
        let mut acc = Self::default();
        let mut key: Option<String> = None;
        let parts: Vec<&str> = input.split('+').map(str::trim).collect();
        if parts.iter().any(|p| p.is_empty()) {
            return None;
        }
        for part in parts {
            match part.to_ascii_lowercase().as_str() {
                "ctrl" | "control" | "commandorcontrol" | "cmdorctrl" | "commandorctrl"
                | "cmdorcontrol" => acc.ctrl = true,
                "alt" | "option" => acc.alt = true,
                "shift" => acc.shift = true,
                "super" | "meta" | "cmd" | "command" | "win" | "windows" => acc.meta = true,
                _ => {
                    if key.is_some() {
                        return None;
                    }
                    key = Some(canonical_key(part)?);
                }
            }
        }
        acc.key = key?;
        Some(acc)
    }

    /// Kanonische Schreibweise: `Ctrl+Alt+Shift+Super+<Taste>`.
    pub fn canonical(&self) -> String {
        let mut out = String::new();
        for (on, name) in [
            (self.ctrl, "Ctrl"),
            (self.alt, "Alt"),
            (self.shift, "Shift"),
            (self.meta, "Super"),
        ] {
            if on {
                out.push_str(name);
                out.push('+');
            }
        }
        out.push_str(&self.key);
        out
    }

    fn is_function_key(&self) -> bool {
        self.key.len() >= 2
            && self.key.starts_with('F')
            && self.key[1..].chars().all(|c| c.is_ascii_digit())
    }

    fn has_command_modifier(&self) -> bool {
        self.ctrl || self.alt || self.meta
    }

    /// Format für `tauri-plugin-global-shortcut` (`global-hotkey`-Parser).
    pub fn to_plugin_string(&self) -> String {
        self.canonical()
    }
}

/// Normalisiert einen Accelerator-String; `None` bei ungültigem Wert.
pub fn normalize(input: &str) -> Option<String> {
    Accelerator::parse(input).map(|a| a.canonical())
}

/// Von System und Standard-Bearbeitung belegte Kombinationen (kanonisch).
const RESERVED: &[&str] = &[
    "Ctrl+Alt+Delete",
    "Alt+F4",
    "Alt+Tab",
    "Ctrl+Escape",
    "Alt+Escape",
    "Super+L",
    "Super+D",
    "Super+Tab",
    "Super+Space",
    "Ctrl+C",
    "Ctrl+V",
    "Ctrl+X",
    "Ctrl+A",
    "Ctrl+Z",
    "Ctrl+Y",
    "Ctrl+S",
    "Ctrl+W",
    "Ctrl+Q",
    "Ctrl+Shift+Z",
    "Alt+1",
    "Alt+2",
    "Alt+3",
    "Alt+4",
    "Alt+5",
    "Alt+6",
    "Alt+7",
    "Alt+8",
    "F2",
];

/// Standardbelegung vollständig und in fester Reihenfolge.
pub fn default_bindings() -> Vec<ShortcutBinding> {
    ShortcutAction::ALL
        .iter()
        .map(|a| ShortcutBinding {
            action: *a,
            accelerator: Some(a.default_accelerator().to_string()),
        })
        .collect()
}

/// Ergänzt fehlende Aktionen mit Standardwerten, kanonisiert gültige Werte und ersetzt
/// ungültige durch den Standard (fehlertolerant für gespeicherte Daten). Ergebnis hat je
/// Aktion genau einen Eintrag in der Reihenfolge von [`ShortcutAction::ALL`].
pub fn normalize_lenient(bindings: &[ShortcutBinding]) -> Vec<ShortcutBinding> {
    ShortcutAction::ALL
        .iter()
        .map(|action| {
            let accelerator = match bindings.iter().rev().find(|b| b.action == *action) {
                None => Some(action.default_accelerator().to_string()),
                Some(b) => b.accelerator.as_ref().map(|raw| {
                    normalize(raw).unwrap_or_else(|| action.default_accelerator().to_string())
                }),
            };
            ShortcutBinding {
                action: *action,
                accelerator,
            }
        })
        .collect()
}

/// Strenge Prüfung neuer Belegungen. Leere Liste = alles in Ordnung.
pub fn validate(bindings: &[ShortcutBinding]) -> Vec<ShortcutIssue> {
    let mut issues = Vec::new();
    let mut parsed: Vec<(ShortcutAction, String)> = Vec::new();
    for binding in bindings {
        let Some(raw) = &binding.accelerator else {
            continue;
        };
        let Some(acc) = Accelerator::parse(raw) else {
            issues.push(issue(binding.action, ShortcutIssueKind::Invalid, None));
            continue;
        };
        let canonical = acc.canonical();
        if !acc.has_command_modifier() && !acc.is_function_key() {
            issues.push(issue(
                binding.action,
                ShortcutIssueKind::NeedsModifier,
                None,
            ));
        } else if RESERVED.contains(&canonical.as_str()) {
            issues.push(issue(binding.action, ShortcutIssueKind::Reserved, None));
        }
        parsed.push((binding.action, canonical));
    }
    for (i, (action, canonical)) in parsed.iter().enumerate() {
        for (other, other_canonical) in &parsed[..i] {
            if other != action && other_canonical == canonical {
                issues.push(issue(*action, ShortcutIssueKind::Duplicate, Some(*other)));
                issues.push(issue(*other, ShortcutIssueKind::Duplicate, Some(*action)));
            }
        }
    }
    issues
}

fn issue(
    action: ShortcutAction,
    kind: ShortcutIssueKind,
    other: Option<ShortcutAction>,
) -> ShortcutIssue {
    ShortcutIssue {
        action,
        kind,
        other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn b(action: ShortcutAction, acc: Option<&str>) -> ShortcutBinding {
        ShortcutBinding {
            action,
            accelerator: acc.map(str::to_string),
        }
    }

    #[test]
    fn parses_and_canonicalizes() {
        assert_eq!(normalize("ctrl+space").as_deref(), Some("Ctrl+Space"));
        assert_eq!(normalize("Shift + Alt + k").as_deref(), Some("Alt+Shift+K"));
        assert_eq!(
            normalize("CommandOrControl+Esc").as_deref(),
            Some("Ctrl+Escape")
        );
        assert_eq!(normalize("Win+ArrowUp").as_deref(), Some("Super+Up"));
        assert_eq!(normalize("ctrl+f12").as_deref(), Some("Ctrl+F12"));
        assert_eq!(normalize("ctrl+,").as_deref(), Some("Ctrl+Comma"));
        assert_eq!(normalize("Ctrl+9").as_deref(), Some("Ctrl+9"));
    }

    #[test]
    fn rejects_garbage() {
        for bad in [
            "",
            "Ctrl+",
            "+K",
            "Ctrl+Shift",
            "Ctrl+K+L",
            "Ctrl+F25",
            "Ctrl+Ä",
            "Foo+K",
            "Ctrl+F0",
        ] {
            assert_eq!(normalize(bad), None, "{bad}");
        }
    }

    #[test]
    fn defaults_are_valid_and_conflict_free() {
        assert!(validate(&default_bindings()).is_empty());
        assert_eq!(
            ShortcutAction::ToggleWindow.default_accelerator(),
            "Ctrl+Space",
            "Standard laut Spezifikation"
        );
    }

    #[test]
    fn detects_issues() {
        let issues = validate(&[
            b(ShortcutAction::ToggleWindow, Some("Space")),
            b(ShortcutAction::QuickCapture, Some("Ctrl+C")),
            b(ShortcutAction::FocusSearch, Some("Ctrl+Shift+K")),
            b(ShortcutAction::FocusCapture, Some("shift+ctrl+k")),
            b(ShortcutAction::NewEntry, Some("Ctrl+")),
            b(ShortcutAction::GotoToday, None),
        ]);
        let has = |a, k| issues.iter().any(|i| i.action == a && i.kind == k);
        assert!(has(
            ShortcutAction::ToggleWindow,
            ShortcutIssueKind::NeedsModifier
        ));
        assert!(has(
            ShortcutAction::QuickCapture,
            ShortcutIssueKind::Reserved
        ));
        assert!(has(
            ShortcutAction::FocusSearch,
            ShortcutIssueKind::Duplicate
        ));
        assert!(has(
            ShortcutAction::FocusCapture,
            ShortcutIssueKind::Duplicate
        ));
        assert!(has(ShortcutAction::NewEntry, ShortcutIssueKind::Invalid));
        assert!(!issues.iter().any(|i| i.action == ShortcutAction::GotoToday));
    }

    #[test]
    fn global_and_app_shortcuts_share_one_namespace() {
        let issues = validate(&[
            b(ShortcutAction::ToggleWindow, Some("Ctrl+K")),
            b(ShortcutAction::FocusCapture, Some("Ctrl+K")),
        ]);
        assert_eq!(issues.len(), 2);
        assert!(issues.iter().any(|i| {
            i.action == ShortcutAction::ToggleWindow
                && i.other == Some(ShortcutAction::FocusCapture)
        }));
    }

    #[test]
    fn function_keys_need_no_modifier() {
        assert!(validate(&[b(ShortcutAction::QuickCapture, Some("F9"))]).is_empty());
        assert!(validate(&[b(ShortcutAction::QuickCapture, Some("Shift+F9"))]).is_empty());
        assert!(!validate(&[b(ShortcutAction::QuickCapture, Some("Shift+K"))]).is_empty());
    }

    #[test]
    fn lenient_normalization_fills_and_repairs() {
        let out = normalize_lenient(&[
            b(ShortcutAction::ToggleWindow, Some("ctrl+alt+t")),
            b(ShortcutAction::QuickCapture, Some("???")),
            b(ShortcutAction::GotoTasks, None),
        ]);
        assert_eq!(out.len(), ShortcutAction::ALL.len());
        assert_eq!(out[0].accelerator.as_deref(), Some("Ctrl+Alt+T"));
        assert_eq!(out[1].accelerator.as_deref(), Some("Ctrl+Alt+Space"));
        let tasks = out
            .iter()
            .find(|x| x.action == ShortcutAction::GotoTasks)
            .unwrap();
        assert_eq!(tasks.accelerator, None);
        let search = out
            .iter()
            .find(|x| x.action == ShortcutAction::FocusSearch)
            .unwrap();
        assert_eq!(search.accelerator.as_deref(), Some("Ctrl+F"));
    }

    #[test]
    fn scopes() {
        assert_eq!(ShortcutAction::QuickCapture.scope(), ShortcutScope::Global);
        assert_eq!(ShortcutAction::GotoNotes.scope(), ShortcutScope::App);
    }
}
