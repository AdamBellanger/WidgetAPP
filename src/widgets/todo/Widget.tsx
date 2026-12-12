import { useState } from "preact/hooks";
import { useStored } from "../../core/hooks";
import type { WidgetProps } from "../../core/widget";
import type manifest from "./manifest";
import { addTask, isTaskList, removeTask, sortTasks, toggleTask, type Task } from "./model";
import "./style.css";

const EMPTY: Task[] = [];

export default function Todo({ instanceId, settings }: WidgetProps<typeof manifest.settings>) {
  const [tasks, setTasks, loaded] = useStored(instanceId, "tasks", EMPTY, isTaskList, 300);
  const [draft, setDraft] = useState("");
  const remaining = tasks.filter((t) => !t.done).length;
  const visible = sortTasks(settings.hideDone ? tasks.filter((t) => !t.done) : tasks);

  const submit = (e: Event) => {
    e.preventDefault();
    setTasks((l) => addTask(l, draft));
    setDraft("");
  };

  return (
    <div class="todo">
      <header>
        <span class="title">{settings.title}</span>
        <span class="count">{remaining}</span>
      </header>
      <ul>
        {visible.map((t) => (
          <li key={t.id} class={t.done ? "done" : ""}>
            <button
              class="check"
              role="checkbox"
              aria-checked={t.done}
              title={t.done ? "Marquer comme à faire" : "Marquer comme terminée"}
              onClick={() => setTasks((l) => toggleTask(l, t.id))}
            >
              {t.done ? "" : ""}
            </button>
            <span class="text">{t.text}</span>
            <button class="remove btn-icon" title="Supprimer" onClick={() => setTasks((l) => removeTask(l, t.id))}>
              {""}
            </button>
          </li>
        ))}
        {loaded && visible.length === 0 && <li class="empty muted">Rien à faire. Profitez-en !</li>}
      </ul>
      <form onSubmit={submit}>
        <span class="icon plus">{""}</span>
        <input
          type="text"
          value={draft}
          maxLength={500}
          placeholder="Nouvelle tâche"
          onInput={(e) => setDraft(e.currentTarget.value)}
        />
      </form>
    </div>
  );
}
