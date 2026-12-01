# TaskDock

TaskDock ist ein schneller, ressourcensparender Desktop-Organizer für **Aufgaben, Termine, Notizen und Erinnerungen** – vollständig lokal, ohne Konto und ohne Cloud.

Stack: **Tauri 2** · **Rust** · **SQLite** (rusqlite, WAL, FTS5) · **Svelte 5** + TypeScript + Vite · Tailwind CSS v4 · Paraglide JS (i18n).

> **Status: Grundgerüst (v0.1).** Lauffähig sind App-Shell, Datenbank mit vollständigem Schema und Migrationen, typsichere IPC, Einstellungen, Volltextsuche und eine Live-Vorschau der universellen Eingabezeile. Anlegen und Bearbeiten von Aufgaben, Terminen und Notizen folgt in den nächsten Ausbaustufen (siehe [Roadmap](#roadmap)).

## Datenschutz: offline, keine Telemetrie

- Alle Daten liegen in **einer lokalen SQLite-Datei** im App-Datenverzeichnis des Betriebssystems:
  - Linux: `~/.local/share/io.github.lazytyper.taskdock/taskdock.db`
  - macOS: `~/Library/Application Support/io.github.lazytyper.taskdock/taskdock.db`
  - Windows: `%APPDATA%\io.github.lazytyper.taskdock\taskdock.db`
- TaskDock baut **keine Netzwerkverbindungen** auf: keine Telemetrie, keine Analytics, keine Crash-Reports, kein Auto-Update, keine Web-Fonts oder CDNs. Die Content-Security-Policy erlaubt nur lokale Ressourcen und den Tauri-IPC-Kanal.
- Der Quick-Capture-Parser läuft deterministisch in Rust – kein LLM, keine Cloud-API.
- Vor jeder Schema-Migration einer bestehenden Datenbank legt TaskDock automatisch ein Backup unter `<Datenverzeichnis>/backups/pre-migration-v<alt>-to-v<neu>-<zeit>.db` an.

Netzwerkzugriff wird nur **beim Entwickeln/Bauen** benötigt (npm- und crates.io-Pakete herunterladen). Auch die i18n-Kompilierung (Paraglide) läuft lokal; das Message-Format-Plugin wird aus `node_modules` geladen, nicht von einem CDN.

## Voraussetzungen

| Werkzeug | Version |
|---|---|
| Rust (rustup) | ≥ 1.89 (stable) |
| Node.js | ≥ 20.19 (empfohlen 22 LTS) |
| pnpm | 10.x (`corepack enable` aktiviert die in `package.json` festgelegte Version) |

Dazu die Systembibliotheken für Tauri 2 ([offizielle Liste](https://v2.tauri.app/start/prerequisites/)):

### Linux – Debian / Ubuntu / KDE neon (Primärplattform)

```bash
sudo apt update
sudo apt install -y libwebkit2gtk-4.1-dev build-essential curl wget file \
  libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev
```

Unter Wayland kann es bei manchen GPU-Treibern zu leeren/weißen Fenstern kommen; dann hilft `WEBKIT_DISABLE_DMABUF_RENDERER=1 taskdock`.

Fedora: `sudo dnf install webkit2gtk4.1-devel openssl-devel curl wget file libappindicator-gtk3-devel librsvg2-devel libxdo-devel` und `sudo dnf group install "c-development"`.
Arch: `sudo pacman -S --needed webkit2gtk-4.1 base-devel curl wget file openssl appmenu-gtk-module libappindicator-gtk3 librsvg xdotool`.

### Windows 10/11

- [Microsoft C++ Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) mit „Desktop development with C++“
- WebView2 (in Windows 10 ab 1803 und Windows 11 vorinstalliert)
- Rust mit der MSVC-Toolchain: `rustup default stable-msvc`

### macOS 12+

```bash
xcode-select --install
```

## Installation & Entwicklung

```bash
git clone https://github.com/lazytyper/taskdock.git
cd taskdock
corepack enable          # stellt pnpm bereit
pnpm install             # installiert Frontend-Abhängigkeiten und kompiliert die i18n-Messages
pnpm tauri dev           # startet Vite (Port 1420) und die Desktop-App mit Hot-Reload
```

Nützliche Skripte:

| Befehl | Zweck |
|---|---|
| `pnpm tauri dev` | App im Entwicklungsmodus |
| `pnpm dev` | Nur das Frontend im Browser (ohne Backend; Daten-Ansichten zeigen dann einen Hinweis) |
| `pnpm check` | `svelte-check` + TypeScript (strict) |
| `pnpm test` | Frontend-Unit-Tests (Vitest) |
| `pnpm test:rust` | Rust-Tests für Core, Datenbank, Migrationen und Parser – **ohne** WebKitGTK/Display (`cargo test --no-default-features`) |
| `pnpm bindings` | TypeScript-Bindings `src/lib/bindings.ts` aus den Rust-Commands neu erzeugen (tauri-specta) |
| `pnpm tauri build` | Release-Build inkl. Installationspaketen |

Logging: `TASKDOCK_LOG=debug pnpm tauri dev` (Filter-Syntax von `tracing-subscriber`).

## Release-Build

```bash
pnpm install
pnpm tauri build
```

Die Pakete landen unter `src-tauri/target/release/bundle/`:

| Plattform | Formate | Befehl für einzelne Formate |
|---|---|---|
| Linux | `.deb` (Debian/Ubuntu/KDE neon), `.AppImage`, `.rpm` | `pnpm tauri build --bundles deb` |
| Windows | `.msi` (WiX), `-setup.exe` (NSIS) | `pnpm tauri build --bundles nsis` |
| macOS | `.app`, `.dmg` | `pnpm tauri build --bundles dmg` |

Installation unter Debian/KDE: `sudo apt install ./src-tauri/target/release/bundle/deb/TaskDock_0.1.0_amd64.deb`.

Cross-Compiling wird nicht unterstützt – jedes Zielsystem wird auf (bzw. per CI auf) der jeweiligen Plattform gebaut. Die Builds sind unsigniert; für macOS-Notarisierung und Windows-Code-Signing siehe die [Tauri-Distributionsdoku](https://v2.tauri.app/distribute/).

## Projektstruktur

```text
├── messages/                 # i18n-Quelltexte (de = Primärsprache, en vorbereitet)
├── project.inlang/           # Paraglide-Konfiguration
├── src/                      # Frontend (Svelte 5, Runes, TypeScript strict)
│   ├── app.css               # Tailwind v4 + Design-Tokens (Light/Dark)
│   ├── main.ts
│   ├── lib/
│   │   ├── bindings.ts       # AUTO-GENERIERT (tauri-specta) – nicht manuell bearbeiten
│   │   ├── ipc/              # Fehler-Wrapper um bindings.ts, Event-Listener
│   │   ├── stores/           # Runes-Stores (Settings, Shell, Resource-Helper)
│   │   ├── components/       # UI-Bausteine, Eingabezeile, Listenzeilen
│   │   ├── views/            # Heute, Aufgaben, Termine, Kalender, Notizen, Suche, Archiv, Einstellungen
│   │   ├── windows/          # Top-Level-Shell je Tauri-Fenster
│   │   ├── i18n/             # Paraglide-Anbindung + Datumsformatierung
│   │   └── utils/
│   └── tests/                # Vitest
└── src-tauri/                # Rust-Backend
    ├── capabilities/         # Least-Privilege-Capabilities je Fenster
    ├── migrations/           # Eingebettete SQL-Migrationen (0001_initial_schema.sql)
    └── src/
        ├── commands/         # Dünne IPC-Handler (#[tauri::command] + #[specta::specta])
        ├── desktop/          # App-Start, State-Wiring (später Tray, Fenster, Hotkeys)
        ├── core/             # Domänenkern ohne Tauri-Abhängigkeit (Modelle, Settings, NLP-Parser)
        ├── db/               # DbManager (Writer-Mutex + Read-Pool), Migrator, Repositories
        ├── error.rs          # CoreError → IpcError
        └── events.rs         # domain:changed
```

Architekturprinzipien: Das Frontend kennt kein SQL und ruft ausschließlich generierte, typsichere Commands auf. `core/` und `db/` importieren kein Tauri (per Test erzwungen) und lassen sich daher ohne Display-Server testen. Schreibzugriffe laufen über genau eine Writer-Connection in `BEGIN IMMEDIATE`-Transaktionen, Lesezugriffe über einen Read-Only-Pool (max. 4).

## Sicherheit

- **Minimale Tauri-Capabilities** (`src-tauri/capabilities/main-window.json`): das Hauptfenster darf nur die acht App-Commands aufrufen und Backend-Events abonnieren. Keine Dateisystem-, Shell-, HTTP-, Clipboard- oder Fensterverwaltungsrechte; App-Commands sind über ein App-Manifest in `build.rs` einzeln freigeschaltet.
- Strikte **CSP** ohne Remote-Quellen, `freezePrototype` aktiv, `withGlobalTauri` aus.
- Alle SQL-Abfragen sind **parametrisiert**; Suchanfragen werden vor der Übergabe an FTS5 in sichere Präfix-Terme umgewandelt.
- Datenbank-Integrität: `CHECK`-Constraints, Foreign Keys, Trigger für polymorphe Referenzen, SHA-256-Prüfsummen für angewandte Migrationen.

## Roadmap

Nächste Ausbaustufe (**Aufgabenverwaltung**):

- Commands `create_task`, `update_task`, `complete_task`, `delete_task`, Subtasks, Reorder (Fractional Order)
- `submit_quick_input`: Speichern aus der Eingabezeile inkl. Kategorien/Tags (Upsert) und Erinnerungen
- Aufgabendetail-Ansicht, Erledigen per Klick/Tastatur, Filter nach Kategorie/Tag

Danach: Termine inkl. Wiederholungen (Recurrence-Engine, Zeitzonen), Notiz-Editor (Markdown), Erinnerungen mit OS-Benachrichtigungen, Sidebar- und Quick-Capture-Fenster, System-Tray, globale Hotkeys mit Wayland-Fallback (`taskdock --quick-capture`), automatische Backups und Export (JSON/Markdown/ICS), englische Übersetzung vervollständigen.
