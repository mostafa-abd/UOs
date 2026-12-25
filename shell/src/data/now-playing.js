/** What Music plays now: { album, playing }. Control Center and the widget show it too. */
const state = { album: null, playing: false };
const listeners = [];

export const nowPlaying = () => state;
export const onMusicChange = (listener) => listeners.push(listener);

export function setPlaying(next) {
  Object.assign(state, next);
  listeners.forEach((listener) => listener());
}
