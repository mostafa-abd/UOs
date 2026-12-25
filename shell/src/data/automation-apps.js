/**
 * An automation can stand where an app stands: in the dock, on the desktop, in Search and in Control
 * Center. Its name there is "automation-3".
 */
import { prefs } from '../core/prefs.js';

export const placeIdOf = ({ id }) => `automation-${id}`;

/** The automation behind such a name, or null. */
export function automationOf(placeId) {
  const [, id] = /^automation-(\d+)$/.exec(placeId) ?? [];
  return (id && prefs.automations.find((one) => one.id === Number(id))) || null;
}
