import { describe, expect, it } from "vitest";
import { addTask, isTaskList, removeTask, sortTasks, toggleTask } from "./model";

describe("todo model", () => {
  it("adds trimmed tasks and ignores blanks", () => {
    let l = addTask([], "  Acheter du pain ", 1);
    l = addTask(l, "   ", 2);
    expect(l).toHaveLength(1);
    expect(l[0]?.text).toBe("Acheter du pain");
  });
  it("toggles, removes and sorts", () => {
    let l = addTask(addTask([], "a", 1), "b", 2);
    const [a, b] = l;
    l = toggleTask(l, a?.id ?? "");
    expect(sortTasks(l).map((t) => t.text)).toEqual(["b", "a"]);
    l = removeTask(l, b?.id ?? "");
    expect(l.map((t) => t.text)).toEqual(["a"]);
  });
  it("validates stored data", () => {
    expect(isTaskList([{ id: "1", text: "x", done: false, createdAt: 0 }])).toBe(true);
    expect(isTaskList([{ id: 1, text: "x", done: false }])).toBe(false);
    expect(isTaskList("nope")).toBe(false);
  });
});
