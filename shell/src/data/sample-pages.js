/** Pages the Browser can show. They are part of the prototype and load nothing. */
const page = (name, color, title, text) => ({ name, color, title, text });

export const samplePages = {
  docs: page('Docs', '#0a84ff', 'Documentation', [
    'Start here to learn how the desktop is built and how its parts work together.',
    'Every window, menu and icon is drawn by the shell itself.',
  ]),
  forum: page('Forum', '#ff9500', 'Forum', [
    'A place for questions about old computers, drivers and first steps.',
    'There are no posts yet. This page only shows where they will be.',
  ]),
  source: page('Source', '#3a3a3f', 'Source code', [
    'The code is public to read. Changes are reviewed before they are added.',
    'Read the license before you use any part of it.',
  ]),
  hardware: page('Hardware', '#34c759', 'Hardware', [
    'The target is a computer with 2 GB of memory and no graphics card.',
    'Tests on real computers will be listed here.',
  ]),
  news: page('News', '#ff3b30', 'News', [
    'Release notes and plans will appear here.',
    'The first release brings the desktop, Linux apps, Windows apps and the Store.',
  ]),
  design: page('Design', '#af52de', 'Design', [
    'Glass surfaces, spring motion and icons made for this project.',
    'Text is set in Inter, a free font.',
  ]),
  help: page('Help', '#5e5ce6', 'Help', [
    'Open the Help menu and choose Keyboard Shortcuts to see every key.',
    'Most things also have a menu row that shows its keys.',
  ]),
  downloads: page('Downloads', '#00a5c8', 'Downloads', [
    'There is no bootable image yet.',
    'The prototype runs in a browser and as an app.',
  ]),
};

export const addressOf = (id) => `${id}.example`;

/** Finds the sample page for what was typed, or null. */
export function findPage(text) {
  const id = text
    .toLowerCase()
    .trim()
    .replace(/^https?:\/\//, '')
    .replace(/^www\./, '')
    .replace(/[/.].*$/, '');
  return Object.hasOwn(samplePages, id) ? id : null;
}
