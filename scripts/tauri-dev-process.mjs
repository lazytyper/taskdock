/**
 * Prozessbaum-Hilfen für den tauri:dev-Wrapper.
 * Ziel: bei SIGINT/SIGTERM Vite inkl. Listener (Port 1420) zuverlässig beenden.
 */
import { spawn } from "node:child_process";
import process from "node:process";

export function isExited(child) {
  return !child || child.exitCode !== null || child.signalCode !== null;
}

/**
 * Spawn mit eigener Prozessgruppe unter Unix, damit kill(-pid) den ganzen Baum trifft
 * (Vite → esbuild/Worker; pnpm → tauri/cargo). Windows: später taskkill /T.
 */
export function spawnDevChild(command, args, env) {
  return spawn(command, args, {
    stdio: "inherit",
    env,
    shell: false,
    detached: process.platform !== "win32",
  });
}

export function killProcessTree(child, signal = "SIGTERM") {
  if (isExited(child) || !child.pid) return false;

  if (process.platform === "win32") {
    try {
      spawn("taskkill", ["/pid", String(child.pid), "/T", "/F"], {
        stdio: "ignore",
        windowsHide: true,
      });
      return true;
    } catch {
      try {
        return child.kill(signal);
      } catch {
        return false;
      }
    }
  }

  try {
    // Negatives PID = gesamte Prozessgruppe (nur nach detached-Spawn sinnvoll).
    process.kill(-child.pid, signal);
    return true;
  } catch {
    try {
      return child.kill(signal);
    } catch {
      return false;
    }
  }
}

/**
 * SIGTERM → warten → SIGKILL. Resolved, sobald der Child wirklich weg ist
 * (oder nach force-Timeout ohne Exit-Event).
 */
export function terminateChild(child, { graceMs = 3_000, kill = killProcessTree } = {}) {
  return new Promise((resolve) => {
    if (isExited(child)) {
      resolve({ alreadyExited: true, forced: false });
      return;
    }

    let settled = false;
    let forced = false;

    const finish = (result) => {
      if (settled) return;
      settled = true;
      clearTimeout(forceTimer);
      clearTimeout(hardTimer);
      child.off("exit", onExit);
      resolve(result);
    };

    const onExit = () => finish({ alreadyExited: false, forced });

    child.once("exit", onExit);
    kill(child, "SIGTERM");

    const forceTimer = setTimeout(() => {
      if (isExited(child)) return;
      forced = true;
      kill(child, "SIGKILL");
    }, graceMs);

    // Falls selbst SIGKILL kein Exit-Event liefert (Zombie/Race), nicht ewig hängen.
    const hardTimer = setTimeout(() => {
      finish({ alreadyExited: false, forced: true });
    }, graceMs + 1_000);
  });
}

/**
 * Beendet alle Kinder der Reihe nach (Tauri zuerst, dann Vite), dann exitFn.
 * Zweites Abort (SIGINT während Shutdown) → sofort SIGKILL.
 */
export function createShutdownController({
  getChildren,
  exitFn = (code) => process.exit(code),
  graceMs = 3_000,
  kill = killProcessTree,
} = {}) {
  let shuttingDown = false;
  let forceRequested = false;

  const shutdown = async (code = 0) => {
    if (shuttingDown) {
      forceRequested = true;
      for (const child of getChildren()) {
        kill(child, "SIGKILL");
      }
      return;
    }
    shuttingDown = true;

    const children = getChildren().filter((c) => !isExited(c));
    for (const child of children) {
      if (forceRequested) {
        kill(child, "SIGKILL");
        continue;
      }
      await terminateChild(child, { graceMs, kill });
    }

    exitFn(code);
  };

  return {
    shutdown,
    get shuttingDown() {
      return shuttingDown;
    },
  };
}
