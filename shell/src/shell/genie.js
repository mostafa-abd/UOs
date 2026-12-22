/**
 * The minimize effect. The window stretches to the dock, its sides close into a
 * funnel, then it slides down through the funnel. Only transform and clip-path are
 * animated, so the page is never laid out again.
 */
const STEPS = 18;
const SIDE_POINTS = 14;
const ease = (t) => t * t * (3 - 2 * t);
const clamp = (t) => Math.min(1, Math.max(0, t));

export function genieFrames(win, target) {
  const reach = Math.max(win.height, target.bottom - win.top);
  const shift = target.x - (win.left + win.width / 2);
  const frames = [];

  for (let step = 0; step <= STEPS; step++) {
    const time = step / STEPS;
    const funnel = ease(clamp(time / 0.45));
    const slide = ease(clamp((time - 0.3) / 0.7));
    const stretch = 1 + (reach / win.height - 1) * funnel;
    const drop = reach * slide;
    const visible = 1 - slide;
    const left = [];
    const right = [];

    for (let i = 0; i <= SIDE_POINTS; i++) {
      const local = (i / SIDE_POINTS) * visible;
      const onScreen = clamp((local * win.height * stretch + drop) / reach);
      const width = win.width + (target.width - win.width) * ease(onScreen) * funnel;
      const half = (width / win.width) * 50;
      const y = `${(local * 100).toFixed(2)}%`;
      left.unshift(`${(50 - half).toFixed(2)}% ${y}`);
      right.push(`${(50 + half).toFixed(2)}% ${y}`);
    }

    const lean = (shift * funnel) / reach;
    frames.push({
      offset: time,
      transformOrigin: '50% 0',
      transform: `matrix(1, 0, ${lean * stretch}, ${stretch}, ${lean * drop}, ${drop})`,
      clipPath: `polygon(${[...right, ...left].join(',')})`,
      opacity: time > 0.94 ? 0 : 1,
    });
  }
  return frames;
}
