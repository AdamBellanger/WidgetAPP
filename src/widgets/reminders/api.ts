import { invoke } from "@tauri-apps/api/core";

export type Recurrence = "none" | "daily" | "weekly";

/** Times are local wall-clock strings "YYYY-MM-DDTHH:MM:SS" (no time zone, DST-proof). */
export interface Reminder {
  id: string;
  title: string;
  note: string;
  due: string;
  recurrence: Recurrence;
  snoozedUntil: string | null;
  done: boolean;
  lastFired: string | null;
}

declare module "../../core/api" {
  interface AppEvents {
    "reminder://changed": Reminder[];
    "reminder://due": Reminder;
    "reminder://dismissed": string;
  }
}

export const listReminders = () => invoke<Reminder[]>("reminders_list");
export const saveReminder = (reminder: Reminder) => invoke<Reminder>("reminders_upsert", { reminder });
export const deleteReminder = (id: string) => invoke<null>("reminders_delete", { id });
export const dismissReminder = (id: string) => invoke<null>("reminders_dismiss", { id });
export const snoozeReminder = (id: string, minutes: number) => invoke<null>("reminders_snooze", { id, minutes });
