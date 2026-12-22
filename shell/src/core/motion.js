/**
 * Spring motion. A spring is described by `duration` (seconds, how quick it feels) and
 * `bounce` (0 = none, 1 = endless). Unlike a fixed curve it has no visible end, which is
 * what makes movement feel physical.
 */
export const springs = {
  window: { duration: 0.34, bounce: 0.12 },
  glide: { duration: 0.42, bounce: 0.06 },
  overview: { duration: 0.46, bounce: 0.04 },
  space: { duration: 0.5, bounce: 0 },
  panel: { duration: 0.36, bounce: 0.2 },
  bouncy: { duration: 0.5, bounce: 0.34 },
};

const constants = ({ duration, bounce }) => ({
  omega: (2 * Math.PI) / duration,
  ratio: Math.min(1, 1 - bounce),
});

/** Position at `time` seconds of a spring that travels from 0 to 1. */
export function springAt(spring, time) {
  const { omega, ratio } = constants(spring);
  const decay = Math.exp(-ratio * omega * time);
  if (ratio === 1) return 1 - decay * (1 + omega * time);
  const damped = omega * Math.sqrt(1 - ratio ** 2);
  return (
    1 - decay * (Math.cos(damped * time) + ((ratio * omega) / damped) * Math.sin(damped * time))
  );
}

/** Seconds until the spring stays within 0.2% of its goal. */
export function settleTime(spring) {
  let last = 0;
  for (let time = 0; time < 4; time += 0.01) {
    if (Math.abs(1 - springAt(spring, time)) > 0.002) last = time;
  }
  return last + 0.01;
}

/** The same spring as a CSS duration and a `linear()` easing, which runs off the main thread. */
export function toTiming(spring, points = 36) {
  const total = settleTime(spring);
  const stops = Array.from({ length: points + 1 }, (_, i) =>
    i === points ? 1 : Number(springAt(spring, (i / points) * total).toFixed(4)),
  );
  return { duration: Math.round(total * 1000), easing: `linear(${stops.join(',')})` };
}

export const timings = Object.fromEntries(
  Object.entries(springs).map(([name, spring]) => [name, toTiming(spring)]),
);

/** Style sheets read the springs as `--spring-window` and `--time-window`. */
export function publishTimings(style) {
  for (const [name, { duration, easing }] of Object.entries(timings)) {
    style.setProperty(`--spring-${name}`, easing);
    style.setProperty(`--time-${name}`, `${duration}ms`);
  }
}

/** A value that can change its goal at any moment and keeps its speed when it does. */
export class SpringValue {
  #frame = 0;
  #last = 0;
  #velocity = 0;
  #limit = 0;

  constructor(value, spring, onChange, onRest = () => {}) {
    Object.assign(this, { value, target: value, spring, onChange, onRest });
  }

  get moving() {
    return this.#frame !== 0;
  }

  /** Moves by `seconds`, in small steps so that a slow frame cannot blow it up. */
  advance(seconds) {
    const { omega, ratio } = constants(this.spring);
    for (let left = seconds; left > 0; left -= 0.004) {
      const step = Math.min(0.004, left);
      const pull = omega ** 2 * (this.target - this.value) - 2 * ratio * omega * this.#velocity;
      this.#velocity += pull * step;
      this.value += this.#velocity * step;
    }
    const done = Math.abs(this.target - this.value) < 0.0006 && Math.abs(this.#velocity) < 0.01;
    if (done) this.jump(this.target);
    return done;
  }

  jump(value) {
    this.value = this.target = value;
    this.#velocity = 0;
  }

  to(target) {
    this.target = target;
    // A hidden page draws no frames, and the goal must be reached all the same.
    clearTimeout(this.#limit);
    this.#limit = setTimeout(() => this.stop(target), settleTime(this.spring) * 1000 + 500);
    if (this.moving) return;
    this.#last = performance.now();
    const tick = (now) => {
      const done = this.advance(Math.min(0.05, Math.max(0, now - this.#last) / 1000));
      this.#last = now;
      this.#frame = done ? 0 : requestAnimationFrame(tick);
      this.onChange(this.value);
      if (done) this.#rest();
    };
    this.#frame = requestAnimationFrame(tick);
  }

  /** Holds still at `value`, while something else moves it. */
  pause(value) {
    cancelAnimationFrame(this.#frame);
    clearTimeout(this.#limit);
    this.#frame = 0;
    this.jump(value);
    this.onChange(value);
  }

  stop(value) {
    cancelAnimationFrame(this.#frame);
    this.#frame = 0;
    this.jump(value);
    this.onChange(value);
    this.#rest();
  }

  #rest() {
    clearTimeout(this.#limit);
    this.onRest();
  }
}
