/**
 * Every clickable element carries `data-action` and `data-value`. Modules register
 * handlers by name, so markup never needs inline listeners.
 */
const handlers = new Map();
const beforeAction = [];

export function registerActions(map) {
  for (const [name, handler] of Object.entries(map)) {
    if (handlers.has(name)) throw new Error(`Action "${name}" is registered twice`);
    handlers.set(name, handler);
  }
}

export const hasAction = (name) => handlers.has(name);

export const onBeforeAction = (hook) => beforeAction.push(hook);

export function runAction(name, value, element) {
  const handler = handlers.get(name);
  if (!handler) throw new Error(`Unknown action "${name}"`);
  return handler(value, element);
}

export function listenForActions(root = document) {
  root.addEventListener('click', (event) => {
    const element = event.target.closest('[data-action]');
    // A click leaves no focus in the dock, or the next shortcut would draw a ring there.
    if (event.detail && element?.closest('#dock')) element.blur();
    beforeAction.forEach((hook) => hook(event, element));
    if (element) runAction(element.dataset.action, element.dataset.value, element);
  });
}
