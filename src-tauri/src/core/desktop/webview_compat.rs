//! WebKitGTK-Kompatibilität unter Linux/Wayland.
//!
//! Unter Wayland (häufig mit NVIDIA) kann der DMABUF-Renderer den Compositor mit
//! `Error 71 (Protocol error)` abbrechen. Der Prozess stirbt dann so abrupt, dass
//! `pnpm tauri dev` Vite mitreißt und irreführend `The service is no longer running`
//! (vite:esbuild) meldet – obwohl Ursache der native WebView-Absturz ist.
//!
//! `__NV_DISABLE_EXPLICIT_SYNC=1` allein reicht auf manchen NVIDIA-Stacks nicht;
//! dort zusätzlich `WEBKIT_DISABLE_DMABUF_RENDERER=1`. Letzter Fallback (manuell):
//! `GDK_BACKEND=x11` bzw. `TASKDOCK_FORCE_X11=1`.
//!
//! Siehe: <https://v2.tauri.app/develop/debug/linux-graphics/>

use super::capabilities::DisplayServer;

/// Mit `TASKDOCK_WEBVIEW_NATIVE=1` bleiben die automatischen Workarounds aus.
pub const OPT_OUT_ENV: &str = "TASKDOCK_WEBVIEW_NATIVE";
/// Erzwingt `GDK_BACKEND=x11` (XWayland), wenn noch kein Backend gesetzt ist.
pub const FORCE_X11_ENV: &str = "TASKDOCK_FORCE_X11";
/// Bevorzugter NVIDIA-/Wayland-Workaround (behält DMABUF, wenn möglich).
pub const NV_EXPLICIT_SYNC_ENV: &str = "__NV_DISABLE_EXPLICIT_SYNC";
/// Breiter WebKit-Workaround; unter Wayland+NVIDIA automatisch.
pub const DMABUF_ENV: &str = "WEBKIT_DISABLE_DMABUF_RENDERER";
/// Letzter WebKit-Fallback (nur manuell / bei FORCE).
pub const COMPOSITING_ENV: &str = "WEBKIT_DISABLE_COMPOSITING_MODE";
pub const GDK_BACKEND_ENV: &str = "GDK_BACKEND";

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
/// - Wayland: immer `__NV_DISABLE_EXPLICIT_SYNC=1` (falls unset)
/// - Wayland + NVIDIA: zusätzlich `WEBKIT_DISABLE_DMABUF_RENDERER=1` (falls unset)
/// - `TASKDOCK_FORCE_X11=1`: `GDK_BACKEND=x11` (falls unset)
pub fn plan(
    display_server: DisplayServer,
    nvidia_likely: bool,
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

    let mut actions = Vec::new();
    if unset_or_empty(&get, NV_EXPLICIT_SYNC_ENV) {
        actions.push(CompatAction {
            key: NV_EXPLICIT_SYNC_ENV,
            value: "1",
            reason: "Wayland: verhindert WebKit/NVIDIA Explicit-Sync Protocol Error 71",
        });
    }
    // NV-Sync allein reicht auf manchen Treibern nicht – User-Report nach PR #7.
    if nvidia_likely && unset_or_empty(&get, DMABUF_ENV) {
        actions.push(CompatAction {
            key: DMABUF_ENV,
            value: "1",
            reason: "Wayland+NVIDIA: DMABUF-Renderer aus (Stabilität; NV-Sync allein unzureichend)",
        });
    }
    if get(FORCE_X11_ENV).is_some_and(|v| truthy(&v)) && unset_or_empty(&get, GDK_BACKEND_ENV) {
        actions.push(CompatAction {
            key: GDK_BACKEND_ENV,
            value: "x11",
            reason: "TASKDOCK_FORCE_X11: GTK über XWayland statt nativem Wayland",
        });
    }
    actions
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

    fn plan_with(server: DisplayServer, nvidia: bool, vars: &[(&str, &str)]) -> Vec<CompatAction> {
        let map: HashMap<String, String> = vars
            .iter()
            .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
            .collect();
        plan(server, nvidia, |k| map.get(k).cloned())
    }

    fn keys(actions: &[CompatAction]) -> Vec<&'static str> {
        actions.iter().map(|a| a.key).collect()
    }

    #[test]
    fn x11_needs_no_compat() {
        assert!(plan_with(DisplayServer::X11, true, &[]).is_empty());
        assert!(plan_with(DisplayServer::Windows, true, &[]).is_empty());
        assert!(plan_with(DisplayServer::Macos, true, &[]).is_empty());
    }

    #[test]
    fn wayland_without_nvidia_only_sets_nv_sync() {
        assert_eq!(
            keys(&plan_with(DisplayServer::Wayland, false, &[])),
            vec![NV_EXPLICIT_SYNC_ENV]
        );
    }

    #[test]
    fn wayland_nvidia_sets_nv_sync_and_dmabuf() {
        assert_eq!(
            keys(&plan_with(DisplayServer::Wayland, true, &[])),
            vec![NV_EXPLICIT_SYNC_ENV, DMABUF_ENV]
        );
    }

    #[test]
    fn dmabuf_still_applied_when_nv_sync_already_set() {
        assert_eq!(
            keys(&plan_with(
                DisplayServer::Wayland,
                true,
                &[(NV_EXPLICIT_SYNC_ENV, "1")]
            )),
            vec![DMABUF_ENV]
        );
    }

    #[test]
    fn xwayland_behaves_like_wayland() {
        assert!(!plan_with(DisplayServer::Xwayland, false, &[]).is_empty());
    }

    #[test]
    fn respects_opt_out_and_existing_values() {
        assert!(plan_with(DisplayServer::Wayland, true, &[(OPT_OUT_ENV, "true")]).is_empty());
        assert!(plan_with(
            DisplayServer::Wayland,
            true,
            &[(NV_EXPLICIT_SYNC_ENV, "1"), (DMABUF_ENV, "1")]
        )
        .is_empty());
    }

    #[test]
    fn force_x11_sets_gdk_backend() {
        let actions = plan_with(DisplayServer::Wayland, false, &[(FORCE_X11_ENV, "1")]);
        assert!(actions
            .iter()
            .any(|a| a.key == GDK_BACKEND_ENV && a.value == "x11"));
    }

    #[test]
    fn compositing_constant_documented() {
        assert_eq!(COMPOSITING_ENV, "WEBKIT_DISABLE_COMPOSITING_MODE");
    }
}
