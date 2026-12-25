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
  leftThird: [0, 0, 0.33, 1],
  middleThird: [0.33, 0, 0.34, 1],
  rightThird: [0.67, 0, 0.33, 1],
  leftTwoThirds: [0, 0, 0.67, 1],
  rightTwoThirds: [0.33, 0, 0.67, 1],
};

/** Arrangements that place several windows at once, front window first. */
export const layouts = {
  fill: ['fill'],
  halves: ['left', 'right'],
  leftAndQuarters: ['left', 'topRight', 'bottomRight'],
  quarters: ['topLeft', 'topRight', 'bottomLeft', 'bottomRight'],
  thirds: ['leftThird', 'middleThird', 'rightThird'],
  wideAndThird: ['leftTwoThirds', 'rightThird'],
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

/**
 * Where the Windows key and an arrow bring a window from its zone, as in Windows. Pressing the same
 * side again makes the window a third and two thirds wide. Besides zones there are "restore",
 * "minimize", and null for nothing.
 */
const ways = {
  left: {
    left: 'leftThird',
    leftThird: 'leftTwoThirds',
    middleThird: 'leftThird',
    right: 'restore',
    rightThird: 'middleThird',
    rightTwoThirds: 'restore',
    top: 'topLeft',
    bottom: 'bottomLeft',
    topRight: 'topLeft',
    bottomRight: 'bottomLeft',
  },
  right: {
    right: 'rightThird',
    rightThird: 'rightTwoThirds',
    middleThird: 'rightThird',
    left: 'restore',
    leftThird: 'middleThird',
    leftTwoThirds: 'restore',
    top: 'topRight',
    bottom: 'bottomRight',
    topLeft: 'topRight',
    bottomLeft: 'bottomRight',
  },
  up: {
    left: 'topLeft',
    right: 'topRight',
    bottomLeft: 'left',
    bottomRight: 'right',
    fill: null,
  },
  down: {
    fill: 'restore',
    top: 'restore',
    left: 'bottomLeft',
    right: 'bottomRight',
    topLeft: 'left',
    topRight: 'right',
    leftThird: 'restore',
    middleThird: 'restore',
    rightThird: 'restore',
    leftTwoThirds: 'restore',
    rightTwoThirds: 'restore',
  },
};
const plain = { left: 'left', right: 'right', up: 'fill', down: 'minimize' };

export const nextZone = (zone, way) =>
  Object.hasOwn(ways[way], zone ?? '') ? ways[way][zone] : plain[way];

const rests = {
  left: 'right',
  leftThird: 'rightTwoThirds',
  leftTwoThirds: 'rightThird',
  right: 'left',
  rightThird: 'leftTwoThirds',
  rightTwoThirds: 'leftThird',
};

/** Two windows fill the screen together: where the other one goes from its zone, or null. */
export function restBeside(zone, other) {
  const rest = Object.hasOwn(rests, zone) ? rests[zone] : null;
  const isBeside =
    rest && Object.hasOwn(rests, other ?? '') && rest.slice(0, 4) === other.slice(0, 4);
  return isBeside && rest !== other ? rest : null;
}
