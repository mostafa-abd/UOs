/** When the desktop is dark, and which wallpaper comes next. Plain data, see shell/look.js. */

const DAY = 86_400_000;
const NEW_CENTURY = 2_451_545;
const EPOCH = 2_440_587.5;
const turn = Math.PI / 180;
const sin = (degrees) => Math.sin(degrees * turn);
const cos = (degrees) => Math.cos(degrees * turn);

/**
 * Sunrise and sunset of a day at a place, to about two minutes, by the sunrise equation. Near the
 * poles there is a time without one of them: then `never` is "up" or "down", where the sun stays.
 */
export function sunTimes(date, { lat, lon }) {
  const noon = new Date(date.getFullYear(), date.getMonth(), date.getDate(), 12).getTime();
  const day = Math.round(noon / DAY + EPOCH - NEW_CENTURY + lon / 360) - lon / 360;
  const anomaly = (357.5291 + 0.98560028 * day) % 360;
  const center = 1.9148 * sin(anomaly) + 0.02 * sin(2 * anomaly) + 0.0003 * sin(3 * anomaly);
  const longitude = (anomaly + center + 282.9372) % 360;
  const transit = day + 0.0053 * sin(anomaly) - 0.0069 * sin(2 * longitude);
  const height = sin(longitude) * sin(23.44);
  const angle = (sin(-0.833) - sin(lat) * height) / (cos(lat) * Math.sqrt(1 - height ** 2));
  if (Math.abs(angle) > 1) return { never: angle > 0 ? 'down' : 'up' };
  const half = Math.acos(angle) / turn / 360;
  const at = (days) => new Date((days + NEW_CENTURY - EPOCH) * DAY);
  return { rise: at(transit - half), set: at(transit + half) };
}

export const minutesOf = (text) => {
  const [hours, minutes] = String(text).split(':').map(Number);
  return hours * 60 + minutes || 0;
};

/** Whether a time of the day lies between two others, also over midnight. */
export function isBetween(from, to, now) {
  const [start, end] = [minutesOf(from), minutesOf(to)];
  const at = now.getHours() * 60 + now.getMinutes();
  return start <= end ? at >= start && at < end : at >= start || at < end;
}

/** The next time that the clock shows one of these two. */
export function nextChange(from, to, now) {
  const at = [from, to].map((text) => {
    const minutes = minutesOf(text);
    const day = new Date(now.getFullYear(), now.getMonth(), now.getDate(), 0, minutes);
    if (day <= now) day.setDate(day.getDate() + 1);
    return day.getTime();
  });
  return Math.min(...at);
}

/** `when` is "evening", "sun" or "own". Without a city the sun has no times, so evening counts. */
export function isDarkTime({ when, from, to, place }, now = new Date()) {
  if (when === 'own') return isBetween(from, to, now);
  if (when === 'sun' && place) {
    const { rise, set, never } = sunTimes(now, place);
    return never ? never === 'down' : now < rise || now >= set;
  }
  return isBetween('19:00', '06:00', now);
}

export const darkTimes = (prefs) => ({
  when: prefs.lookWhen,
  from: prefs.lookFrom,
  to: prefs.lookTo,
  place: prefs.weatherPlace,
});

/** Another one than now, by chance. */
export function nextOf(list, now, random = Math.random) {
  const others = list.filter((one) => one !== now);
  return others[Math.floor(random() * others.length)] ?? null;
}

/** In minutes. "0" keeps the picture. */
export const wallpaperTimes = [
  ['0', 'Never'],
  ['5', 'Every 5 minutes'],
  ['30', 'Every 30 minutes'],
  ['60', 'Every hour'],
  ['1440', 'Every day'],
];

export const isDue = (every, last, now = Date.now()) =>
  Number(every) > 0 && (now - last >= Number(every) * 60_000 || last > now);

export const isPicture = (name) => /\.(jpe?g|png|webp|avif|gif|bmp)$/i.test(name);
