import { useState } from "preact/hooks";
import { core } from "../core/api";
import type { Config } from "../core/types";
import { widgets } from "../widgets/registry";

const STARTER = ["clock", "calendar", "weather", "music"];

export function Gallery({ config }: { config: Config }) {
  const [added, setAdded] = useState<string | null>(null);

  const add = async (type: string) => {
    const e = widgets.find((w) => w.manifest.id === type);
    if (!e) return;
    await core.addInstance(type, e.manifest.size.default.w, e.manifest.size.default.h);
    setAdded(e.manifest.name);
    window.setTimeout(() => setAdded(null), 2200);
  };

  const finishOnboarding = async (withStarter: boolean) => {
    if (withStarter) {
      for (const t of STARTER) if (widgets.some((w) => w.manifest.id === t)) await add(t);
    }
    await core.updateGlobal({ ...config.global, onboarded: true });
  };

  return (
    <section>
      <header class="page-header">
        <h1>Galerie</h1>
        <p class="muted">Ajoutez autant de widgets que vous voulez, plusieurs fois le même si besoin.</p>
      </header>

      {!config.global.onboarded && (
        <div class="banner">
          <div>
            <strong>Bienvenue dans DeskWidgets</strong>
            <p class="muted">
              Commencez avec une horloge, un calendrier, la météo et la musique, ou partez d'un bureau vide. Les widgets
              se déplacent en mode édition (<kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>E</kbd>).
            </p>
          </div>
          <div class="banner-actions">
            <button class="btn" onClick={() => void finishOnboarding(false)}>
              Bureau vide
            </button>
            <button class="btn primary" onClick={() => void finishOnboarding(true)}>
              Ensemble de départ
            </button>
          </div>
        </div>
      )}

      <div class="gallery">
        {widgets.map(({ manifest }) => (
          <article key={manifest.id} class="card">
            <div class="card-icon icon">{manifest.icon}</div>
            <h2>{manifest.name}</h2>
            <p class="muted">{manifest.description}</p>
            <div class="card-footer">
              <span class="muted small">
                {manifest.size.default.w} × {manifest.size.default.h}
              </span>
              <button class="btn primary" onClick={() => void add(manifest.id)}>
                Ajouter
              </button>
            </div>
          </article>
        ))}
      </div>
      {added && <div class="toast">« {added} » ajouté au bureau</div>}
    </section>
  );
}
