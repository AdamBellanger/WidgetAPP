import { useEffect, useState } from "preact/hooks";
import { subscribe } from "../core/api";
import { useConfig, useRuntime } from "../core/hooks";
import { applyTheme } from "../core/theme";
import { Gallery } from "./Gallery";
import { GlobalTab } from "./GlobalTab";
import { InstancesTab } from "./InstancesTab";
import "./manager.css";

type Tab = "gallery" | "widgets" | "settings" | "about";

const TABS: { id: Tab; label: string; icon: string }[] = [
  { id: "gallery", label: "Galerie", icon: "" },
  { id: "widgets", label: "Mes widgets", icon: "" },
  { id: "settings", label: "Réglages", icon: "" },
  { id: "about", label: "À propos", icon: "" },
];

function asTab(v: string | null | undefined): Tab | null {
  return TABS.some((t) => t.id === v) ? (v as Tab) : null;
}

export function Manager({ initialTab, initialFocus }: { initialTab: string | null; initialFocus: string | null }) {
  const config = useConfig();
  const runtime = useRuntime();
  const [tab, setTab] = useState<Tab>(asTab(initialTab) ?? (initialFocus ? "widgets" : "gallery"));
  const [focus, setFocus] = useState<string | null>(initialFocus);
  const [themeTick, setThemeTick] = useState(0);

  useEffect(
    () =>
      subscribe("manager://navigate", (p) => {
        const t = asTab(p.tab) ?? (p.focus ? "widgets" : null);
        if (t) setTab(t);
        if (p.focus) setFocus(p.focus);
      }),
    [],
  );

  useEffect(() => {
    const mq = window.matchMedia("(prefers-color-scheme: light)");
    const on = () => setThemeTick((n) => n + 1);
    mq.addEventListener("change", on);
    return () => mq.removeEventListener("change", on);
  }, []);

  useEffect(() => {
    if (config) applyTheme(config.global);
  }, [config, themeTick]);

  if (!config) return null;

  return (
    <div class="manager">
      <nav class="sidebar">
        <div class="brand">
          <span class="brand-mark icon">{""}</span>
          DeskWidgets
        </div>
        {TABS.map((t) => (
          <button key={t.id} class={`nav-item ${tab === t.id ? "selected" : ""}`} onClick={() => setTab(t.id)}>
            <span class="icon">{t.icon}</span>
            {t.label}
            {t.id === "widgets" && <span class="badge">{config.instances.length}</span>}
          </button>
        ))}
        <div class="sidebar-footer">
          {runtime.suspended && <p class="muted small">Widgets en pause (application plein écran)</p>}
        </div>
      </nav>
      <main class="page">
        {tab === "gallery" && <Gallery config={config} />}
        {tab === "widgets" && <InstancesTab config={config} focus={focus} />}
        {tab === "settings" && <GlobalTab config={config} runtime={runtime} />}
        {tab === "about" && <About />}
      </main>
    </div>
  );
}

function About() {
  return (
    <section class="about">
      <header class="page-header">
        <h1>À propos</h1>
      </header>
      <p>
        <strong>DeskWidgets</strong> {__APP_VERSION__}
      </p>
      <p class="muted">
        Widgets de bureau légers pour Windows. Aucun compte, aucun serveur, aucune télémétrie : vos données restent dans
        %APPDATA%\com.deskwidgets.app.
      </p>
      <h3>Raccourcis</h3>
      <ul>
        <li>
          <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>E</kbd> : activer ou quitter le mode édition
        </li>
        <li>Clic sur l'icône de la zone de notification : ouvrir ce gestionnaire</li>
      </ul>
      <h3>Données externes</h3>
      <p class="muted">
        Météo : Open-Meteo (sans clé, sans compte). Musique : contrôles média de Windows. Rien d'autre ne quitte votre
        PC.
      </p>
    </section>
  );
}
