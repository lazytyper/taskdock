import "./app.css";
import { mount } from "svelte";
import { settings } from "./lib/stores/settings.svelte";
import MainWorkspace from "./lib/windows/MainWorkspace.svelte";

// Weitere Fenster (`sidebar`, `quick-capture`) werden später anhand ihres
// Tauri-Window-Labels hier eingehängt.
settings.init();

const target = document.getElementById("app");
if (!target) throw new Error("#app fehlt in index.html");

export default mount(MainWorkspace, { target });
