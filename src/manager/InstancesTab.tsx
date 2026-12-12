import { useEffect, useState } from "preact/hooks";
import { core } from "../core/api";
import { appearanceSchema, resolveSettings } from "../core/schema";
import type { Config, SettingValue } from "../core/types";
import { widgetsByType } from "../widgets/registry";
import { SettingsForm } from "./SettingsForm";

export function InstancesTab({ config, focus }: { config: Config; focus: string | null }) {
  const [selected, setSelected] = useState<string | null>(focus);
  useEffect(() => {
    if (focus) setSelected(focus);
  }, [focus]);

  const instances = config.instances;
  const current = instances.find((i) => i.id === selected) ?? instances[0];
  const entry = current ? widgetsByType.get(current.type) : undefined;

  const update = (key: string, value: SettingValue) => {
    if (!current) return;
    void core.updateInstanceSettings(current.id, { ...current.settings, [key]: value });
  };

  if (instances.length === 0) {
    return (
      <section>
        <header class="page-header">
          <h1>Mes widgets</h1>
        </header>
        <div class="empty">
          <p>Aucun widget sur le bureau pour l'instant.</p>
          <p class="muted">Ajoutez-en depuis la galerie.</p>
        </div>
      </section>
    );
  }

  return (
    <section class="split">
      <div class="list">
        <header class="page-header">
          <h1>Mes widgets</h1>
        </header>
        {instances.map((i) => {
          const m = widgetsByType.get(i.type)?.manifest;
          return (
            <button
              key={i.id}
              class={`list-item ${current?.id === i.id ? "selected" : ""}`}
              onClick={() => setSelected(i.id)}
            >
              <span class="icon list-icon">{m?.icon ?? ""}</span>
              <span class="list-text">
                <span>{m?.name ?? i.type}</span>
                <span class="muted small">
                  {Math.round(i.w)} × {Math.round(i.h)} · {i.monitor?.replace("\\\\.\\", "") ?? "écran principal"}
                </span>
              </span>
            </button>
          );
        })}
      </div>
      {current && (
        <div class="detail">
          <div class="detail-header">
            <h2>
              <span class="icon">{entry?.manifest.icon}</span> {entry?.manifest.name ?? current.type}
            </h2>
            <div class="detail-actions">
              <button class="btn" onClick={() => void core.duplicateInstance(current.id)}>
                Dupliquer
              </button>
              <button
                class="btn danger"
                onClick={() => {
                  if (confirm("Supprimer ce widget et ses données ?")) void core.removeInstance(current.id);
                }}
              >
                Supprimer
              </button>
            </div>
          </div>
          {entry && Object.keys(entry.manifest.settings).length > 0 && (
            <>
              <h3>Réglages</h3>
              <SettingsForm
                schema={entry.manifest.settings}
                values={resolveSettings(entry.manifest.settings, current.settings)}
                onChange={update}
              />
            </>
          )}
          <h3>Apparence</h3>
          <SettingsForm
            schema={appearanceSchema}
            values={resolveSettings(appearanceSchema, current.settings)}
            onChange={update}
          />
        </div>
      )}
    </section>
  );
}
