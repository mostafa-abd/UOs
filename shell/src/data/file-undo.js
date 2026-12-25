/**
 * Undo and redo of what was done to files. A step says what changed, by path, and `reverse` in
 * folders.js takes it back and answers with the step for the other direction:
 *
 * { kind: 'moved', from, to }             another name, another folder, or both
 * { kind: 'made', path }                  a new item. Taking it back puts it into the Trash
 * { kind: 'trashed', path, kept }         `kept` is its name in the Trash, and the disk of that
 * { kind: 'removed', path }               a folder that was empty after a move
 * { kind: 'set', path, what, before, after }   a tag, an icon or the like
 *
 * Only this list knows it, so it is gone after the desktop starts again.
 */
const MOST = 40;

const past = [];
const future = [];
/** Two changes at once would mix up their steps. */
let busy = false;

/** Remembers a change. `name` is for the menu, such as “Rename”. */
export function remember(name, steps) {
  if (!steps.length || busy) return;
  past.push({ name, steps });
  if (past.length > MOST) past.shift();
  future.length = 0;
}

export const nextUndo = () => (busy ? null : (past.at(-1)?.name ?? null));
export const nextRedo = () => (busy ? null : (future.at(-1)?.name ?? null));

/**
 * Takes the last change back, or does it again. The steps go backwards, one after the other, and
 * `reverse(step)` does each of them. When one fails, those before it stay done and can be undone.
 * Answers { name, steps, problem }, or null when there is nothing to do.
 */
export async function goBack(again, reverse) {
  const [from, to] = again ? [future, past] : [past, future];
  const entry = busy ? null : from.pop();
  if (!entry) return null;
  busy = true;
  const steps = [];
  let problem = '';
  try {
    for (const step of [...entry.steps].reverse()) steps.push(await reverse(step));
  } catch ({ message }) {
    problem = message;
  } finally {
    busy = false;
  }
  if (steps.length) to.push({ name: entry.name, steps });
  return { name: entry.name, steps, problem };
}

export function forgetHistory() {
  past.length = 0;
  future.length = 0;
}
