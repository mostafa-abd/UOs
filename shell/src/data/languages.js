/**
 * The languages of the shell. English is in the code, and every other one is a file of its own in
 * shell/languages, which is only read when somebody chooses it. docs/languages.md says how to add one.
 * `layout` is the keyboard that people of this language need beside an English one.
 */
export const languages = {
  en: { name: 'English' },
  ar: { name: 'العربية', dir: 'rtl', layout: 'ara' },
};
