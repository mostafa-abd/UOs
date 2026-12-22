import { registerActions } from '../core/actions.js';
import { $, esc } from '../core/dom.js';
import { reducedMotion } from '../core/prefs.js';
import { appName } from '../data/apps.js';
import { closeLayer, closePopovers } from './overlays.js';
import { focusWindow, visibleWindows } from './windows.js';

let open = false;

/** Picks the grid that keeps windows as large as possible. */
export function overviewLayout(boxes, width, height, gap = 36) {
  let best = { scale: 0 };
  for (let columns = 1; columns <= boxes.length; columns++) {
    const rows = Math.ceil(boxes.length / columns);
    const cellWidth = (width - gap * (columns + 1)) / columns;
    const cellHeight = (height - gap * (rows + 1)) / rows;
    const scale = Math.min(
      0.9,
      ...boxes.map((box) => Math.min(cellWidth / box.width, cellHeight / box.height)),
    );
    if (scale > best.scale) best = { scale, columns, rows, cellWidth, cellHeight };
  }
  return boxes.map((box, i) => {
    const row = Math.floor(i / best.columns);
    const inRow = row === best.rows - 1 ? boxes.length - row * best.columns : best.columns;
    const offset = (width - inRow * best.cellWidth - (inRow + 1) * gap) / 2;
    return {
      scale: best.scale,
      x: offset + gap + (i % best.columns) * (best.cellWidth + gap) + best.cellWidth / 2,
      y: gap + row * (best.cellHeight + gap) + best.cellHeight / 2,
    };
  });
}

export function closeOverview(pick) {
  if (!open) return;
  open = false;
  document.body.classList.remove('overview');
  $('#overview-labels').innerHTML = '';
  for (const [, win] of visibleWindows()) win.element.style.transform = '';
  const done = () => !open && document.body.classList.remove('overview-moving');
  setTimeout(done, reducedMotion() ? 0 : 340);
  if (pick) focusWindow(pick);
}

function openOverview() {
  if (open) return closeOverview();
  closePopovers();
  closeLayer();
  const shown = visibleWindows().sort((a, b) => a[1].element.offsetLeft - b[1].element.offsetLeft);
  open = true;
  document.body.classList.add('overview', 'overview-moving');
  if (!shown.length) {
    $('#overview-labels').innerHTML = '<p>No open windows</p>';
    return;
  }
  const boxes = shown.map(([, win]) => ({
    x: win.element.offsetLeft,
    y: win.element.offsetTop,
    width: win.element.offsetWidth,
    height: win.element.offsetHeight,
  }));
  const top = 44;
  const layout = overviewLayout(boxes, innerWidth, innerHeight - top - 110);
  $('#overview-labels').innerHTML = shown
    .map(([id], i) => {
      const spot = layout[i];
      return `<span style="left:${spot.x}px;top:${spot.y + top + (boxes[i].height * spot.scale) / 2 + 8}px">${esc(appName(id))}</span>`;
    })
    .join('');
  shown.forEach(([, win], i) => {
    const { x, y, scale } = layout[i];
    const box = boxes[i];
    win.element.style.transform = `translate(${x - box.x - box.width / 2}px, ${y + top - box.y - box.height / 2}px) scale(${scale})`;
  });
}

export function initMissionControl() {
  registerActions({ 'mission-control': openOverview });
  // Capture first, so a click picks a window instead of pressing something in it.
  document.addEventListener(
    'click',
    (event) => {
      if (!open || event.target.closest('#dock, #menu-bar, .popover')) return;
      event.stopPropagation();
      event.preventDefault();
      closeOverview(event.target.closest('.window')?.dataset.window);
    },
    true,
  );
  document.addEventListener(
    'pointerdown',
    (event) => open && event.target.closest('.window') && event.stopPropagation(),
    true,
  );
  document.addEventListener('keydown', (event) => {
    if (event.key === 'F3' || (event.ctrlKey && event.key === 'ArrowUp')) {
      event.preventDefault();
      openOverview();
    } else if (event.key === 'Escape') closeOverview();
  });
}
