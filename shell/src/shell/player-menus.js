/** The menus of the player. It is a program beside the page, and each row is one of its actions. */
import { item, line, submenu } from './menu.js';

/** The names and keys are those of player/actions.lua. */
const act = (label, id, keys = '') => item(label, 'player:run', id, { keys });

export const playerMenus = () => ({
  File:
    act('Open…', 'open', '⌃O') +
    act('Open an Address…', 'open-address', '⌃U') +
    line +
    act('Save This Picture', 'save-picture', '⌃S') +
    act('Save a Part (Start, End)', 'record', '⌃E') +
    line +
    act('About This File', 'panel-info', '⌃I'),
  Playback:
    act('Play or Pause', 'play-pause') +
    act('Previous', 'previous') +
    act('Next', 'next') +
    line +
    act('Back 10 Seconds', 'back-10', '⇧←') +
    act('Forward 10 Seconds', 'ahead-10', '⇧→') +
    line +
    submenu(
      'Speed',
      act('Slower', 'slower', '[') +
        act('Normal Speed', 'speed-normal', '⌫') +
        act('Faster', 'faster', ']'),
    ) +
    act('Repeat', 'repeat') +
    act('Shuffle', 'shuffle', '⌃R') +
    line +
    act('Playlist', 'panel-list', '⌃L') +
    act('Chapters', 'panel-chapters', '⌃K'),
  Sound:
    act('Louder', 'louder', '↑') +
    act('Quieter', 'quieter', '↓') +
    act('Sound On or Off', 'mute') +
    line +
    act('Next Sound Track', 'next-sound') +
    act('Equalizer and More…', 'panel-sound', '⌃2'),
  Picture:
    act('Turn Right', 'turn-right', '⌥→') +
    act('Turn Left', 'turn-left', '⌥←') +
    act('Mirror', 'flip-wide', '⌥H') +
    line +
    act('Next Shape', 'aspect') +
    act('Fill the Window', 'fill') +
    line +
    act('Colors and More…', 'panel-picture', '⌃1'),
  Subtitles:
    act('Next Subtitles', 'next-subtitles') +
    act('Load Subtitles…', 'load-subtitles', '⌃T') +
    act('Find Subtitles Online', 'find-subtitles') +
    line +
    act('Earlier', 'subtitles-earlier') +
    act('Later', 'subtitles-later') +
    line +
    act('Size, Color and More…', 'panel-subtitles', '⌃3'),
  View:
    act('Full Screen', 'fullscreen', 'F11') +
    act('Small Window on Top', 'mini', '⌃M') +
    act('Always on Top', 'on-top') +
    line +
    act('Half Size', 'size-half', '⌥1') +
    act('Size of the Film', 'size-full', '⌥2') +
    act('Double Size', 'size-double', '⌥3') +
    line +
    act('Settings…', 'settings', '⌃,'),
});
