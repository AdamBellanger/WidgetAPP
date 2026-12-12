import { useEffect, useState } from "preact/hooks";
import { subscribe } from "../../core/api";
import { useClock } from "../../core/hooks";
import { fromLocalInput, toLocalInput } from "../../core/time";
import type { WidgetProps } from "../../core/widget";
import {
  deleteReminder,
  dismissReminder,
  listReminders,
  saveReminder,
  snoozeReminder,
  type Recurrence,
  type Reminder,
} from "./api";
import { defaultDue, nextFire, parseWallClock, RECURRENCE_LABEL, toWallClock, whenLabel } from "./format";
import type manifest from "./manifest";
import "./style.css";

interface Draft {
  id: string;
  title: string;
  note: string;
  due: string; // datetime-local value
  recurrence: Recurrence;
}

function toDraft(r: Reminder | null, now: Date): Draft {
  if (!r) return { id: "", title: "", note: "", due: toLocalInput(defaultDue(now)), recurrence: "none" };
  const due = parseWallClock(r.due) ?? defaultDue(now);
  return { id: r.id, title: r.title, note: r.note, due: toLocalInput(due), recurrence: r.recurrence };
}

export default function Reminders({ settings, active }: WidgetProps<typeof manifest.settings>) {
  const [list, setList] = useState<Reminder[]>([]);
  const [due, setDue] = useState<Reminder[]>([]);
  const [draft, setDraft] = useState<Draft | null>(null);
  const [error, setError] = useState<string | null>(null);
  // Labels like "Aujourd'hui"/"Demain" only need a refresh once a minute.
  const now = useClock("minute", active);

  useEffect(() => {
    const offChanged = subscribe("reminder://changed", setList);
    const offDue = subscribe("reminder://due", (r) => setDue((d) => [...d.filter((x) => x.id !== r.id), r]));
    // Handled elsewhere (toast button or another reminders widget): drop the banner.
    const offDismissed = subscribe("reminder://dismissed", (id) => setDue((d) => d.filter((x) => x.id !== id)));
    void listReminders().then(setList);
    return () => {
      offChanged();
      offDue();
      offDismissed();
    };
  }, []);

  const drop = (id: string) => setDue((d) => d.filter((x) => x.id !== id));
  // Rust closes the toast and broadcasts "reminder://dismissed" to every widget.
  const dismiss = (id: string) => {
    drop(id);
    void dismissReminder(id);
  };
  const snooze = (id: string, minutes: number) => {
    drop(id);
    void snoozeReminder(id, minutes);
  };

  const submit = async (e: Event) => {
    e.preventDefault();
    if (!draft) return;
    const date = fromLocalInput(draft.due);
    if (!draft.title.trim() || !date) {
      setError("Indiquez un titre et une date.");
      return;
    }
    try {
      await saveReminder({
        id: draft.id,
        title: draft.title,
        note: draft.note,
        due: toWallClock(date),
        recurrence: draft.recurrence,
        snoozedUntil: null,
        done: false,
        lastFired: null,
      });
      setDraft(null);
      setError(null);
    } catch {
      setError("Enregistrement impossible.");
    }
  };

  const visible = list.filter((r) => settings.showDone || !r.done);

  return (
    <div class="reminders">
      <header>
        <span class="title">Rappels</span>
        {!draft && (
          <button class="btn-icon add" title="Nouveau rappel" onClick={() => setDraft(toDraft(null, new Date()))}>
            {""}
          </button>
        )}
      </header>

      {due.map((r) => (
        <div key={r.id} class="due-banner" role="alert">
          <div class="due-text">
            <span class="icon">{""}</span>
            <strong>{r.title}</strong>
          </div>
          <div class="due-actions">
            <button onClick={() => snooze(r.id, 5)}>5 min</button>
            <button onClick={() => snooze(r.id, 10)}>10 min</button>
            <button class="ok" onClick={() => dismiss(r.id)}>
              OK
            </button>
          </div>
        </div>
      ))}

      {draft ? (
        <form class="editor" onSubmit={(e) => void submit(e)}>
          <input
            type="text"
            placeholder="Titre du rappel"
            maxLength={200}
            value={draft.title}
            autoFocus
            onInput={(e) => setDraft({ ...draft, title: e.currentTarget.value })}
          />
          <input
            type="datetime-local"
            value={draft.due}
            required
            onInput={(e) => setDraft({ ...draft, due: e.currentTarget.value })}
          />
          <select
            value={draft.recurrence}
            onChange={(e) => setDraft({ ...draft, recurrence: e.currentTarget.value as Recurrence })}
          >
            {(Object.keys(RECURRENCE_LABEL) as Recurrence[]).map((k) => (
              <option key={k} value={k}>
                {RECURRENCE_LABEL[k]}
              </option>
            ))}
          </select>
          <input
            type="text"
            placeholder="Note (facultatif)"
            maxLength={1000}
            value={draft.note}
            onInput={(e) => setDraft({ ...draft, note: e.currentTarget.value })}
          />
          {error && <p class="error">{error}</p>}
          <div class="editor-actions">
            {draft.id && (
              <button
                type="button"
                class="danger"
                onClick={() => {
                  void deleteReminder(draft.id);
                  setDraft(null);
                }}
              >
                Supprimer
              </button>
            )}
            <span class="spacer" />
            <button type="button" onClick={() => setDraft(null)}>
              Annuler
            </button>
            <button type="submit" class="primary">
              Enregistrer
            </button>
          </div>
        </form>
      ) : (
        <ul>
          {visible.map((r) => {
            const when = nextFire(r);
            return (
              <li key={r.id} class={r.done ? "done" : ""}>
                <button class="item" onClick={() => setDraft(toDraft(r, new Date()))}>
                  <span class="item-title">{r.title}</span>
                  <span class="item-when">
                    {r.snoozedUntil && <span class="icon">{""} </span>}
                    {when ? whenLabel(when, now) : ""}
                    {r.recurrence !== "none" && (
                      <span class="badge" title={RECURRENCE_LABEL[r.recurrence]}>
                        {""} {r.recurrence === "daily" ? "jour" : "semaine"}
                      </span>
                    )}
                  </span>
                </button>
              </li>
            );
          })}
          {visible.length === 0 && <li class="empty muted">Aucun rappel à venir</li>}
        </ul>
      )}
    </div>
  );
}
