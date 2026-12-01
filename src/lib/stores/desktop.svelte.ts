import { commands, type DesktopStatus_Serialize as DesktopStatus, type MonitorGeom_Serialize as MonitorGeom } from "../bindings";
import { call, errorMessage, isTauri } from "../ipc/client";

/** Laufzeitstatus der Desktop-Integration (Sitzungsart, Fähigkeiten, Tray, Kürzel-Registrierung). */
export class DesktopStore {
  status = $state<DesktopStatus | null>(null);
  monitors = $state<MonitorGeom[]>([]);
  /** `null`: unbekannt oder nicht ermittelbar. */
  autostart = $state<boolean | null>(null);
  error = $state<string | null>(null);

  async load(): Promise<void> {
    if (!isTauri()) return;
    try {
      const [status, monitors, autostart] = await Promise.all([
        call(() => commands.getDesktopStatus()),
        call(() => commands.listMonitors()),
        call(() => commands.getAutostart()),
      ]);
      this.status = status;
      this.monitors = monitors;
      this.autostart = autostart;
      this.error = null;
    } catch (err) {
      this.error = errorMessage(err);
    }
  }

  async setAutostart(enabled: boolean): Promise<void> {
    try {
      this.autostart = await call(() => commands.setAutostart(enabled));
      this.error = null;
    } catch (err) {
      this.error = errorMessage(err);
      this.autostart = await call(() => commands.getAutostart()).catch(() => null);
    }
  }
}

export const desktop = new DesktopStore();
