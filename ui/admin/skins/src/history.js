// Undo/redo over immutable builder states. Every edit goes through commit(); an edit that
// returns the same state is not recorded. `cap` bounds memory (oldest entries drop).
export function history(first, cap = 200) {
  let past = [];
  let future = [];
  let now = first;
  return {
    get state() { return now; },
    get canUndo() { return past.length > 0; },
    get canRedo() { return future.length > 0; },
    commit(next) {
      if (next === now) return false;
      past = [...past, now].slice(-cap);
      future = [];
      now = next;
      return true;
    },
    undo() {
      if (!past.length) return false;
      future = [now, ...future];
      now = past.at(-1);
      past = past.slice(0, -1);
      return true;
    },
    redo() {
      if (!future.length) return false;
      past = [...past, now];
      [now, ...future] = future;
      return true;
    },
  };
}
