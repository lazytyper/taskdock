//! WebKitGTK-Kompatibilität unter Linux/Wayland.
//!
//! Unter Wayland (häufig mit NVIDIA) kann der DMABUF-Renderer den Compositor mit
//! `Error 71 (Protocol error)` abbrechen. Der Prozess stirbt dann so abrupt, dass
//! `pnpm tauri dev` Vite mitreißt und irreführend `The service is no longer running`
//! (vite:esbuild) meldet – obwohl Ursache der native WebView-Absturz ist.
//!
//! Siehe: <https://v2.tauri.app/develop/debug/linux-graphics/>

use super::capabilities::DisplayServer;

/// Mit `TASKDOCK_WEBVIEW_NATIVE=1` bleiben die automatischen Workarounds aus.
pub const OPT_OUT_ENV: &str = "TASKDOCK_WEBVIEW_NATIVE";
/// Bevorzugter NVIDIA-/Wayland-Workaround (behält DMABUF, wenn möglich).
pub const NV_EXPLICIT_SYNC_ENV: &str = "__NV_DISABLE_EXPLICIT_SYNC";
/// Breiter WebKit-Workaround (manuell setzen, wenn NV-Sync allein nicht reicht).
pub const DMABUF_ENV: &str = "WEBKIT_DISABLE_DMABUF_RENDERER";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompatAction {
    pub key: &'static str,
    pub value: &'static str,
    pub reason: &'static str,
}

fn truthy(value: &str) -> bool {
    matches!(
        value.trim().to_ascii_lowercase().as_str(),
        "1" | "true" | "yes" | "on"
    )
}

fn unset_or_empty(get: &impl Fn(&str) -> Option<String>, key: &str) -> bool {
    get(key).is_none_or(|v| v.trim().is_empty())
}

/// Plant Umgebungsvariablen, die *vor* der WebView-Erzeugung gesetzt werden müssen.
///
/// Standard unter Wayland: `__NV_DISABLE_EXPLICIT_SYNC=1` (harmlos ohne NVIDIA, behebt
/// Error 71 dort meist ohne DMABUF-Verlust). `WEBKIT_DISABLE_DMABUF_RENDERER` setzen wir
/// nicht automatisch – das kann auf manchen Setups die Darstellung verschlechtern und
/// bleibt ein manueller Fallback.
pub fn plan(
    display_server: DisplayServer,
    get: impl Fn(&str) -> Option<String>,
) -> Vec<CompatAction> {
    let wayland_like = matches!(
        display_server,
        DisplayServer::Wayland | DisplayServer::Xwayland
    );
    if !wayland_like {
        return Vec::new();
    }
    if get(OPT_OUT_ENV).is_some_and(|v| truthy(&v)) {
        return Vec::new();
    }
    if !unset_or_empty(&get, NV_EXPLICIT_SYNC_ENV) {
        return Vec::new();
    }
    vec![CompatAction {
        key: NV_EXPLICIT_SYNC_ENV,
        value: "1",
        reason: "Wayland: verhindert WebKit/NVIDIA Explicit-Sync Protocol Error 71",
    }]
}

/// Wendet den Plan an (nur Variablen, die der Plan vorsieht).
pub fn apply(actions: &[CompatAction]) {
    for action in actions {
        // edition 2021: set_var ist sicher, solange vor parallelen Threads aufgerufen.
        std::env::set_var(action.key, action.value);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn plan_with(server: DisplayServer, vars: &[(&str, &str)]) -> Vec<CompatAction> {
        let map: HashMap<String, String> = vars
            .iter()
            .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
            .collect();
        plan(server, |k| map.get(k).cloned())
    }

    #[test]
    fn x11_needs_no_compat() {
        assert!(plan_with(DisplayServer::X11, &[]).is_empty());
        assert!(plan_with(DisplayServer::Windows, &[]).is_empty());
        assert!(plan_with(DisplayServer::Macos, &[]).is_empty());
    }

    #[test]
    fn wayland_sets_nv_sync_by_default() {
        let actions = plan_with(DisplayServer::Wayland, &[]);
        assert_eq!(actions.len(), 1);
        assert_eq!(actions[0].key, NV_EXPLICIT_SYNC_ENV);
        assert_eq!(actions[0].value, "1");
    }

    #[test]
    fn xwayland_behaves_like_wayland() {
        assert!(!plan_with(DisplayServer::Xwayland, &[]).is_empty());
    }

    #[test]
    fn respects_user_overrides_and_opt_out() {
        assert!(plan_with(DisplayServer::Wayland, &[(OPT_OUT_ENV, "true")]).is_empty());
        assert!(plan_with(
            DisplayServer::Wayland,
            &[(NV_EXPLICIT_SYNC_ENV, "1")]
        )
        .is_empty());
        // Bereits gesetztes "0" nicht überschreiben.
        assert!(plan_with(
            DisplayServer::Wayland,
            &[(NV_EXPLICIT_SYNC_ENV, "0")]
        )
        .is_empty());
    }

    #[test]
    fn dmabuf_constant_documented_for_manual_fallback() {
        assert_eq!(DMABUF_ENV, "WEBKIT_DISABLE_DMABUF_RENDERER");
    }
}
