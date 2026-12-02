#!/usr/bin/env node
/**
 * Wrapper um `tauri dev` mit klarer Diagnose, wenn die Desktop-App unter Wayland
 * abstürzt und Vite danach „The service is no longer running“ (esbuild) meldet.
 */
import { spawn } from "node:child_process";
import process from "node:process";

const wayland =
  (process.env.XDG_SESSION_TYPE || "").toLowerCase() === "wayland" ||
  Boolean(process.env.WAYLAND_DISPLAY);

function printAftermathHint(code) {
  if (code === 0) return;
  console.error(`
────────────────────────────────────────────────────────────
TaskDock-Hinweis: Dev-Start ist fehlgeschlagen (Exit ${code}).

Wenn im Log „The service is no longer running“ (Plugin vite:esbuild) steht,
ist das meist KEINE TypeScript-/Vite-Ursache, sondern die Folge davon, dass
die Tauri-/WebKitGTK-App beendet wurde und den Vite-Prozess mitgerissen hat.

Unter Wayland (WebKit Error 71 / NVIDIA) erneut versuchen:

  __NV_DISABLE_EXPLICIT_SYNC=1 pnpm tauri:dev
  WEBKIT_DISABLE_DMABUF_RENDERER=1 pnpm tauri:dev

Automatische Workarounds abschalten: TASKDOCK_WEBVIEW_NATIVE=1
Port 1420 prüfen:  ss -ltnp | grep 1420
────────────────────────────────────────────────────────────`);
}

const child = spawn("pnpm", ["exec", "tauri", "dev", ...process.argv.slice(2)], {
  stdio: "inherit",
  env: process.env,
  shell: false,
});

if (wayland) {
  console.error(
    "info: Wayland-Sitzung erkannt – TaskDock setzt bei Bedarf __NV_DISABLE_EXPLICIT_SYNC=1 vor dem WebView.",
  );
}

child.on("error", (err) => {
  console.error(`error: tauri dev konnte nicht gestartet werden: ${err.message}`);
  printAftermathHint(1);
  process.exit(1);
});

child.on("exit", (code, signal) => {
  if (signal === "SIGINT" || signal === "SIGTERM") {
    process.exit(0);
  }
  if (signal) {
    printAftermathHint(1);
    process.exit(1);
  }
  const status = code ?? 1;
  printAftermathHint(status);
  process.exit(status);
});
