/**
 * While files are dragged, what the pointer rests on opens: a folder, another tab, or the way back.
 * So files can be carried to a folder that is not on the screen yet, as on a Mac and in Windows.
 */
import { runAction } from '../core/actions.js';
import { showWindow } from '../shell/windows.js';

const REST = 850;
const WAYS =
  '[data-of="files"] :is(.tab-strip .tab[aria-selected="false"], [data-action="files:back"]:enabled, [data-action="files:forward"]:enabled)';

/** `enter(place, node)` opens a folder, and `after()` hears that something else is on the screen. */
export function makeSpring({ enter, after }) {
  let timer = 0;
  let node = null;
  const leave = () => {
    clearTimeout(timer);
    node?.classList.remove('rested-on');
    node = null;
  };
  return {
    leave,
    /** Hears at every move where the pointer is, and which folder is there: { place, node }. */
    over({ clientX, clientY }, folder) {
      const way = document.elementFromPoint(clientX, clientY)?.closest(WAYS);
      const next = way ?? folder?.node ?? null;
      if (next === node) return;
      leave();
      if (!next) return;
      node = next;
      node.classList.add('rested-on');
      timer = setTimeout(() => {
        leave();
        if (way) {
          showWindow(way.closest('.window').dataset.window);
          runAction(way.dataset.action, way.dataset.value);
        } else enter(folder.place, folder.node);
        after();
      }, REST);
    },
  };
}
