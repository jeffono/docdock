/**
 * The panel work under way: every async action that writes files or what is shown from an answer
 * runs through `run`. A folder or space switch first stops new actions, then `drain`s, so no
 * answer about the folder before arrives after it (decision 0017).
 */
export function createWork() {
  const running = new Set<Promise<unknown>>();
  return {
    run<T>(action: () => Promise<T>): Promise<T> {
      const done = action();
      running.add(done);
      const forget = () => running.delete(done);
      done.then(forget, forget);
      return done;
    },
    /** Resolves once nothing runs, including work started by work that was running. */
    async drain(): Promise<void> {
      while (running.size) await Promise.allSettled([...running]);
    },
  };
}
