import { getCurrentWindow } from "@tauri-apps/api/window";
import { render } from "preact";
import "./styles/tokens.css";

const root = document.getElementById("root");
if (!root) throw new Error("missing #root element");
const params = new URLSearchParams(location.search);

// No browser context menu outside text fields: this is an app, not a web page.
if (!import.meta.env.DEV) {
  document.addEventListener("contextmenu", (e) => {
    const t = e.target as HTMLElement | null;
    if (!t?.closest("input, textarea, [contenteditable]")) e.preventDefault();
  });
}

if (params.get("view") === "manager") {
  void import("./manager/Manager").then(({ Manager }) =>
    render(<Manager initialTab={params.get("tab")} initialFocus={params.get("focus")} />, root),
  );
} else {
  // Each widget window selects its instance with ?instance=<id> (label "w-<id>" as a fallback).
  const instance = params.get("instance") ?? getCurrentWindow().label.replace(/^w-/, "");
  void import("./host/WidgetHost").then(({ WidgetHost }) => render(<WidgetHost instanceId={instance} />, root));
}
