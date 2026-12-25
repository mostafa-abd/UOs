/** A player without sound for the prototype. It answers the same requests as the one of the system. */

export function pretendPlayer(tell, secondsOf) {
  let list = [];
  let at = 0;
  let paused = false;
  let start = 0;
  let begun = 0;
  let shuffle = false;
  let repeat = 'off';
  let timer = null;

  const position = () => start + (paused ? 0 : (Date.now() - begun) / 1000);
  function say() {
    const name = list[at];
    const duration = name ? secondsOf(name) : 0;
    clearTimeout(timer);
    if (name && !paused) timer = setTimeout(end, Math.max(0, duration - position()) * 1000);
    tell(
      name
        ? {
            ...{ open: true, kind: 'music', name, title: '', artist: '', paused, speed: 1 },
            ...{ position: position(), duration, list, from: 1, count: list.length, at: at + 1 },
            ...{ shuffle, repeat },
          }
        : null,
    );
  }
  const jump = (seconds) => {
    start = seconds;
    begun = Date.now();
  };
  function go(to) {
    at = to;
    jump(0);
    say();
  }
  function end() {
    if (repeat === 'one') return go(at);
    if (at + 1 < list.length) return go(at + 1);
    if (repeat === 'all') return go(0);
    list = [];
    say();
  }
  const mix = (rest) =>
    rest
      .map((path) => [Math.random(), path])
      .sort(([a], [b]) => a - b)
      .map(([, path]) => path);

  const acts = {
    'play-pause'() {
      jump(position());
      paused = !paused;
      say();
    },
    next: () => (at + 1 < list.length ? go(at + 1) : null),
    previous: () => go(position() > 5 ? at : Math.max(0, at - 1)),
    stop() {
      list = [];
      say();
    },
    shuffle() {
      shuffle = !shuffle;
      if (shuffle) [list, at] = [[list[at], ...mix(list.filter((_, one) => one !== at))], 0];
      say();
    },
  };
  const requests = {
    'player.queue'(paths, first, _, more = {}) {
      shuffle = more.shuffle ?? shuffle;
      repeat = more.repeat ?? repeat;
      list = shuffle ? [paths[first], ...mix(paths.filter((_, one) => one !== first))] : [...paths];
      paused = false;
      go(shuffle ? 0 : first);
    },
    'player.add'(paths, isNext) {
      if (!list.length) return requests['player.queue'](paths, 0);
      list = isNext ? list.toSpliced(at + 1, 0, ...paths) : [...list, ...paths];
      say();
    },
    'player.list'(what, from, to) {
      if (what === 'play') return go(from);
      const [path] = list.splice(from, 1);
      if (what === 'move') list.splice(to, 0, path);
      if (from === at) {
        if (what === 'move') at = to;
        else return go(Math.min(at, list.length - 1));
      } else {
        if (from < at) at -= 1;
        if (what === 'move' && to <= at) at += 1;
      }
      say();
    },
    'player.repeat'(how) {
      repeat = how;
      say();
    },
    'player.seek'(seconds) {
      jump(seconds);
      say();
    },
    'player.run': (id) => acts[id]?.(),
    'playing.act': (id) => acts[id]?.(),
    'player.show': () => {},
  };
  return async (name, ...args) => requests[name](...args);
}
