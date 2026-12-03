<script lang="ts">
  import type { Component } from "svelte";
  import ArchiveIcon from "@lucide/svelte/icons/archive";
  import CalendarDays from "@lucide/svelte/icons/calendar-days";
  import Clock from "@lucide/svelte/icons/clock";
  import LinkIcon from "@lucide/svelte/icons/link";
  import ListTodo from "@lucide/svelte/icons/list-todo";
  import NotebookPen from "@lucide/svelte/icons/notebook-pen";
  import SearchIcon from "@lucide/svelte/icons/search";
  import SettingsIcon from "@lucide/svelte/icons/settings";
  import Sun from "@lucide/svelte/icons/sun";
  import ReminderBanner from "../components/calendar/ReminderBanner.svelte";
  import UniversalInputBar from "../components/capture/UniversalInputBar.svelte";
  import TaskRuntime from "../components/tasks/TaskRuntime.svelte";
  import { i18n, m } from "../i18n/index.svelte";
  import GlobalShortcuts from "../keyboard/GlobalShortcuts.svelte";
  import { settings } from "../stores/settings.svelte";
  import { shell, type ViewId } from "../stores/shell.svelte";
  import ArchiveView from "../views/ArchiveView.svelte";
  import CalendarView from "../views/CalendarView.svelte";
  import EventsView from "../views/EventsView.svelte";
  import LinksView from "../views/LinksView.svelte";
  import NotesView from "../views/NotesView.svelte";
  import SearchView from "../views/SearchView.svelte";
  import SettingsView from "../views/SettingsView.svelte";
  import TasksView from "../views/TasksView.svelte";
  import TodayView from "../views/TodayView.svelte";

  interface NavItem {
    id: ViewId;
    label: () => string;
    icon: Component<{ size?: number }>;
    view: Component;
  }

  const primary: NavItem[] = [
    { id: "today", label: m.nav_today, icon: Sun, view: TodayView },
    { id: "tasks", label: m.nav_tasks, icon: ListTodo, view: TasksView },
    { id: "events", label: m.nav_events, icon: Clock, view: EventsView },
    { id: "calendar", label: m.nav_calendar, icon: CalendarDays, view: CalendarView },
    { id: "notes", label: m.nav_notes, icon: NotebookPen, view: NotesView },
    { id: "links", label: m.nav_links, icon: LinkIcon, view: LinksView },
    { id: "search", label: m.nav_search, icon: SearchIcon, view: SearchView },
  ];
  const secondary: NavItem[] = [
    { id: "archive", label: m.nav_archive, icon: ArchiveIcon, view: ArchiveView },
    { id: "settings", label: m.nav_settings, icon: SettingsIcon, view: SettingsView },
  ];

  const compact = $derived(settings.value.window.mode === "sidebar");

  const ActiveView = $derived([...primary, ...secondary].find((item) => item.id === shell.view)?.view ?? TodayView);

  /** Alt+1 … Alt+9 springt direkt zu den Bereichen. */
  function onKeydown(event: KeyboardEvent) {
    if (!event.altKey || event.ctrlKey || event.metaKey) return;
    const index = Number.parseInt(event.key, 10) - 1;
    const item = [...primary, ...secondary][index];
    if (item) {
      event.preventDefault();
      shell.navigate(item.id);
    }
  }
</script>

<svelte:window onkeydown={onKeydown} />
<GlobalShortcuts />

<TaskRuntime />

{#snippet navButton(item: NavItem, index: number)}
  <li>
    <button
      type="button"
      onclick={() => shell.navigate(item.id)}
      aria-current={shell.view === item.id ? "page" : undefined}
      title={`${item.label()} (Alt+${index + 1}${item.id === "calendar" ? ", Ctrl+3" : ""})`}
      class="flex w-full items-center gap-2.5 rounded-lg px-2.5 py-1.5 text-left text-sm transition-colors
        {shell.view === item.id ? 'bg-accent-soft font-medium text-accent' : 'text-fg hover:bg-surface-muted'}"
    >
      <item.icon size={16} />
      {item.label()}
    </button>
  </li>
{/snippet}

<ReminderBanner />

{#key i18n.locale}
  {#if compact}
    <div class="flex h-full min-w-0 flex-col bg-bg text-fg" data-layout="sidebar">
      <nav
        aria-label={m.nav_compact_label()}
        class="flex items-center gap-0.5 border-b border-border bg-surface px-2 py-1.5"
      >
        <span class="mr-1 inline-flex size-6 shrink-0 items-center justify-center rounded-md bg-accent text-xs font-bold text-accent-contrast">T</span>
        <ul class="flex min-w-0 flex-1 items-center justify-between">
          {#each [...primary, ...secondary] as item, i (item.id)}
            <li>
              <button
                type="button"
                onclick={() => shell.navigate(item.id)}
                aria-current={shell.view === item.id ? "page" : undefined}
                aria-label={item.label()}
                title={`${item.label()} (Alt+${i + 1})`}
                class="inline-flex size-8 items-center justify-center rounded-md transition-colors
                  {shell.view === item.id ? 'bg-accent-soft text-accent' : 'text-fg-muted hover:bg-surface-muted hover:text-fg'}"
              >
                <item.icon size={16} />
              </button>
            </li>
          {/each}
        </ul>
      </nav>
      <div class="border-b border-border bg-bg px-3 pt-3">
        <UniversalInputBar />
      </div>
      <main class="min-h-0 flex-1 overflow-y-auto px-3 py-3">
        {#key shell.view}
          <ActiveView />
        {/key}
      </main>
    </div>
  {:else}
  <div class="grid h-full grid-cols-[220px_1fr] bg-bg text-fg">
    <nav aria-label={m.nav_label()} class="flex flex-col border-r border-border bg-surface px-3 py-4">
      <div class="mb-5 flex items-center gap-2 px-2.5">
        <span class="inline-flex size-7 items-center justify-center rounded-lg bg-accent text-sm font-bold text-accent-contrast">T</span>
        <span class="text-base font-semibold">{m.app_name()}</span>
      </div>
      <ul class="flex flex-col gap-0.5">
        {#each primary as item, i (item.id)}{@render navButton(item, i)}{/each}
      </ul>
      <ul class="mt-auto flex flex-col gap-0.5 border-t border-border pt-3">
        {#each secondary as item, i (item.id)}{@render navButton(item, primary.length + i)}{/each}
      </ul>
    </nav>

    <div class="flex min-h-0 min-w-0 flex-col">
      <div class="border-b border-border bg-bg px-6 pt-4">
        <UniversalInputBar />
      </div>
      <main class="min-h-0 flex-1 overflow-y-auto px-6 py-5">
        {#key shell.view}
          <ActiveView />
        {/key}
      </main>
    </div>
  </div>
  {/if}
{/key}
