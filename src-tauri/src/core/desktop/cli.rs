//! Kommandozeilen-Flags, die eine laufende Instanz steuern (Wayland-Fallback für
//! globale Tastenkürzel: der Desktop startet `taskdock --quick-capture`).

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CliAction {
    ToggleSidebar,
    QuickCapture,
    ShowMain,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CliRequest {
    pub actions: Vec<CliAction>,
    /// Start durch den Autostart: Fenster nicht in den Vordergrund holen.
    pub autostart: bool,
    pub unknown: Vec<String>,
}

pub const FLAG_TOGGLE_SIDEBAR: &str = "--toggle-sidebar";
pub const FLAG_QUICK_CAPTURE: &str = "--quick-capture";
pub const FLAG_SHOW_MAIN: &str = "--show-main";
pub const FLAG_AUTOSTART: &str = "--autostart";

/// Wertet Argumente aus; das erste Element (Programmname) wird übersprungen.
pub fn parse_args<I, S>(args: I) -> CliRequest
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut req = CliRequest::default();
    for arg in args.into_iter().skip(1) {
        match arg.as_ref() {
            FLAG_TOGGLE_SIDEBAR => req.actions.push(CliAction::ToggleSidebar),
            FLAG_QUICK_CAPTURE => req.actions.push(CliAction::QuickCapture),
            FLAG_SHOW_MAIN => req.actions.push(CliAction::ShowMain),
            FLAG_AUTOSTART => req.autostart = true,
            other => req.unknown.push(other.to_string()),
        }
    }
    req
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_known_flags_in_order() {
        let req = parse_args([
            "taskdock",
            "--quick-capture",
            "--toggle-sidebar",
            "--show-main",
        ]);
        assert_eq!(
            req.actions,
            vec![
                CliAction::QuickCapture,
                CliAction::ToggleSidebar,
                CliAction::ShowMain
            ]
        );
        assert!(!req.autostart && req.unknown.is_empty());
    }

    #[test]
    fn autostart_and_unknown_flags() {
        let req = parse_args(["/usr/bin/taskdock", "--autostart", "--bogus"]);
        assert!(req.autostart);
        assert!(req.actions.is_empty());
        assert_eq!(req.unknown, vec!["--bogus"]);
    }

    #[test]
    fn program_name_is_never_a_flag() {
        assert_eq!(parse_args(["--quick-capture"]), CliRequest::default());
        assert_eq!(parse_args(Vec::<String>::new()), CliRequest::default());
    }
}
