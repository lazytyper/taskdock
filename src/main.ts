import "./app.css";
import { mount } from "svelte";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { isTauri } from "./lib/ipc/client";
import { settings } from "./lib/stores/settings.svelte";
import MainWorkspace from "./lib/windows/MainWorkspace.svelte";
import QuickCapture from "./lib/windows/QuickCapture.svelte";

settings.init();

const target = document.getElementById("app");
if (!target) throw new Error("#app fehlt in index.html");

const label = isTauri() ? getCurrentWindow().label : "main";

export default mount(label === "quick-capture" ? QuickCapture : MainWorkspace, { target });
