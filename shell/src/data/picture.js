/** How the picture of the displays is changed: numbers for the one table that the graphics use. */

/** What "Restore" puts back, and nothing else. */
export const pictureDefaults = {
  extraBrightness: false,
  screenContrast: 100,
  screenMiddle: 100,
  screenTint: 0,
  screenProfile: '',
  textLook: 'balanced',
  textOrder: 'rgb',
};

export const FULL = 100;
const MOST = 200;

/** The slider ends here. Beyond 100 the lamp cannot go, only the picture. */
export const mostBrightness = ({ extraBrightness }, canChange) =>
  extraBrightness && canChange ? MOST : FULL;

/** `warmth` is what Night Light wants now. Without a lamp to reach, the picture gets darker. */
export const toneOf = (prefs, { warmth, hasLamp }) => ({
  extra: prefs.extraBrightness ? Math.min(100, Math.max(0, prefs.brightness - FULL)) : 0,
  warmth,
  tint: prefs.screenTint,
  contrast: prefs.screenContrast,
  middle: prefs.screenMiddle,
  dim: hasLamp ? 0 : Math.round(Math.max(0, FULL - prefs.brightness) * 0.7),
  invert: Boolean(prefs.invertColors),
});

/** The keys stop once at 100%, so nobody gets beyond it by accident. */
export function brightnessAfter(now, step, most) {
  const next = Math.max(0, Math.min(most, now + step));
  return (now < FULL && next > FULL) || (now > FULL && next < FULL) ? FULL : next;
}

/** What the slider shows after the lamp said how bright it is. */
export const brightnessFrom = (lamp, shown) => (shown > FULL && lamp >= FULL - 1 ? shown : lamp);

export const isNight = (hour) => hour < 6 || hour >= 19;
export function warmthAt({ nightLight, nightWarmth }, hour) {
  const isOn = nightLight === 'on' || (nightLight === 'evening' && isNight(hour));
  return isOn ? nightWarmth : 0;
}

export const textLooks = [
  ['soft', 'Soft'],
  ['balanced', 'Balanced'],
  ['sharp', 'Sharp'],
  ['crisp', 'Very sharp'],
];
/** Only these use red, green and blue for themselves, so only they need the order. */
export const usesColors = (look) => look === 'sharp' || look === 'crisp';
export const textOrders = [
  ['rgb', 'Red, green, blue'],
  ['bgr', 'Blue, green, red'],
  ['vrgb', 'Red above blue'],
  ['vbgr', 'Blue above red'],
];

export const qualities = [
  ['best', 'Best Quality'],
  ['balanced', 'Balanced'],
  ['save', 'Save Power'],
];
/** What a quality means for the desktop. A weak computer keeps its plain surfaces. */
export const settingsFor = (quality, { isWeak }) =>
  quality === 'save'
    ? { reduceGlass: true, extraBrightness: false }
    : { reduceGlass: quality === 'balanced' && isWeak };
