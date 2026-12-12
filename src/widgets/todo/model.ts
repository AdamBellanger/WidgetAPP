export interface Task {
  id: string;
  text: string;
  done: boolean;
  createdAt: number;
}

export function isTaskList(v: unknown): v is Task[] {
  return (
    Array.isArray(v) &&
    v.every(
      (t: unknown) =>
        typeof t === "object" &&
        t !== null &&
        typeof (t as Task).id === "string" &&
        typeof (t as Task).text === "string" &&
        typeof (t as Task).done === "boolean",
    )
  );
}

export function addTask(list: Task[], text: string, now = Date.now()): Task[] {
  const clean = text.trim().slice(0, 500);
  if (!clean) return list;
  return [
    ...list,
    { id: `${now.toString(36)}${Math.random().toString(36).slice(2, 6)}`, text: clean, done: false, createdAt: now },
  ];
}

export function toggleTask(list: Task[], id: string): Task[] {
  return list.map((t) => (t.id === id ? { ...t, done: !t.done } : t));
}

export function removeTask(list: Task[], id: string): Task[] {
  return list.filter((t) => t.id !== id);
}

/** Open tasks first (oldest first), then done tasks. */
export function sortTasks(list: Task[]): Task[] {
  return [...list].sort((a, b) => Number(a.done) - Number(b.done) || a.createdAt - b.createdAt);
}
