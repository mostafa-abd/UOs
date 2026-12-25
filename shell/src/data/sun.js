/** When the sun rises and sets at a place, by the usual equation. It is right to about 2 minutes. */
const DAY = 86_400_000;
/** Noon of January 1, 2000 in UTC, from which these formulas count the days. */
const START = Date.UTC(2000, 0, 1, 12);
const rad = (degrees) => (degrees * Math.PI) / 180;
const deg = (radians) => (radians * 180) / Math.PI;
/** The sun is seen a little longer because air bends its light. */
const HORIZON = -0.833;

/** { noon, rise, set }, or { noon, always: "day" | "night" } far in the north or south. */
export function sunTimes({ lat, lon }, now = new Date()) {
  const middle = Math.round((now - START) / DAY + lon / 360) - lon / 360;
  const anomaly = rad((357.5291 + 0.98560028 * middle) % 360);
  const center =
    1.9148 * Math.sin(anomaly) + 0.02 * Math.sin(2 * anomaly) + 0.0003 * Math.sin(3 * anomaly);
  const length = rad((deg(anomaly) + center + 180 + 102.9372) % 360);
  const noon = middle + 0.0053 * Math.sin(anomaly) - 0.0069 * Math.sin(2 * length);
  const tilt = Math.asin(Math.sin(length) * Math.sin(rad(23.4397)));
  const half =
    (Math.sin(rad(HORIZON)) - Math.sin(rad(lat)) * Math.sin(tilt)) /
    (Math.cos(rad(lat)) * Math.cos(tilt));
  const at = (days) => new Date(START + days * DAY);
  if (half < -1 || half > 1) return { noon: at(noon), always: half < -1 ? 'day' : 'night' };
  const arc = deg(Math.acos(half)) / 360;
  return { noon: at(noon), rise: at(noon - arc), set: at(noon + arc) };
}
