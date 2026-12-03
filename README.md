# TaskDock

TaskDock ist ein schneller, ressourcensparender Desktop-Organizer für **Aufgaben, Termine, Notizen und Erinnerungen** – vollständig lokal, ohne Konto und ohne Cloud.

Stack: **Tauri 2** · **Rust** · **SQLite** (rusqlite, WAL, FTS5) · **Svelte 5** + TypeScript + Vite · Tailwind CSS v4 · Paraglide JS (i18n).

> **Status: Grundgerüst (v0.1).** Lauffähig sind App-Shell, Datenbank mit vollständigem Schema und Migrationen, typsichere IPC, Einstellungen, globale Volltextsuche mit Filtern, die vollständige [Notizverwaltung](#notizen), die [Aufgabenverwaltung](#aufgaben--eingabezeile) und die universelle Eingabezeile mit lokalem Parser. Termine folgen in der nächsten Ausbaustufe (siehe [Roadmap](#roadmap)).

## Datenschutz: offline, keine Telemetrie

- Alle Daten liegen in **einer lokalen SQLite-Datei** im App-Datenverzeichnis des Betriebssystems:
  - Linux: `~/.local/share/io.github.lazytyper.taskdock/taskdock.db`
  - macOS: `~/Library/Application Support/io.github.lazytyper.taskdock/taskdock.db`
  - Windows: `%APPDATA%\io.github.lazytyper.taskdock\taskdock.db`
- TaskDock baut **keine Netzwerkverbindungen** auf: keine Telemetrie, keine Analytics, keine Crash-Reports, kein Auto-Update, keine Web-Fonts oder CDNs. Die Content-Security-Policy erlaubt nur lokale Ressourcen und den Tauri-IPC-Kanal.
- Der Quick-Capture-Parser läuft deterministisch in Rust – kein LLM, keine Cloud-API.
- Vor jeder Schema-Migration einer bestehenden Datenbank legt TaskDock automatisch ein Backup unter `<Datenverzeichnis>/backups/pre-migration-v<alt>-to-v<neu>-<zeit>.db` an.

Netzwerkzugriff wird nur **beim Entwickeln/Bauen** benötigt (npm- und crates.io-Pakete herunterladen). Auch die i18n-Kompilierung (Paraglide) läuft lokal; das Message-Format-Plugin wird aus `node_modules` geladen, nicht von einem CDN.

## Aufgaben & Eingabezeile

Die **Eingabezeile** (oben, `Strg+K` fokussiert; Kürzel sind [konfigurierbar](#tastenkürzel)) legt Aufgaben, Termine und Notizen aus einem Satz an. Der Parser läuft lokal in Rust (Deutsch und Englisch), zeigt eine Live-Vorschau und erkannte Bestandteile als Chips – ein Klick auf einen Chip wählt die Erkennung ab (durchgestrichen), ein weiterer Klick aktiviert sie wieder. **Enter** speichert, **Esc** bricht ab.

| Eingabe | Ergebnis |
|---|---|
| `Internetrechnung bezahlen` | Aufgabe ohne Termin |
| `Morgen 14:30 Arzttermin` | Aufgabe, morgen 14:30 fällig |
| `Freitag 10 Uhr Telefonat` | Aufgabe, Freitag 10:00 fällig |
| `Jeden Montag 8 Uhr Wochenplanung` | wiederkehrende Aufgabe (nächste Instanz entsteht beim Erledigen) |
| `In 30 Minuten E-Mails überprüfen` | Aufgabe, fällig in 30 Minuten |
| `Notiz: Idee für ein neues Musikvideo` | Notiz |
| `Aufgabe: Softwareprojekt weiterentwickeln #Projekt !hoch` | Aufgabe mit Tag `projekt` und hoher Priorität |

Syntax: `morgen`/`übermorgen`, Wochentage (`Freitag`, `am Montag`, `nächsten Dienstag`, kurze Namen wie `Mo`/`fri` nur mit Zusatz wie `next fri`), `in N Minuten/Stunden/Tagen/Wochen/Monaten`, Datum (`18.05.`, `2027-01-15`), Uhrzeiten (`14:30`, `10 Uhr`, `um 9`), Zeitspannen (`14-15:30 Uhr`, ergibt einen Termin), Wiederholungen (`jeden Montag`, `täglich`, `werktags`, `alle 3 Tage`, `jeden 2. Mittwoch`, `monatlich am 3.`, `every friday`), `#tag`, `@Kategorie`, Priorität (`!hoch`/`!mittel`/`!niedrig`, `!!`), Erinnerung (`~30m`, `~2h`, `~1d`), Präfixe `Aufgabe:`/`Termin:`/`Notiz:` sowie englische Entsprechungen (`tomorrow`, `in 2 hours`). Text in Anführungszeichen bleibt unverändert im Titel.

Aufgabenverwaltung:

- Aufgabenliste mit **Inline-Bearbeitung** (Doppelklick oder `F2` für den Titel, Pfeil rechts für Details: Beschreibung, Datum/Uhrzeit, Priorität, Kategorie, Tags, Erinnerung, Wiederholung, Aufwand, Unteraufgaben – `Strg+Enter` speichert, `Esc` verwirft). Bestehende Aufgaben lassen sich auch in der Eingabezeile bearbeiten (Stift-Symbol „In der Eingabezeile bearbeiten“).
- Filter: Alle, Heute, Morgen, Diese Woche, Überfällig, Ohne Termin, Hohe Priorität, Erledigt. Überfällige Aufgaben sind rot hervorgehoben; die Ansicht „Heute“ zeigt offene (Überfällig / Heute) und eine Sektion „Heute erledigt“ mit Links zu Archiv und Filter „Erledigt“.
- Sortierung „Automatisch“ (angeheftet, Priorität, Termin) oder „Manuell“ mit Drag-and-drop (alternativ `Alt+↑/↓` auf einer fokussierten Aufgabe).
- Anheften, Duplizieren, Archivieren (erledigte/abgebrochene Aufgaben erscheinen im Archiv), Löschen, Unteraufgaben.
- Wiederkehrende Aufgaben (täglich, werktags, wöchentlich, alle 2 Wochen, monatlich, jährlich): Beim Erledigen entsteht die nächste Instanz (Termin-basiert oder ab Erledigung), inklusive Tags, Erinnerungen und offener Unteraufgaben.
- **Rückgängig/Wiederholen** für Aufgabenänderungen (`Strg+Z` / `Strg+Umschalt+Z`, auch über den Hinweis nach einer Aktion; Stapel im Arbeitsspeicher, 100 Schritte).
- Kürzel: `F2` Titel bearbeiten, `Strg+1` Heute, `Strg+2` Aufgaben, `Leertaste` erledigen, `Entf` löschen, `Alt+1…8` Bereiche.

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

Unter Wayland setzt TaskDock automatisch `__NV_DISABLE_EXPLICIT_SYNC=1` und bei erkanntem NVIDIA zusätzlich `WEBKIT_DISABLE_DMABUF_RENDERER=1` (soweit nicht schon gesetzt). Ohne das stirbt WebKitGTK oft still beim WebView-Init; `pnpm tauri:dev` hält Vite getrennt am Leben und erklärt den Absturz. Weitere Fallbacks: `WEBKIT_DISABLE_COMPOSITING_MODE=1`, `TASKDOCK_FORCE_X11=1` oder `GDK_BACKEND=x11`. Automatik abschalten: `TASKDOCK_WEBVIEW_NATIVE=1`.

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
pnpm tauri:dev           # startet Vite (Port 1420) und die Desktop-App mit Hot-Reload
```

Nützliche Skripte:

| Befehl | Zweck |
|---|---|
| `pnpm tauri:dev` | App im Entwicklungsmodus (Vite getrennt; Strg+C beendet Vite und gibt Port 1420 frei) |
| `pnpm tauri dev` | dasselbe ohne den Diagnose-Wrapper |
| `pnpm dev` | Nur das Frontend im Browser (ohne Backend; Daten-Ansichten zeigen dann einen Hinweis) |
| `pnpm check` | `svelte-check` + TypeScript (strict) |
| `pnpm test` | Frontend-Unit-Tests (Vitest) + Dev-Script-Tests |
| `pnpm test:scripts` | Unit-Tests für den `tauri:dev`-Shutdown (Vite/Port) |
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

## Notizen

Bereich **Notizen** (`Strg+4`): zweispaltig mit Liste und Editor.

- **Anlegen, Bearbeiten, Löschen**; Titel und Inhalt werden automatisch gespeichert (Entprellung 400 ms, Änderungen werden zusammengeführt, immer nur ein Speichervorgang gleichzeitig, automatische Wiederholung bei Fehlern, Sofortspeichern beim Wechseln der Notiz, Verlassen der Ansicht oder Ausblenden des Fensters). Der Speicherstatus steht im Editorkopf.
- **Markdown** mit Bearbeiten-, Geteilt- und Vorschau-Modus: Überschriften, Hervorhebungen, Listen, Zitate, Trennlinien, Code (inline und als Block mit Syntaxhervorhebung für u. a. JS/TS, Rust, Python, SQL, JSON, HTML/XML, CSS, Shell) und **Checklisten**, deren Kästchen in der Vorschau anklickbar sind und den Markdown-Text zurückschreiben. `Enter` setzt Listen fort, `Tab`/`Shift+Tab` rückt Listen ein/aus.
- **Links** (`[Text](https://…)` und nackte URLs) öffnen sich im Systembrowser.
- **Kategorie** (inkl. Neuanlage), **Tags**, **Anheften**, **Favoriten**, **Archiv** (archivierte Notizen bleiben durchsuchbar), Erstellt-/Geändert-Datum.
- **Verknüpfungen** mit Aufgaben und Terminen (Auswahl per Suche über vorhandene Einträge; gelöschte Aufgaben/Termine werden automatisch entknüpft).
- Liste: Modus Aktiv/Favoriten/Archiv, Filter nach Kategorie und Tag, Sortierung nach Änderung, Erstellung oder Titel, lokaler Schnellfilter; angeheftete Notizen stehen oben.

## Globale Suche

Bereich **Suche** (`Strg+F` aus jeder Ansicht): Live-Suche während der Eingabe über Aufgaben, Termine und Notizen (FTS5, Präfixsuche, Gewichtung Titel 10 · Inhalt 2,5 · Tags 6). Treffer werden im Titel und im Textausschnitt hervorgehoben. Filter nach Typ und Zeitraum (heute, 7/30/365 Tage, benutzerdefiniert; Termine nach Beginn, sonst nach letzter Änderung), Sortierung nach Relevanz oder Datum, Archiv (archivierte Notizen, erledigte Aufgaben) optional ein- oder ausblenden. `↑`/`↓` wählt einen Treffer, `Enter` oder Klick springt zum Eintrag.

## Tastenkürzel

Alle Kürzel lassen sich unter **Einstellungen → Tastenkürzel** ändern (Klick auf das Kürzel, neue Kombination drücken, `Esc` bricht ab). Doppelt belegte Kombinationen werden erkannt und nicht gespeichert. Die Belegung liegt in den Einstellungen (SQLite).

| Aktion | Standard | Geltung |
| --- | --- | --- |
| Fenster / Sidebar ein- und ausblenden | `Strg+Leertaste` | global (nicht unter Wayland) |
| Schnelleingabe öffnen | `Strg+Alt+Leertaste` | global (nicht unter Wayland) |
| Suche öffnen | `Strg+F` | in der App |
| Eingabezeile fokussieren | `Strg+K` | in der App |
| Neuer Eintrag (Notiz) | `Strg+N` | in der App |
| Zu Heute / Aufgaben / Notizen | `Strg+1` / `Strg+2` / `Strg+4` | in der App |

Fest verdrahtet (nicht konfigurierbar): `Alt+1` … `Alt+8` Bereich wechseln, `F2` Titel bearbeiten, `Strg+S` sofort speichern, `↑`/`↓` in Listen.

## Sidebar-Modus & Desktop-Integration

Unter **Einstellungen → Fenster & System** wählst du zwischen **Normalem Fenster** und **Sidebar** (schmale Leiste am linken oder rechten Bildschirmrand, volle Arbeitsbereichshöhe, kompaktes Layout mit Icon-Navigation und Eingabezeile).

- Einstellbar: Seite, Breite, Monitor (Mehrmonitor), immer im Vordergrund, automatisches Ausblenden bei Fokusverlust (mit kurzer Schonfrist), Einblenden per Mausbewegung an den Bildschirmrand, Fenster beim Schließen in den Tray minimieren.
- Position und Größe des normalen Fensters werden entprellt gespeichert und beim Start wiederhergestellt (liegt der Monitor nicht mehr an, wird das Fenster in den sichtbaren Bereich geschoben); die Sidebar-Breite wird beim Ziehen am Rand übernommen.
- **System-Tray** mit Menü *Öffnen/Ausblenden*, *Schnelleingabe*, *Beenden*; Linksklick blendet ein/aus.
- **Autostart** per Schalter in den Einstellungen (`tauri-plugin-autostart`; Start mit `--autostart`, dann – sofern ein Tray existiert – zunächst im Tray).
- **Schnelleingabe**: eigenes, vorgewärmtes, rahmenloses Fenster (oben mittig) mit der Eingabezeile; `Enter` speichert und schließt, `Esc` oder Fokusverlust schließt.
- **Einzelinstanz** (`tauri-plugin-single-instance`): ein zweiter Start gibt seine Argumente an die laufende Instanz weiter.

### Kommandozeilen-Flags (Wayland-Fallback)

| Flag | Wirkung |
|---|---|
| `taskdock --toggle-sidebar` | Fenster/Sidebar ein-/ausblenden (liegt es verdeckt, wird es zuerst nach vorn geholt) |
| `taskdock --quick-capture` | Schnelleingabe öffnen |
| `taskdock --show-main` | Hauptfenster anzeigen |
| `taskdock --autostart` | wird vom Autostart-Eintrag gesetzt (Start im Tray) |

Unter Wayland lassen sich globale Tastenkürzel nicht portabel durch eine App registrieren. Binde stattdessen in deiner Desktop-Umgebung ein eigenes Kürzel an diese Befehle (KDE: *Systemeinstellungen → Tastatur → Kürzel → Eigene Kürzel*; GNOME: *Einstellungen → Tastatur → Eigene Tastenkürzel*; Sway/Hyprland: `bindsym` bzw. `bind` in der Konfiguration).

### Funktionsmatrix X11 / Wayland

Die App erkennt Sitzung und Fähigkeiten zur Laufzeit (`XDG_SESSION_TYPE`, `WAYLAND_DISPLAY`, `DISPLAY`, `GDK_BACKEND`) und schaltet nicht verfügbare Funktionen ab, statt sie vorzutäuschen; die Einstellungen zeigen den Grund jeweils an.

| Funktion | X11 | Wayland (nativ) | Windows | macOS |
|---|---|---|---|---|
| Sidebar am Rand positionieren | ja | nein – Breite/Höhe werden gesetzt, die Position bestimmt der Compositor | ja | ja |
| Monitorauswahl | ja | nein | ja | ja |
| Position/Größe speichern | ja | nur Größe | ja | ja |
| Immer im Vordergrund | ja | je nach Compositor, nicht garantiert | ja | ja |
| Auto-Ausblenden bei Fokusverlust | ja | ja | ja | ja |
| Einblenden am Bildschirmrand (Maus) | ja | nein | ja | ja |
| Globale Tastenkürzel | ja | nein → CLI-Flags + DE-Kürzel | ja | ja |
| Tray | ja (StatusNotifier) | ja (StatusNotifier) | ja | ja |
| Autostart | ja (XDG-Autostart) | ja | ja | ja |
| Einzelinstanz + CLI-Flags | ja | ja | ja | ja |

Hinweise: **GNOME** zeigt Tray-Symbole nur mit der AppIndicator-Erweiterung; ohne Tray-Host deaktiviert TaskDock den Tray und beendet sich beim Schließen. Unter **Xwayland** (X11-Fenster in einer Wayland-Sitzung) gelten die Wayland-Einschränkungen. Die Windows- und macOS-Pfade sind gekapselt und kompilieren, wurden aber hier nicht auf echter Hardware getestet.

### Troubleshooting: Vite „The service is no longer running“ / `page reload bindings.ts`

Nach `Desktop-Sitzung erkannt display_server=Wayland` bedeutet ein sofortiges `ELIFECYCLE` fast immer: **WebKitGTK ist beim WebView-Init gestorben** (oft ohne Rust-Panic). `page reload src/lib/bindings.ts` kommt vom Dev-Export der IPC-Bindings und ist **kein** Crash-Auslöser; esbuild-Meldungen sind Folgen davon, dass der Tauri-Prozess Vite mitgerissen hat (bei `pnpm tauri:dev` bleibt Vite bewusst getrennt stehen).

**Abbruch:** `Strg+C` / SIGTERM am Wrapper beendet Tauri und Vite (Prozessbaum) und gibt Port **1420** frei – auch wenn die Desktop-App schon abgestürzt ist und nur noch Vite lief. Zweites `Strg+C` erzwingt sofortiges SIGKILL. Port prüfen: `ss -ltnp | grep 1420`.

TaskDock setzt unter Wayland bereits `__NV_DISABLE_EXPLICIT_SYNC=1` und bei NVIDIA `WEBKIT_DISABLE_DMABUF_RENDERER=1`. Wenn es trotzdem scheitert:

```bash
WEBKIT_DISABLE_COMPOSITING_MODE=1 pnpm tauri:dev
TASKDOCK_FORCE_X11=1 pnpm tauri:dev
# oder explizit:
GDK_BACKEND=x11 WEBKIT_DISABLE_DMABUF_RENDERER=1 pnpm tauri:dev
```

## Projektstruktur

```text
├── messages/                 # i18n-Quelltexte (de = Primärsprache, en vorbereitet)
├── project.inlang/           # Paraglide-Konfiguration
├── scripts/                  # tauri:dev-Wrapper (Vite getrennt; sauberer Shutdown/Port)
├── src/                      # Frontend (Svelte 5, Runes, TypeScript strict)
│   ├── app.css               # Tailwind v4 + Design-Tokens (Light/Dark)
│   ├── main.ts
│   ├── lib/
│   │   ├── bindings.ts       # AUTO-GENERIERT (tauri-specta) – nicht manuell bearbeiten
│   │   ├── ipc/              # Fehler-Wrapper um bindings.ts, Event-Listener
│   │   ├── keyboard/         # Kürzel: Akzeleratoren, Aktionen, Keymap
│   │   ├── stores/           # Runes-Stores (Settings, Shell, Desktop, Resource-Helper)
│   │   ├── components/       # UI-Bausteine, Eingabezeile, Listenzeilen
│   │   ├── views/            # Heute, Aufgaben, Termine, Kalender, Notizen, Suche, Archiv, Einstellungen
│   │   ├── windows/          # Top-Level-Shell je Tauri-Fenster
│   │   ├── i18n/             # Paraglide-Anbindung + Datumsformatierung
│   │   └── utils/
│   └── tests/                # Vitest
└── src-tauri/                # Rust-Backend
    ├── capabilities/         # Least-Privilege-Capabilities je Fenster
    ├── migrations/           # Eingebettete SQL-Migrationen (0001_initial_schema.sql, 0002_notes_favorites_links.sql)
    └── src/
        ├── commands/         # Dünne IPC-Handler (#[tauri::command] + #[specta::specta])
        ├── desktop/          # Tauri-Schicht: App-Start, Fenster (windows.rs), Tray, Hotkeys, Plattformerkennung
        ├── core/             # Domänenkern ohne Tauri-Abhängigkeit (Modelle, Settings, NLP-Parser)
        │   └── desktop/      # reine Logik: Fenstergeometrie, Fähigkeitsmatrix, Kürzel, CLI-Flags
        ├── db/               # DbManager (Writer-Mutex + Read-Pool), Migrator, Repositories
        ├── error.rs          # CoreError → IpcError
        └── events.rs         # domain:changed
```

Architekturprinzipien: Das Frontend kennt kein SQL und ruft ausschließlich generierte, typsichere Commands auf. `core/` und `db/` importieren kein Tauri (per Test erzwungen) und lassen sich daher ohne Display-Server testen. Schreibzugriffe laufen über genau eine Writer-Connection in `BEGIN IMMEDIATE`-Transaktionen, Lesezugriffe über einen Read-Only-Pool (max. 4).

## Terminplanung, Kalender und Erinnerungen

- **Termine** (`src-tauri/src/core/events_service.rs`): Titel, Beschreibung, Ort, Beginn/Ende, ganztägig, Farbe, Kategorie, Erinnerung und Wiederholung. Wiederholungen liegen als RFC-5545-Regel in `recurrence_rules`; die Engine (`core/recurrence_engine.rs`) unterstützt `FREQ` (täglich bis jährlich), `INTERVAL`, `COUNT`, `UNTIL`, `BYDAY` (auch mit Ordnungszahl, z. B. `-1FR`), `BYMONTHDAY`, `BYMONTH` und `WKST`.
- **Zeitzonen/DST:** Serien werden in der Wandzeit der IANA-Zeitzone des Termins (`chrono-tz`) expandiert und danach nach UTC aufgelöst; ein 10-Uhr-Termin bleibt über Zeitumstellungen hinweg um 10 Uhr. Lücken (Frühjahr) rücken vor, doppelte Stunden (Herbst) nehmen das erste Vorkommen.
- **Ausnahmen:** Einzelne Instanzen werden als eigener Datensatz (`series_id`, `original_start_at`) abgespalten, der ursprüngliche Slot landet in `exception_dates`. Beim Ändern/Löschen fragt die UI „Nur dieser Termin“ oder „Alle Termine der Serie“ (nicht modal, als Leiste am unteren Rand). „Dieser und folgende“ ist noch nicht umgesetzt.
- **Kalender-UI** (`Strg+3` bzw. `Cmd+3`, in den Einstellungen änderbar): Tag, Woche, Monat und chronologische Liste. Termine lassen sich per Drag-and-drop verschieben (Raster 15 min, Tageswechsel in Woche/Monat), der untere Rand ändert die Dauer, Ziehen auf leerer Fläche legt einen Termin an. Bearbeitet wird in einem Popover am Termin (kein Dialog), in der Liste per Doppelklick/`F2` direkt am Titel. Tastatur im Kalender: `T` heute, `D`/`W`/`M`/`L` Ansicht, `N` neuer Termin, `←`/`→` blättern, `Alt+Pfeile` verschiebt den fokussierten Termin (`Alt+Shift+↑/↓` ändert die Dauer).
- **Erinnerungen** (`core/reminders_service.rs`, `desktop/reminder_worker.rs`): gemeinsame Tabelle `reminders` für Aufgaben und Termine (`item_type`). Der Scheduler ist ein einzelner Thread, der bis zur nächsten fälligen Erinnerung schläft (Condvar mit 60-s-Obergrenze, Wecken bei Änderungen) und keine Datenbank pollt. Fällige Erinnerungen werden als Betriebssystem-Benachrichtigung (`tauri-plugin-notification`) und als Banner in der App gezeigt („Später erinnern“ 10 min/1 h, „Erledigt“). Beim Start werden verpasste Erinnerungen angezeigt. Für Aufgaben genügt `AppCore::set_relative`/`reminders_repo` mit `item_type = task`; Commands: `list_missed_reminders`, `list_pending_reminders`, `snooze_reminder`, `dismiss_reminder`.
- **ICS** (`core/ics.rs`): Export aller Termine (`TZID`, `RRULE`, `EXDATE`, `RECURRENCE-ID`, `VALARM`, ganztägig als `VALUE=DATE`, Zeilenfaltung nach 75 Oktetten) und Import mit Windows-Zeitzonennamen, floating Zeiten (Systemzeitzone), Überschreibungen und Duplikat-Erkennung per `UID`. Nicht unterstützte Regelteile (z. B. `BYSETPOS`) werden als Einzeltermin mit Hinweis importiert. Beispieldateien: `src-tauri/tests/fixtures/`. Datei-Dialoge öffnet das Backend (`tauri-plugin-dialog`); das Frontend braucht dafür keine Plugin-Rechte.

## Sicherheit

- **Minimale Tauri-Capabilities** (`src-tauri/capabilities/main-window.json`, `quick-capture.json`): jedes Fenster darf nur die freigegebenen App-Commands aufrufen und Backend-Events abonnieren. Keine Dateisystem-, Shell-, HTTP-, Clipboard-Rechte (Benachrichtigungen und Datei-Dialoge laufen ausschließlich im Rust-Kern, es gibt keine JS-Plugin-Berechtigungen); Fenster-, Autostart- und Hotkey-Steuerung laufen ausschließlich über eigene Backend-Commands, nicht über Plugin-Permissions im Frontend; App-Commands sind über ein App-Manifest in `build.rs` einzeln freigeschaltet.
- **Externe Links** laufen über `tauri-plugin-opener` mit `opener:allow-open-url`, beschränkt auf `http://`, `https://` und `mailto:`; das Frontend prüft URLs zusätzlich per Allowlist (`src/lib/markdown/url.ts`). Kein `allow-open-path`, kein `allow-reveal-item-in-dir`.
- **Markdown ohne HTML-Injektion**: Notizen werden von einem eigenen Parser in einen Syntaxbaum übersetzt und als Svelte-Komponenten gerendert – kein `{@html}`, kein `innerHTML`. Rohes HTML im Markdown erscheint als Text; `javascript:`-, `data:`- und ähnliche Links werden nicht verlinkt. Die Syntaxhervorhebung erzeugt nur Token-Spans.
- Strikte **CSP** ohne Remote-Quellen, `freezePrototype` aktiv, `withGlobalTauri` aus.
- Alle SQL-Abfragen sind **parametrisiert**; Suchanfragen werden vor der Übergabe an FTS5 in sichere Präfix-Terme umgewandelt.
- Datenbank-Integrität: `CHECK`-Constraints, Foreign Keys, Trigger für polymorphe Referenzen, SHA-256-Prüfsummen für angewandte Migrationen.

## Roadmap

Aufgabenverwaltung und Eingabezeile sind umgesetzt (siehe oben). Offene Punkte dort: Undo für Termine/Notizen.

Sidebar-Modus, Quick-Capture-Fenster, System-Tray, Autostart, globale Hotkeys und der Wayland-Fallback (`taskdock --quick-capture`) sind umgesetzt (siehe [Sidebar-Modus](#sidebar-modus--desktop-integration)).

Danach: automatische Backups und Export (JSON/Markdown/ICS), englische Übersetzung vervollständigen.
