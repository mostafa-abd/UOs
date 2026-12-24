/**
 * Sidebar entries of System Settings. A new `group` starts a gap. A pane with a `parent` opens from
 * there, and the sidebar only shows it in a search.
 */
export const settingsPanes = [
  { id: 'wifi', name: 'Wi-Fi', glyph: 'wifi', color: '#0a84ff', group: 1 },
  { id: 'bluetooth', name: 'Bluetooth', glyph: 'bt', color: '#0a84ff', group: 1 },
  { id: 'network', name: 'Network', glyph: 'net', color: '#0a84ff', group: 1 },
  { id: 'battery', name: 'Battery', glyph: 'bat', color: '#34c759', group: 1 },
  { id: 'power', name: 'Power & Lock', glyph: 'power', color: '#ff9f0a', group: 1 },
  { id: 'general', name: 'General', glyph: 'settings', color: '#8e8e93', group: 2 },
  { id: 'accessibility', name: 'Accessibility', glyph: 'acc', color: '#0a84ff', group: 2 },
  { id: 'appearance', name: 'Appearance', glyph: 'half', color: '#1c1c1e', group: 2 },
  { id: 'dock', name: 'Desktop & Dock', glyph: 'screen', color: '#1c1c1e', group: 2 },
  { id: 'displays', name: 'Displays', glyph: 'sun', color: '#0a84ff', group: 2 },
  { id: 'menu-bar', name: 'Menu Bar', glyph: 'bars', color: '#8e8e93', group: 2 },
  { id: 'search', name: 'Search', glyph: 'look', color: '#8e8e93', group: 2 },
  { id: 'wallpaper', name: 'Wallpaper', glyph: 'photos', color: '#22b8dc', group: 2 },
  { id: 'notifications', name: 'Notifications', glyph: 'bell', color: '#ff3b30', group: 3 },
  { id: 'sound', name: 'Sound', glyph: 'snd', color: '#ff2d55', group: 3 },
  { id: 'focus', name: 'Focus', glyph: 'moon', color: '#5e5ce6', group: 3 },
  { id: 'keyboard', name: 'Keyboard', glyph: 'keys', color: '#8e8e93', group: 4 },
  {
    id: 'shortcuts',
    name: 'Shortcuts',
    glyph: 'keys',
    color: '#8e8e93',
    group: 4,
    parent: 'keyboard',
  },
  {
    id: 'input-sources',
    name: 'Input Sources',
    glyph: 'keys',
    color: '#8e8e93',
    group: 4,
    parent: 'keyboard',
  },
  { id: 'keys', name: 'Keys', glyph: 'keys', color: '#8e8e93', group: 4, parent: 'keyboard' },
  { id: 'pointer', name: 'Mouse & Touchpad', glyph: 'mouse', color: '#8e8e93', group: 4 },
  { id: 'mode', name: 'Usage Mode', glyph: 'game', color: '#5e5ce6', group: 4 },
  { id: 'users', name: 'Users & Password', glyph: 'person', color: '#5ac8fa', group: 4 },
  { id: 'privacy', name: 'Privacy & Security', glyph: 'lock', color: '#0a84ff', group: 4 },
];
