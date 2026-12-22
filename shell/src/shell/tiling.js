/** Window zones as fractions of the free desktop area: [x, y, width, height]. */
export const zones = {
  left: [0, 0, 0.5, 1],
  right: [0.5, 0, 0.5, 1],
  top: [0, 0, 1, 0.5],
  bottom: [0, 0.5, 1, 0.5],
  fill: [0, 0, 1, 1],
  topLeft: [0, 0, 0.5, 0.5],
  topRight: [0.5, 0, 0.5, 0.5],
  bottomLeft: [0, 0.5, 0.5, 0.5],
  bottomRight: [0.5, 0.5, 0.5, 0.5],
};

/** Arrangements that place several windows at once, front window first. */
export const layouts = {
  fill: ['fill'],
  halves: ['left', 'right'],
  leftAndQuarters: ['left', 'topRight', 'bottomRight'],
  quarters: ['topLeft', 'topRight', 'bottomLeft', 'bottomRight'],
};

export function zoneRect(zone, area, gap = 8) {
  const [x, y, w, h] = zones[zone];
  const left = area.x + gap + x * (area.width - gap);
  const top = area.y + gap + y * (area.height - gap);
  return {
    x: Math.round(left),
    y: Math.round(top),
    width: Math.round(w * (area.width - gap) - gap),
    height: Math.round(h * (area.height - gap) - gap),
  };
}

/** The zone under the pointer when a window is dragged to a screen edge. */
export function zoneAt(px, py, area, reach = 10) {
  const right = area.x + area.width;
  const nearLeft = px <= area.x + reach;
  const nearRight = px >= right - reach;
  if (nearLeft || nearRight) {
    const side = nearLeft ? 'Left' : 'Right';
    if (py < area.y + area.height * 0.2) return `top${side}`;
    if (py > area.y + area.height * 0.8) return `bottom${side}`;
    return side.toLowerCase();
  }
  return py <= area.y + 2 ? 'fill' : null;
}
