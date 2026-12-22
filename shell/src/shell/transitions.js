import { $, $$ } from '../core/dom.js';
import { timings } from '../core/motion.js';
import { reducedMotion } from '../core/prefs.js';

/** The raised piece under the selected option. It slides, and swells like a drop on the way. */
export function placeThumbs(root) {
  for (const group of $$('.segmented, .tool-group', root)) {
    // A hidden window has no sizes. It is done when the window shows again.
    if (!group.offsetWidth) continue;
    const picked = $('[aria-pressed="true"]', group);
    let thumb = $('.thumb', group);
    group.classList.toggle('has-thumb', Boolean(picked));
    if (!picked) {
      thumb?.remove();
      continue;
    }
    const isNew = !thumb;
    if (isNew) {
      thumb = document.createElement('i');
      thumb.className = 'thumb';
      thumb.dataset.extra = 'thumb';
      group.append(thumb);
    }
    const from = { translate: thumb.style.translate, width: thumb.style.width };
    const to = { translate: `${picked.offsetLeft}px`, width: `${picked.offsetWidth}px` };
    if (from.translate === to.translate && from.width === to.width) continue;
    Object.assign(thumb.style, to);
    if (isNew || reducedMotion()) continue;
    thumb.animate([from, to], timings.glide);
    thumb.animate([{ scale: '1' }, { scale: '1.14 1.24', offset: 0.35 }, { scale: '1' }], {
      duration: 420,
      easing: 'ease-in-out',
    });
  }
}

/** A still copy of the old page, for the moment in which it leaves. */
export function keepOldPage(body) {
  if (reducedMotion() || !body.offsetWidth) return null;
  const old = body.cloneNode(true);
  old.querySelectorAll('[id]:not(svg *)').forEach((node) => node.removeAttribute('id'));
  old.removeAttribute('data-scroll');
  old.removeAttribute('data-part');
  old.inert = true;
  old.dataset.extra = 'page';
  old.classList.add('old-page');
  Object.assign(old.style, {
    left: `${body.offsetLeft}px`,
    top: `${body.offsetTop}px`,
    width: `${body.offsetWidth}px`,
    height: `${body.offsetHeight}px`,
  });
  return { old, scrollTop: body.scrollTop };
}

/** `direction` is 1 or -1 when pages lie next to each other, and 0 when they do not. */
export function turnPage(body, { old, scrollTop }, direction) {
  $$('.old-page', body.parentElement).forEach((node) => node.remove());
  body.after(old);
  old.scrollTop = scrollTop;
  body.getAnimations().forEach((animation) => animation.cancel());
  const side = 100 * direction;
  const leave = direction
    ? [{ transform: 'none' }, { transform: `translateX(${-side}%)` }]
    : [{ opacity: 1 }, { opacity: 0 }];
  const enter = direction
    ? [{ transform: `translateX(${side}%)` }, { transform: 'none' }]
    : [
        { opacity: 0, transform: 'translateY(10px) scale(0.992)' },
        { opacity: 1, transform: 'none' },
      ];
  body.animate(enter, direction ? timings.space : timings.glide);
  old
    .animate(leave, direction ? timings.space : { duration: 130, easing: 'ease-out' })
    .finished.catch(() => {})
    .then(() => old.remove());
}
