/** What happens with a message, by the settings. Plain data, so it is tested without a screen. */
import { isAllowed, modesOf } from '../data/focus-modes.js';

/** What the user can choose for each app. */
export const ways = { banner: 'Banner', quiet: 'Only in Notification Center', off: 'Off' };

/** "banner" shows it, "keep" only puts it into Notification Center, "drop" forgets it. */
export function wayOf(notice, { prefs, isLocked, focus = prefs.focus && modesOf({})[0] }) {
  const way = prefs.noticeApps[notice.key] ?? 'banner';
  if (way === 'off') return 'drop';
  // Something that only counts now, such as the volume in a player, is not worth keeping.
  const rest = notice.passing ? 'drop' : 'keep';
  if (way === 'quiet' || !prefs.notices || isLocked) return rest;
  if (focus && !isAllowed(notice, focus)) return rest;
  return 'banner';
}

/** The messages of each app together, as [key, messages]. The app that spoke last comes first. */
export function byApp(notices) {
  const groups = new Map();
  for (const notice of notices) {
    if (!groups.has(notice.key)) groups.set(notice.key, []);
    groups.get(notice.key).push(notice);
  }
  return [...groups];
}

/** How many seconds a banner stays, or null when it waits for the user. */
export const secondsOf = (notice, prefs) =>
  notice.urgent || notice.time === 0 || !Number(prefs.noticeSeconds)
    ? null
    : Number(prefs.noticeSeconds);

const parts = (color) => [1, 3, 5].map((at) => Number.parseInt(color.slice(at, at + 2), 16));

/** The background of a banner: its color, how much of it covers what is behind, and the text. */
export function lookOf(prefs, isDark, solid = prefs.reduceGlass) {
  const dark = { tint: [28, 28, 31], dark: true };
  const light = { tint: [255, 255, 255], dark: false };
  const cover = solid ? 1 : 1 - Math.min(100, Math.max(0, prefs.noticeClear)) / 125;
  if (prefs.noticeLook === 'own') {
    const tint = /^#[0-9a-f]{6}$/i.test(prefs.noticeColor)
      ? parts(prefs.noticeColor)
      : [10, 122, 255];
    // White text needs a color that is not too bright.
    const [red, green, blue] = tint.map((part) => (part / 255) ** 2.2);
    return { tint, cover, dark: 0.2126 * red + 0.7152 * green + 0.0722 * blue < 0.4 };
  }
  const isDarkNow = prefs.noticeLook === 'glass' ? isDark : prefs.noticeLook === 'dark';
  return { ...(isDarkNow ? dark : light), cover };
}

/** "now", "5 min", "2 h", "3 d". */
export function ago(time, now = Date.now()) {
  const minutes = Math.floor(Math.max(0, now - time) / 60_000);
  if (minutes < 1) return 'now';
  if (minutes < 60) return `${minutes} min`;
  return minutes < 1440 ? `${Math.floor(minutes / 60)} h` : `${Math.floor(minutes / 1440)} d`;
}
