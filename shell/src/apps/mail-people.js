/** Mail knows the people in Contacts: it completes addresses, and adds the sender of a letter. */
import { esc } from '../core/dom.js';
import { addressesFor, contacts, loadContacts, personWithMail } from '../data/contacts.js';
import { hueOf, initialsOf, written } from '../data/mail.js';
import { avatar } from '../art/icons.js';
import { addContextMenu } from '../shell/context-menu.js';
import { item } from '../shell/menu.js';

const FIELDS = '.compose :is([name="to"], [name="cc"], [name="bcc"]), .event-form [name="invite"]';
let list = null;
let found = [];
let chosen = 0;
let field = null;

/** The address that is being typed: what stands before the last comma outside of quotes stays. */
export function lastAddress(text) {
  let [at, isQuoted] = [0, false];
  for (let index = 0; index < text.length; index++) {
    if (text[index] === '"') isQuoted = !isQuoted;
    else if ((text[index] === ',' || text[index] === ';') && !isQuoted) at = index + 1;
  }
  return [text.slice(0, at), text.slice(at).trim()];
}

function close() {
  list?.remove();
  list = null;
  field?.removeAttribute('aria-expanded');
}

function draw() {
  if (!found.length || document.activeElement !== field) return close();
  list ??= document.body.appendChild(
    Object.assign(document.createElement('div'), { className: 'mail-people glass thick' }),
  );
  list.setAttribute('role', 'listbox');
  list.innerHTML = found
    .map(
      ({ name, address }, at) =>
        `<button type="button" role="option" data-person="${at}" aria-selected="${at === chosen}">${avatar(esc(initialsOf(name || address)), hueOf(name || address))}<span><b dir="auto">${esc(name || address)}</b>${name ? `<small>${esc(address)}</small>` : ''}</span></button>`,
    )
    .join('');
  const { left, bottom, width } = field.getBoundingClientRect();
  Object.assign(list.style, {
    left: `${left}px`,
    top: `${bottom + 4}px`,
    width: `${Math.min(360, width)}px`,
  });
  field.setAttribute('aria-expanded', 'true');
}

function take(at) {
  const [before] = lastAddress(field.value);
  field.value = `${before}${before && !before.endsWith(' ') ? ' ' : ''}${written(found[at])}, `;
  field.dispatchEvent(new Event('input', { bubbles: true }));
  close();
}

async function look(target) {
  field = target;
  await loadContacts().catch(() => {});
  if (document.activeElement !== target) return;
  found = addressesFor(contacts(), lastAddress(target.value)[1]);
  chosen = 0;
  draw();
}

export function initMailPeople() {
  document.addEventListener('input', ({ target }) => target.matches?.(FIELDS) && look(target));
  document.addEventListener('focusout', ({ target }) => target === field && close());
  document.addEventListener('scroll', close, true);
  document.addEventListener(
    'keydown',
    (event) => {
      if (!list || event.target !== field) return;
      const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
      if (step) chosen = (chosen + step + found.length) % found.length;
      else if (event.key === 'Enter' || event.key === 'Tab') take(chosen);
      else if (event.key === 'Escape') close();
      else return;
      event.preventDefault();
      event.stopPropagation();
      if (step) draw();
    },
    true,
  );
  // Before the field loses the keyboard.
  document.addEventListener('pointerdown', (event) => {
    const button = event.target.closest?.('.mail-people [data-person]');
    if (!button) return;
    event.preventDefault();
    take(Number(button.dataset.person));
  });
  addContextMenu('.letter header[data-from]', ({ dataset }) => {
    const { name, address } = JSON.parse(dataset.from);
    if (!address) return '';
    loadContacts().catch(() => {});
    const person = personWithMail(address);
    const at = name.lastIndexOf(' ');
    const about = {
      first: at < 0 ? name : name.slice(0, at),
      last: at < 0 ? '' : name.slice(at + 1),
      mails: [{ kind: 'home', value: address }],
    };
    return (
      (person
        ? item('Show in Contacts', 'contacts:show', person.id, { icon: 'person' })
        : item('Add to Contacts', 'contacts:add', JSON.stringify(about), { icon: 'person' })) +
      item('Copy the Address', 'contacts:copy', address, { icon: 'copy' })
    );
  });
}
