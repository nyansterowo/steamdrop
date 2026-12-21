import "./app.css";
import "./lib/theme.svelte.js";
import { mount } from "svelte";
import App from "./App.svelte";

const editable = el => el instanceof Element && !!el.closest("input, textarea, [contenteditable=true]");

window.addEventListener("contextmenu", e => editable(e.target) || e.preventDefault(), true);

const keys = (...c) => new Set(c);
const plain = keys("F1", "F3", "F5", "F7", "F12", "BrowserBack", "BrowserForward", "BrowserRefresh", "BrowserSearch");
const withAlt = keys("ArrowLeft", "ArrowRight", "Home");
const withCtrl = keys(
  "KeyR", "KeyP", "KeyS", "KeyU", "KeyG", "KeyJ", "KeyH", "KeyO", "KeyN", "KeyT", "KeyW", "KeyD", "KeyL", "KeyE", "KeyK",
  "Equal", "Minus", "Digit0", "NumpadAdd", "NumpadSubtract", "Numpad0",
);
const withCtrlShift = keys("KeyI", "KeyJ", "KeyC", "KeyR", "KeyN", "KeyO", "KeyB", "Delete");

window.addEventListener(
  "keydown",
  e => {
    const ctrl = e.ctrlKey || e.metaKey;
    const blocked =
      plain.has(e.code) ||
      (e.altKey && withAlt.has(e.code)) ||
      (ctrl && withCtrl.has(e.code)) ||
      (ctrl && e.code === "KeyF" && !editable(e.target)) ||
      (ctrl && e.shiftKey && withCtrlShift.has(e.code));
    if (blocked) e.preventDefault();
  },
  true,
);

window.addEventListener("mouseup", e => (e.button === 3 || e.button === 4) && e.preventDefault(), true);
window.addEventListener("wheel", e => e.ctrlKey && e.preventDefault(), { passive: false, capture: true });
window.addEventListener("dragstart", e => editable(e.target) || e.preventDefault(), true);

mount(App, { target: document.getElementById("app") });
