import { getCurrentWindow } from "@tauri-apps/api/window";

export const themes = ["black", "light"];

const bgOf = { black: "#000000", light: "#f5f6f9" };

function initial() {
  const saved = localStorage.getItem("theme");
  return saved === "light" ? "light" : "black";
}

export const theme = $state({ name: initial() });

function paint(name) {
  document.documentElement.dataset.theme = name;
  try {
    getCurrentWindow().setBackgroundColor(bgOf[name]).catch(() => {});
  } catch {}
}

paint(theme.name);

export function setTheme(name) {
  theme.name = name;
  localStorage.setItem("theme", name);
  paint(name);
}
