/** The row of spaces: desktops, and one space for every full screen window. */
let nextId = 2;
let current = 1;
export const MAX_SPACES = 16;
/** `desk` is the desktop of the compositor, where the windows of real apps are. See desks.js. */
export const spaces = [{ id: 1, app: null, desk: 1 }];

export const currentSpace = () => current;
export const spaceIndex = (id) => spaces.findIndex((space) => space.id === id);
export const isDesktop = (id) => spaces.some((space) => space.id === id && !space.app);
export const enterSpace = (id) => (current = id);

/** Adds a desktop at the end, or a full screen space right after the current one. */
export function addSpace(app = null, desk = 1) {
  if (spaces.length >= MAX_SPACES) return null;
  const taken = new Set(spaces.map((space) => space.desk));
  while (taken.has(desk)) desk++;
  const space = { id: nextId++, app, desk: app ? null : desk };
  if (app) spaces.splice(spaceIndex(current) + 1, 0, space);
  else spaces.push(space);
  return space.id;
}

/** Removes a space and returns the desktop that takes over its windows. */
export function removeSpace(id) {
  const index = spaceIndex(id);
  const others = spaces.filter((space) => space.id !== id && !space.app);
  if (index < 0 || !others.length) return null;
  const heir = others.findLast((space) => spaceIndex(space.id) < index) ?? others[0];
  spaces.splice(index, 1);
  if (current === id) current = heir.id;
  return heir.id;
}

export function spaceName(space, appName) {
  if (space.app) return appName(space.app);
  return `Desktop ${spaces.filter((other) => !other.app).indexOf(space) + 1}`;
}
