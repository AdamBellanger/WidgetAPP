import { useEffect, useState } from "preact/hooks";
import { useStored } from "../../core/hooks";
import type { WidgetProps } from "../../core/widget";
import type manifest from "./manifest";
import { call, hueOf, initials, isContactList, METHOD_LABEL, resizePhoto, type Contact, type Method } from "./model";
import "./style.css";

const EMPTY: Contact[] = [];

function Avatar({ c }: { c: Pick<Contact, "name" | "photo"> }) {
  if (c.photo) return <img class="avatar" src={c.photo} alt="" />;
  return (
    <span class="avatar initials" ref={(el) => el?.style.setProperty("--hue", String(hueOf(c.name)))}>
      {initials(c.name)}
    </span>
  );
}

export default function QuickCalls({ instanceId, settings }: WidgetProps<typeof manifest.settings>) {
  const [contacts, setContacts] = useStored(instanceId, "contacts", EMPTY, isContactList, 200);
  const [editing, setEditing] = useState(false);
  const [form, setForm] = useState({
    name: "",
    target: "",
    method: settings.defaultMethod as Method,
    photo: null as string | null,
  });
  const [status, setStatus] = useState<string | null>(null);

  useEffect(() => {
    if (!status) return;
    const t = window.setTimeout(() => setStatus(null), 2500);
    return () => clearTimeout(t);
  }, [status]);

  const start = (c: Contact) => {
    call(c).then(
      () => setStatus(`Appel de ${c.name} via ${METHOD_LABEL[c.method]}…`),
      () => setStatus(`Impossible d'ouvrir ${METHOD_LABEL[c.method]} pour ce numéro`),
    );
  };

  const add = (e: Event) => {
    e.preventDefault();
    if (!form.name.trim() || !form.target.trim()) return;
    const id = `${Date.now().toString(36)}${Math.random().toString(36).slice(2, 6)}`;
    setContacts((l) => [
      ...l,
      { id, name: form.name.trim(), target: form.target.trim(), method: form.method, photo: form.photo },
    ]);
    setForm({ name: "", target: "", method: settings.defaultMethod as Method, photo: null });
  };

  const pickPhoto = async (input: HTMLInputElement) => {
    const file = input.files?.[0];
    if (!file) return;
    try {
      const photo = await resizePhoto(file);
      setForm((f) => ({ ...f, photo }));
    } catch {
      setStatus("Image illisible");
    }
  };

  return (
    <div class="quickcalls">
      <header>
        <span class="title">{settings.title}</span>
        <button
          class="btn-icon"
          title={editing ? "Terminer" : "Modifier les favoris"}
          onClick={() => setEditing((v) => !v)}
        >
          {editing ? "\uE8FB" : "\uE70F"}
        </button>
      </header>

      {contacts.length === 0 && !editing && (
        <button class="empty" onClick={() => setEditing(true)}>
          <span class="icon">{"\uE8FA"}</span>
          Ajouter un favori
        </button>
      )}

      <ul class="grid">
        {contacts.map((c) => (
          <li key={c.id}>
            <button
              class="contact"
              title={editing ? c.name : `Appeler ${c.name} (${METHOD_LABEL[c.method]})`}
              disabled={editing}
              onClick={() => start(c)}
            >
              <Avatar c={c} />
              <span class={`method m-${c.method}`} aria-hidden="true">
                {c.method === "tel" ? "\uE717" : c.method === "teams" ? "T" : "W"}
              </span>
              <span class="name">{c.name}</span>
            </button>
            {editing && (
              <button
                class="remove"
                title={`Retirer ${c.name}`}
                onClick={() => setContacts((l) => l.filter((x) => x.id !== c.id))}
              >
                {"\uE711"}
              </button>
            )}
          </li>
        ))}
      </ul>

      {editing && (
        <form class="add-form" onSubmit={add}>
          <label class="photo-pick" title="Choisir une photo">
            <Avatar c={{ name: form.name || "?", photo: form.photo }} />
            <input type="file" accept="image/*" onChange={(e) => void pickPhoto(e.currentTarget)} />
          </label>
          <div class="fields">
            <input
              type="text"
              placeholder="Nom"
              maxLength={60}
              value={form.name}
              onInput={(e) => setForm({ ...form, name: e.currentTarget.value })}
            />
            <input
              type="text"
              placeholder={form.method === "teams" ? "Numéro ou e-mail Teams" : "Numéro (+33…)"}
              maxLength={60}
              value={form.target}
              onInput={(e) => setForm({ ...form, target: e.currentTarget.value })}
            />
            <div class="row">
              <select
                value={form.method}
                onChange={(e) => setForm({ ...form, method: e.currentTarget.value as Method })}
              >
                {(Object.keys(METHOD_LABEL) as Method[]).map((m) => (
                  <option key={m} value={m}>
                    {METHOD_LABEL[m]}
                  </option>
                ))}
              </select>
              <button type="submit" class="primary">
                Ajouter
              </button>
            </div>
          </div>
        </form>
      )}

      {status && <div class="status">{status}</div>}
    </div>
  );
}
