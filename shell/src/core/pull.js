/**
 * Two fingers that move sideways on a touchpad, counted from the wheel events they make. The events
 * go on for a moment after the fingers left, and nothing tells when that is, so a pull ends when
 * no event came for PAUSE milliseconds. That is up to the caller, who then calls `end`.
 */
export const PAUSE = 160;
/** In pixels: when it is clear where the fingers go, and when it is far enough. */
const CLEAR = 24;
const ENOUGH = 200;

export const makePull = (canPull) => {
  /** 'open' until it is clear what this is, then 'pull', or 'other' until the next pause. */
  let state = 'open';
  let across = 0;
  let down = 0;
  let way = 0;

  /** Returns { way: -1 | 1, part: 0 to 1, isDone }, or null when it is none of our business. */
  function move(deltaX, deltaY, target) {
    if (state === 'other') return null;
    across += deltaX;
    down += Math.abs(deltaY);
    if (state === 'open') {
      if (Math.max(Math.abs(across), down) < CLEAR) return null;
      way = Math.sign(across);
      state = Math.abs(across) > down * 2 && canPull(way, target) ? 'pull' : 'other';
      if (state === 'other') return null;
    }
    const part = Math.min(1, Math.max(0, (across * way) / ENOUGH));
    if (part === 1) state = 'other';
    return { way, part, isDone: part === 1 };
  }

  function end() {
    state = 'open';
    across = 0;
    down = 0;
  }
  return { move, end };
};

/** Whether something between the pointer and the window can still scroll to this side. */
export function scrollsAside(target, end, way, styleOf = getComputedStyle) {
  for (let node = target; node && node !== end.parentElement; node = node.parentElement) {
    const room = node.scrollWidth - node.clientWidth;
    if (room < 2 || !/auto|scroll/.test(styleOf(node).overflowX)) continue;
    // From right to left the start is 0 and the rest is below it.
    const isTurned = styleOf(node).direction === 'rtl';
    const left = isTurned ? room + node.scrollLeft : node.scrollLeft;
    if (way < 0 ? left > 1 : left < room - 1) return true;
  }
  return false;
}
