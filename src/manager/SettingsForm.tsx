import type { Field, Schema } from "../core/schema";
import type { SettingValue } from "../core/types";

interface Props {
  schema: Schema;
  values: Record<string, SettingValue>;
  onChange: (key: string, value: SettingValue) => void;
}

const SWATCHES = ["#0a84ff", "#5e5ce6", "#bf5af2", "#ff375f", "#ff9f0a", "#ffd60a", "#30d158", "#64d2ff", "#8e8e93"];

export function ColorPicker({
  value,
  onPick,
  allowInherit,
}: {
  value: string;
  onPick: (v: string) => void;
  allowInherit?: boolean;
}) {
  return (
    <div class="swatches" role="radiogroup">
      {allowInherit && (
        <button
          class={`swatch inherit ${value === "" ? "selected" : ""}`}
          title="Accent global"
          aria-checked={value === ""}
          role="radio"
          onClick={() => onPick("")}
        />
      )}
      {SWATCHES.map((c) => (
        <button
          key={c}
          class={`swatch ${value.toLowerCase() === c ? "selected" : ""}`}
          title={c}
          role="radio"
          aria-checked={value.toLowerCase() === c}
          ref={(el) => el?.style.setProperty("--swatch", c)}
          onClick={() => onPick(c)}
        />
      ))}
      <label class="swatch custom" title="Couleur personnalisée">
        <input type="color" value={value || "#0a84ff"} onInput={(e) => onPick(e.currentTarget.value)} />
      </label>
    </div>
  );
}

function FieldInput({
  field,
  value,
  onChange,
}: {
  field: Field;
  value: SettingValue;
  onChange: (v: SettingValue) => void;
}) {
  switch (field.kind) {
    case "select":
      return (
        <select value={String(value)} onChange={(e) => onChange(e.currentTarget.value)}>
          {field.options.map((o) => (
            <option key={o.value} value={o.value}>
              {o.label}
            </option>
          ))}
        </select>
      );
    case "toggle":
      return (
        <input
          type="checkbox"
          class="switch"
          checked={Boolean(value)}
          onChange={(e) => onChange(e.currentTarget.checked)}
        />
      );
    case "number":
      return (
        <span class="range">
          <input
            type="range"
            min={field.min}
            max={field.max}
            step={field.step ?? 1}
            value={Number(value)}
            onInput={(e) => onChange(Number(e.currentTarget.value))}
          />
          <output>
            {String(value)}
            {field.unit ?? ""}
          </output>
        </span>
      );
    case "color":
      return <ColorPicker value={String(value)} onPick={onChange} allowInherit />;
    case "text":
      return (
        <input
          type="text"
          value={String(value)}
          placeholder={field.placeholder}
          maxLength={field.maxLength}
          onChange={(e) => onChange(e.currentTarget.value)}
        />
      );
  }
}

/** Generic form driven by a widget's settings schema. */
export function SettingsForm({ schema, values, onChange }: Props) {
  return (
    <div class="form">
      {Object.entries(schema).map(([key, field]) => (
        <label key={key} class={`row ${field.kind}`}>
          <span class="row-label">{field.label}</span>
          <FieldInput field={field} value={values[key] ?? field.default} onChange={(v) => onChange(key, v)} />
        </label>
      ))}
    </div>
  );
}
