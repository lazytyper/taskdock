import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import http from "node:http";
import { once } from "node:events";
import { describe, it } from "node:test";
import {
  createShutdownController,
  isExited,
  killProcessTree,
  terminateChild,
} from "./tauri-dev-process.mjs";

const sleeper = [
  "-e",
  `process.on("SIGTERM", () => process.exit(0)); process.stdout.write("ready"); setInterval(() => {}, 1000);`,
];

const stubborn = [
  "-e",
  `process.on("SIGTERM", () => {}); process.on("SIGINT", () => {}); process.stdout.write("ready"); setInterval(() => {}, 1000);`,
];

function spawnDetached(args) {
  return spawn(process.execPath, args, {
    stdio: ["ignore", "pipe", "ignore"],
    detached: process.platform !== "win32",
  });
}

async function waitReady(child) {
  const [chunk] = await once(child.stdout, "data");
  assert.equal(String(chunk), "ready");
}

describe("isExited", () => {
  it("behandelt null und beendete Kinder", async () => {
    assert.equal(isExited(null), true);
    const child = spawn(process.execPath, ["-e", "process.exit(0)"], { stdio: "ignore" });
    await once(child, "exit");
    assert.equal(isExited(child), true);
  });
});

describe("terminateChild", () => {
  it("beendet einen lauschenden Child und gibt den Port frei", async () => {
    const listener = spawn(
      process.execPath,
      [
        "--input-type=commonjs",
        "-e",
        `
        const http = require("node:http");
        const server = http.createServer((_req, res) => res.end("ok"));
        server.listen(0, "127.0.0.1", () => {
          process.stdout.write(String(server.address().port));
        });
        process.on("SIGTERM", () => server.close(() => process.exit(0)));
        `,
      ],
      {
        stdio: ["ignore", "pipe", "ignore"],
        detached: process.platform !== "win32",
      },
    );

    const [chunk] = await once(listener.stdout, "data");
    const port = Number(String(chunk));
    assert.ok(port > 0);

    await new Promise((resolve, reject) => {
      http
        .get(`http://127.0.0.1:${port}`, (res) => {
          res.resume();
          resolve();
        })
        .on("error", reject);
    });

    const result = await terminateChild(listener, { graceMs: 2_000 });
    assert.equal(result.alreadyExited, false);
    assert.equal(isExited(listener), true);

    await assert.rejects(
      () =>
        new Promise((resolve, reject) => {
          http
            .get(`http://127.0.0.1:${port}`, (res) => {
              res.resume();
              resolve();
            })
            .on("error", reject);
        }),
      /ECONNREFUSED/,
    );
  });

  it("eskaliert zu SIGKILL wenn SIGTERM ignoriert wird", async () => {
    const child = spawnDetached(stubborn);
    await waitReady(child);
    const result = await terminateChild(child, { graceMs: 200 });
    assert.equal(result.forced, true);
    assert.equal(isExited(child), true);
  });
});

describe("createShutdownController", () => {
  it("wartet auf Kinder bevor exitFn läuft", async () => {
    const child = spawnDetached(sleeper);
    await waitReady(child);
    const exits = [];
    const controller = createShutdownController({
      getChildren: () => [child],
      graceMs: 2_000,
      exitFn: (code) => exits.push(code),
    });

    await controller.shutdown(0);
    assert.deepEqual(exits, [0]);
    assert.equal(isExited(child), true);
  });

  it("zweites Abort erzwingt SIGKILL", async () => {
    const signals = [];
    const fakeChild = {
      pid: 424242,
      exitCode: null,
      signalCode: null,
      off() {},
      once(event, cb) {
        if (event === "exit") this._exit = cb;
      },
    };
    const controller = createShutdownController({
      getChildren: () => [fakeChild],
      graceMs: 5_000,
      kill(child, signal) {
        signals.push(signal);
        if (signal === "SIGKILL" && child._exit) {
          child.signalCode = "SIGKILL";
          child._exit();
        }
      },
      exitFn: () => {},
    });

    const first = controller.shutdown(0);
    await controller.shutdown(0);
    await first;
    assert.ok(signals.includes("SIGTERM"));
    assert.ok(signals.includes("SIGKILL"));
  });
});

describe("killProcessTree", () => {
  it("trifft den detached Child", async () => {
    const child = spawnDetached(sleeper);
    await waitReady(child);
    assert.equal(killProcessTree(child, "SIGTERM"), true);
    await once(child, "exit");
    assert.equal(isExited(child), true);
  });
});
