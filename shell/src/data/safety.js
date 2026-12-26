/** What protects this computer, at a glance. Only what was really looked at is said. */

const good = (name, text, more = {}) => ({ name, state: 'good', text, ...more });
const warn = (name, text, more = {}) => ({ name, state: 'warn', text, ...more });
const plain = (name, text, more = {}) => ({ name, state: 'plain', text, ...more });
const to = (pane, label = 'Open…') => ({ action: 'settings:open', value: pane, label });

/**
 * `facts` is { installed, account, computer, safety, prefs, updates, screen }. What is still being
 * looked for is null, and then its row is left out.
 */
export function overview({ installed, account, computer, safety, prefs, screen }) {
  const rows = [];
  if (!installed) {
    rows.push(
      warn('Password', 'The live system has no password. Anyone at this computer can use it', {
        action: 'window:open',
        value: 'setup',
        label: 'Install…',
      }),
    );
  } else if (account) {
    rows.push(
      account.encrypted
        ? good('Disk encryption', 'On. Without your password, no one can read this disk')
        : warn(
            'Disk encryption',
            'Off. Anyone who removes the disk can read your files. It can only be chosen during the installation',
          ),
    );
    const never = prefs.lockAfter === 'never' || !Number(prefs.screenOff);
    rows.push(
      never
        ? warn('Screen lock', 'The screen does not lock automatically', to('power'))
        : good('Screen lock', 'Locks automatically, and before the computer sleeps', to('power')),
    );
  }
  if (computer) {
    const { mode, ports, works } = computer.firewall;
    const opened = ports.length
      ? ` ${ports.length === 1 ? 'One port is' : `${ports.length} ports are`} open for your network`
      : '';
    rows.push(
      mode === 'off'
        ? warn(
            'Firewall',
            'Off. Others in the network can reach every program that waits for them',
            to('firewall'),
          )
        : works === false
          ? warn('Firewall', 'It is turned on, but its rules are missing. Restart the computer')
          : good(
              'Firewall',
              `On.${opened || ' No one from the internet can connect'}`,
              to('firewall'),
            ),
    );
    const on = computer.extras.parts.filter(
      (part) => part.on && ['folders', 'ssh'].includes(part.id),
    );
    const shared = [
      on.some(({ id }) => id === 'folders') && 'folders',
      on.some(({ id }) => id === 'ssh') && 'a terminal',
      screen?.on && 'this screen',
    ].filter(Boolean);
    const printing = computer.sharesPrinters ? 'Everyone in your network can print here' : '';
    rows.push(
      shared.length || printing
        ? plain(
            'Sharing',
            [
              shared.length && `Your network can reach ${shared.join(' and ')} with a password`,
              printing,
            ]
              .filter(Boolean)
              .join('. '),
            to('sharing'),
          )
        : good('Sharing', 'Nothing is shared', to('sharing')),
    );
  }
  if (safety) {
    rows.push(
      safety.secureBoot === null
        ? plain('Secure Boot', 'This computer starts in the old mode, which does not support it')
        : safety.secureBoot
          ? good('Secure Boot', 'On. The computer checks that its system was not changed')
          : plain(
              'Secure Boot',
              'Off in the settings of the computer. The system starts either way',
            ),
    );
    if (safety.confined)
      rows.push(
        good(
          'App sandbox',
          'Apps from Flathub, web apps, Windows programs and Android each run in a space of their own. Programs from Debian and AppImages also do so when you limit them in Files',
        ),
      );
  }
  return rows;
}

/** One sentence for all of it. */
export function summary(rows) {
  const count = rows.filter(({ state }) => state === 'warn').length;
  if (!rows.length) return ['plain', 'Searching…'];
  if (!count) return ['good', 'This computer is protected'];
  return [
    'warn',
    count === 1 ? 'One item needs your attention' : `${count} items need your attention`,
  ];
}

/** The page that knows what about seventy scanners say to a file. Only its fingerprint goes there. */
export const lookUpPage = (fingerprint) => `https://www.virustotal.com/gui/file/${fingerprint}`;

/** How old the lists of the scanner are. `hours` is null while they are not there. */
export function listsText(hours) {
  if (hours === null || hours === undefined) return '';
  const days = Math.floor(hours / 24);
  if (!days) return 'Its lists are from today. ';
  return days === 1 ? 'Its lists are one day old. ' : `Its lists are ${days} days old. `;
}
