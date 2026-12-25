/** Replaces short words while typing: here in our own apps, and by the bridge in the others. */
import { onPrefChange, prefs } from '../core/prefs.js';
import { call, system } from '../core/system.js';
import { goodRules, replacementAt } from '../data/replacements.js';
import { notify } from './notifications.js';

const TEXT = new Set(['text', 'search', '']);

/** Names of files, passwords and code are written with the spelling off, each by itself. */
const isProse = (target) => {
  const own = target.closest('[spellcheck]');
  return !own || own === document.documentElement || own.spellcheck;
};
const takesWords = (target) =>
  isProse(target) &&
  (target.isContentEditable ||
    target.tagName === 'TEXTAREA' ||
    (target.tagName === 'INPUT' && TEXT.has(target.type)));

function inField(field, rules) {
  const { selectionStart: at, selectionEnd: end } = field;
  const found = at === end && replacementAt(field.value.slice(0, at), rules);
  if (!found) return;
  field.setSelectionRange(at - found.gone.length, at);
  document.execCommand('insertText', false, found.text);
}

function inPage(rules) {
  const selection = getSelection();
  const { focusNode: node, focusOffset: at, isCollapsed } = selection;
  if (!isCollapsed || node?.nodeType !== Node.TEXT_NODE) return;
  // A space at the end of a line is another letter there.
  const found = replacementAt(node.data.slice(0, at).replaceAll('\u00a0', ' '), rules);
  if (!found) return;
  selection.setBaseAndExtent(node, at - found.gone.length, node, at);
  document.execCommand('insertText', false, found.text);
}

const rulesNow = () => (prefs.replaceText ? goodRules(prefs.replacements) : []);

function send() {
  const rules = prefs.replaceEverywhere ? rulesNow() : [];
  return call('text.replace', rules);
}

const setSpelling = () => (document.documentElement.spellcheck = prefs.spelling);

export function initReplace() {
  setSpelling();
  onPrefChange((key) => key === 'spelling' && setSpelling());
  let busy = false;
  document.addEventListener('input', ({ target, inputType }) => {
    if (busy || inputType !== 'insertText' || !prefs.replaceText || !takesWords(target)) return;
    const rules = rulesNow();
    if (!rules.length) return;
    // The own change comes through here again.
    busy = true;
    if (target.isContentEditable) inPage(rules);
    else inField(target, rules);
    busy = false;
  });
  if (!system) return;
  onPrefChange((key) => {
    if (['replaceText', 'replacements', 'replaceEverywhere'].includes(key))
      send().catch(({ message }) => notify('settings', 'Text replacements', message));
  });
  if (prefs.replaceEverywhere) send().catch(() => {});
}
