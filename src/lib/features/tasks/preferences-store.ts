import { writable } from "svelte/store";
import { type TaskPreferences, tasksPreferences, tasksSetPreferences } from "../../ipc";

/** Null until read; the Tasks tab and Preferences share it. */
export const taskPreferences = writable<TaskPreferences | null>(null);
let loaded: Promise<void> | undefined;

export function loadTaskPreferences() {
  loaded ??= tasksPreferences()
    .then((preferences) => taskPreferences.set(preferences))
    .catch((error) => {
      loaded = undefined;
      throw error;
    });
  return loaded;
}

/** Saves `change` over the current preferences; shown only once saved. */
export async function setTaskPreferences(
  current: TaskPreferences,
  change: Partial<TaskPreferences>,
) {
  const next = { ...current, ...change };
  await tasksSetPreferences(next);
  taskPreferences.set(next);
}
