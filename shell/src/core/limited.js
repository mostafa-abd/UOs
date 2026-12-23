const wait = (time) => new Promise((resolve) => setTimeout(resolve, time));

/**
 * Sends values that change quickly, such as those of a slider, one after the other and not
 * more often than every `gap` milliseconds. The last one always arrives.
 */
export function limited(send, gap = 100) {
  let busy = false;
  let waiting = null;
  return async (value) => {
    waiting = { value };
    if (busy) return;
    busy = true;
    while (waiting) {
      const next = waiting.value;
      waiting = null;
      await Promise.all([Promise.resolve(send(next)).catch(() => {}), wait(gap)]);
    }
    busy = false;
  };
}
