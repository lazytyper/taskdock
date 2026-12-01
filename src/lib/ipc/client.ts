import type { IpcError } from "../bindings";

/** Läuft das Frontend in einer Tauri-WebView (und nicht z. B. per `pnpm dev` im Browser)? */
export function isTauri(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

export class IpcClientError extends Error {
  readonly code: IpcError["code"] | "BackendUnavailable";
  readonly field: string | null;

  constructor(code: IpcClientError["code"], message: string, field: string | null = null) {
    super(message);
    this.name = "IpcClientError";
    this.code = code;
    this.field = field;
  }
}

type CommandResult<T> = { status: "ok"; data: T } | { status: "error"; error: IpcError };

/**
 * Führt einen generierten Command aus `bindings.ts` aus und wirft bei einem
 * Backend-Fehler eine `IpcClientError`, z. B. `await call(() => commands.health())`.
 */
export async function call<T>(command: () => Promise<CommandResult<T>>): Promise<T> {
  if (!isTauri()) {
    throw new IpcClientError("BackendUnavailable", "Tauri backend not available");
  }
  const result = await command();
  if (result.status === "error") {
    throw new IpcClientError(result.error.code, result.error.message, result.error.field);
  }
  return result.data;
}

export function errorMessage(err: unknown): string {
  return err instanceof Error ? err.message : String(err);
}
