/**
 * A second click on the name of a file that is already chosen gives it another name, when it is no
 * double click. Anything that happens in between takes that back.
 */
const WAIT = 500;
/** A finger or a mouse that moved further was dragging. */
const NEAR = 4;

/** `isAlone(ref)` says whether only this item is chosen, in front. `rename(ref)` starts it. */
export function initSlowClick({ isAlone, rename }) {
  let pressed = null;
  let timer = 0;
  const forget = () => (clearTimeout(timer), (pressed = null));

  const press = (event) => {
    forget();
    const held = event.ctrlKey || event.shiftKey || event.altKey || event.metaKey;
    // In the list, the name stands in a cell with the icon.
    const name = event.target.closest?.('[data-ref] > span:not(.name-cell), .name-cell > span');
    const ref = name?.closest('[data-ref]').dataset.ref;
    if (ref && !event.button && event.pointerType !== 'touch' && !held && isAlone(ref))
      pressed = { ref, x: event.clientX, y: event.clientY };
  };
  const onClick = ({ detail, clientX, clientY }) => {
    if (!pressed) return;
    const { ref, x, y } = pressed;
    const isNear = Math.hypot(clientX - x, clientY - y) <= NEAR;
    forget();
    if (detail === 1 && isNear) timer = setTimeout(() => isAlone(ref) && rename(ref), WAIT);
  };
  // Before anything else sees the press, because the press itself brings a window to the front.
  document.addEventListener('pointerdown', press, true);
  document.addEventListener('click', onClick, true);
  document.addEventListener('keydown', forget, true);
  document.addEventListener('wheel', forget, { capture: true, passive: true });
}
