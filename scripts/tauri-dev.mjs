#!/usr/bin/env node
/**
 * Wrapper um `tauri dev`:
 * - startet Vite selbst (nicht als beforeDevCommand-Kind von Tauri)
 * - setzt Wayland/NVIDIA-Env früh
 * - wenn die Desktop-App abstürzt, bleibt Vite stehen und die Diagnose ist klar
 */
import { spawn } from "node:child_process";
import { existsSync } from "node:fs";
import http from "node:http";
import process from "node:process";

// Match Tauri's devUrl and Vite's default localhost binding (which can be IPv6).
const DEV_URL = "http://localhost:1420";
const wayland =
  (process.env.XDG_SESSION_TYPE || "").toLowerCase() === "wayland" ||
  Boolean(process.env.WAYLAND_DISPLAY);

function truthy(value) {
  return ["1", "true", "yes", "on"].includes(String(value || "").trim().toLowerCase());
}

function nvidiaLikely() {
  if (
    process.env.__NV_PRIME_RENDER_OFFLOAD ||
    process.env.NVIDIA_DRIVER_CAPABILITIES ||
    process.env.NVIDIA_VISIBLE_DEVICES
  ) {
    return true;
  }
  return (
    existsSync("/dev/nvidia0") ||
    existsSync("/proc/driver/nvidia/version") ||
    existsSync("/sys/module/nvidia")
  );
}

function applyWaylandEnv(env) {
  if (!wayland || truthy(env.TASKDOCK_WEBVIEW_NATIVE)) {
    return [];
  }
  const applied = [];
  if (!String(env.__NV_DISABLE_EXPLICIT_SYNC || "").trim()) {
    env.__NV_DISABLE_EXPLICIT_SYNC = "1";
    applied.push("__NV_DISABLE_EXPLICIT_SYNC=1");
  }
  if (nvidiaLikely() && !String(env.WEBKIT_DISABLE_DMABUF_RENDERER || "").trim()) {
    env.WEBKIT_DISABLE_DMABUF_RENDERER = "1";
    applied.push("WEBKIT_DISABLE_DMABUF_RENDERER=1");
  }
  if (truthy(env.TASKDOCK_FORCE_X11) && !String(env.GDK_BACKEND || "").trim()) {
    env.GDK_BACKEND = "x11";
    applied.push("GDK_BACKEND=x11");
  }
  return applied;
}

function printAftermathHint(code, { viteStillRunning }) {
  if (code === 0) return;
  console.error(`
────────────────────────────────────────────────────────────
TaskDock-Hinweis: Desktop-App/CLI beendet (Exit ${code}).

„page reload src/lib/bindings.ts“ und „The service is no longer running“
(vite:esbuild) sind typischerweise FOLGEN eines WebKitGTK-Absturzes unter
Wayland – kein TypeScript-Fehler in settings.svelte.ts / client.ts.

Workarounds (Reihenfolge):
  WEBKIT_DISABLE_DMABUF_RENDERER=1 pnpm tauri:dev
  WEBKIT_DISABLE_COMPOSITING_MODE=1 pnpm tauri:dev
  TASKDOCK_FORCE_X11=1 pnpm tauri:dev
  GDK_BACKEND=x11 WEBKIT_DISABLE_DMABUF_RENDERER=1 pnpm tauri:dev

Automatik aus: TASKDOCK_WEBVIEW_NATIVE=1
${viteStillRunning ? "Vite läuft weiter auf " + DEV_URL + " (Strg+C beendet alles).\n" : ""}────────────────────────────────────────────────────────────`);
}

function waitForDevServer(url, timeoutMs = 120_000) {
  const started = Date.now();
  return new Promise((resolve, reject) => {
    const tick = () => {
      const req = http.get(url, (res) => {
        res.resume();
        resolve();
      });
      req.on("error", () => {
        if (Date.now() - started > timeoutMs) {
          reject(new Error(`Dev-Server nicht erreichbar: ${url}`));
          return;
        }
        setTimeout(tick, 250);
      });
    };
    tick();
  });
}

function spawnInherit(command, args, env) {
  return spawn(command, args, {
    stdio: "inherit",
    env,
    shell: false,
  });
}

const env = { ...process.env };
const applied = applyWaylandEnv(env);
if (wayland) {
  console.error(
    `info: Wayland – Dev-Wrapper startet Vite getrennt von Tauri${
      applied.length ? `; Env: ${applied.join(", ")}` : ""
    }.`,
  );
}

let viteChild = null;
let tauriChild = null;
let shuttingDown = false;

function shutdown(code = 0) {
  if (shuttingDown) return;
  shuttingDown = true;
  for (const child of [tauriChild, viteChild]) {
    if (child && !child.killed) {
      child.kill("SIGTERM");
    }
  }
  process.exit(code);
}

process.on("SIGINT", () => shutdown(0));
process.on("SIGTERM", () => shutdown(0));

async function main() {
  // Vite unabhängig von Tauri: stirbt die App, bleibt der Dev-Server stehen.
  viteChild = spawnInherit(process.execPath, ["node_modules/vite/bin/vite.js"], env);
  viteChild.on("exit", (code, signal) => {
    if (shuttingDown) return;
    if (signal === "SIGINT" || signal === "SIGTERM") {
      shutdown(0);
      return;
    }
    console.error(`error: Vite beendet (code=${code}, signal=${signal})`);
    shutdown(code ?? 1);
  });

  await waitForDevServer(DEV_URL);

  const configOverride = JSON.stringify({ build: { beforeDevCommand: "" } });
  const tauriArgs = [
    "exec",
    "tauri",
    "dev",
    "--config",
    configOverride,
    ...process.argv.slice(2),
  ];
  tauriChild = spawnInherit("pnpm", tauriArgs, env);
  tauriChild.on("error", (err) => {
    console.error(`error: tauri dev konnte nicht gestartet werden: ${err.message}`);
    printAftermathHint(1, { viteStillRunning: Boolean(viteChild && !viteChild.killed) });
  });
  tauriChild.on("exit", (code, signal) => {
    if (shuttingDown) return;
    if (signal === "SIGINT" || signal === "SIGTERM") {
      shutdown(0);
      return;
    }
    const status = code ?? 1;
    const viteStillRunning = Boolean(viteChild && !viteChild.killed);
    printAftermathHint(status, { viteStillRunning });
    if (!viteStillRunning) {
      shutdown(status);
      return;
    }
    // Vite bewusst am Leben lassen; Nutzer kann Logs lesen / Frontend prüfen.
    console.error("info: Beende mit Strg+C, wenn du fertig bist.");
  });
}

main().catch((err) => {
  console.error(`error: ${err.message}`);
  printAftermathHint(1, { viteStillRunning: Boolean(viteChild && !viteChild.killed) });
  shutdown(1);
});
