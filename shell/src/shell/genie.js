/**
 * The minimize effect. The window is a picture that is poured through a funnel, one thin
 * row at a time: first the lower edge reaches for the dock, then everything slides down.
 */
const ROW = 2;
const smooth = (t) => t * t * (3 - 2 * t);
const clamp = (t) => Math.min(1, Math.max(0, t));

/** Shape of the window at `time` (0 to 1). `rowAt(y)` gives the left edge and the width. */
export function genieShape(win, target, time) {
  const reach = Math.max(win.height, target.bottom - win.top);
  const bend = smooth(clamp(time / 0.42));
  const slide = smooth(clamp((time - 0.24) / 0.76));
  const length = win.height + (reach - win.height) * bend;
  const top = win.top + reach * slide;
  const shift = target.x - (win.left + win.width / 2);
  return {
    top,
    length,
    bottom: Math.min(target.bottom, top + length),
    rowAt(y) {
      const pull = smooth(clamp((y - win.top) / reach)) * bend;
      const width = win.width + (target.width - win.width) * pull;
      return { left: win.left + win.width / 2 + shift * pull - width / 2, width };
    },
  };
}

/** Plays the effect on a canvas that covers the screen. Resolves when it has ended. */
export function playGenie(canvas, picture, win, target, { reverse = false, duration = 460 } = {}) {
  const ratio = Math.min(devicePixelRatio, 2);
  canvas.width = innerWidth * ratio;
  canvas.height = innerHeight * ratio;
  canvas.hidden = false;
  const context = canvas.getContext('2d');
  const density = picture.height / win.height;

  const draw = (time) => {
    const shape = genieShape(win, target, time);
    context.setTransform(ratio, 0, 0, ratio, 0, 0);
    context.clearRect(0, 0, innerWidth, innerHeight);
    const rows = win.height / shape.length;
    for (let y = shape.top; y < shape.bottom; y += ROW) {
      const { left, width } = shape.rowAt(y);
      const from = (y - shape.top) * rows * density;
      const height = Math.min(ROW * rows * density, picture.height - from);
      // Rows overlap by half a pixel, so no seam shows between them.
      if (height > 0)
        context.drawImage(picture, 0, from, picture.width, height, left, y, width, ROW + 0.5);
    }
  };

  return new Promise((resolve) => {
    let start;
    draw(reverse ? 1 : 0);
    const tick = (now) => {
      start ??= now;
      const time = clamp((now - start) / duration);
      draw(reverse ? 1 - time : time);
      if (time < 1) return requestAnimationFrame(tick);
      resolve();
    };
    requestAnimationFrame(tick);
    // A hidden page gets no frames. The window must not wait for them.
    setTimeout(resolve, duration + 200);
  });
}
