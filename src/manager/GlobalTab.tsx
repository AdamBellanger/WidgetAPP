import { core } from "../core/api";
import type { Config, GlobalSettings, Runtime, ThemeMode } from "../core/types";
import { ColorPicker } from "./SettingsForm";

const THEMES: { value: ThemeMode; label: string }[] = [
  { value: "system", label: "Système" },
  { value: "dark", label: "Verre sombre" },
  { value: "light", label: "Verre clair" },
];

export function GlobalTab({ config, runtime }: { config: Config; runtime: Runtime }) {
  const g = config.global;
  const set = <K extends keyof GlobalSettings>(key: K, value: GlobalSettings[K]) =>
    void core.updateGlobal({ ...g, [key]: value });

  return (
    <section>
      <header class="page-header">
        <h1>Réglages</h1>
      </header>

      <h3>Apparence</h3>
      <div class="form">
        <div class="row">
          <span class="row-label">Thème</span>
          <div class="segmented">
            {THEMES.map((t) => (
              <button key={t.value} class={g.theme === t.value ? "selected" : ""} onClick={() => set("theme", t.value)}>
                {t.label}
              </button>
            ))}
          </div>
        </div>
        <div class="row">
          <span class="row-label">Couleur d'accent</span>
          <ColorPicker value={g.accent} onPick={(v) => set("accent", v)} />
        </div>
      </div>

      <h3>Bureau</h3>
      <div class="form">
        <label class="row">
          <span class="row-label">
            Mode édition
            <span class="hint">Glisser, redimensionner, dupliquer, supprimer · Ctrl+Alt+E</span>
          </span>
          <input
            type="checkbox"
            class="switch"
            checked={runtime.editMode}
            onChange={(e) => void core.setEditMode(e.currentTarget.checked)}
          />
        </label>
        <label class="row">
          <span class="row-label">Masquer tous les widgets</span>
          <input
            type="checkbox"
            class="switch"
            checked={runtime.hidden}
            onChange={(e) => void core.setHidden(e.currentTarget.checked)}
          />
        </label>
        <label class="row">
          <span class="row-label">
            Grille magnétique
            <span class="hint">Pas d'aimantation en mode édition</span>
          </span>
          <span class="range">
            <input
              type="range"
              min={5}
              max={60}
              step={5}
              value={g.gridSize}
              onChange={(e) => set("gridSize", Number(e.currentTarget.value))}
            />
            <output>{g.gridSize} px</output>
          </span>
        </label>
        <label class="row">
          <span class="row-label">
            Épingler au bureau
            <span class="hint">Les widgets restent visibles après « Afficher le bureau » (Win+D)</span>
          </span>
          <input
            type="checkbox"
            class="switch"
            checked={g.pinToDesktop}
            onChange={(e) => set("pinToDesktop", e.currentTarget.checked)}
          />
        </label>
      </div>

      <h3>Comportement</h3>
      <div class="form">
        <label class="row">
          <span class="row-label">Lancer au démarrage de Windows</span>
          <input
            type="checkbox"
            class="switch"
            checked={g.autostart}
            onChange={(e) => set("autostart", e.currentTarget.checked)}
          />
        </label>
        <label class="row">
          <span class="row-label">
            Mode jeu
            <span class="hint">Masque et met en pause les widgets quand une application est en plein écran</span>
          </span>
          <input
            type="checkbox"
            class="switch"
            checked={g.gameMode}
            onChange={(e) => set("gameMode", e.currentTarget.checked)}
          />
        </label>
      </div>

      <h3>Expérimental</h3>
      <div class="form">
        <label class="row">
          <span class="row-label">
            Flou acrylique réel
            <span class="hint">Effet Windows derrière les widgets. Voir docs/DECISIONS.md pour les limites.</span>
          </span>
          <input
            type="checkbox"
            class="switch"
            checked={g.experimentalAcrylic}
            onChange={(e) => set("experimentalAcrylic", e.currentTarget.checked)}
          />
        </label>
      </div>

      <div class="footer-actions">
        <button class="btn danger" onClick={() => void core.quit()}>
          Quitter DeskWidgets
        </button>
      </div>
    </section>
  );
}
