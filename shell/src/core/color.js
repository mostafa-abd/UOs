/**
 * A color from two sliders. OKLCH keeps every hue equally bright. The brightest shade still gives
 * white text a contrast of 3 to 1 in every hue.
 */
export function colorFrom(hue, shade) {
  const lightness = 0.38 + (Math.min(100, Math.max(0, shade)) / 100) * 0.24;
  return `oklch(${lightness.toFixed(3)} 0.17 ${hue})`;
}

/** How much of the sidebar color covers the wallpaper behind it, in percent. */
export const sidebarCover = (clear) => Math.round(100 - clear * 0.45);

/** How much of the theme color goes into windows and glass, in percent. */
export const tintAmount = (strength) => Math.round(strength * 1.6) / 10;
