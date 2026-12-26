/**
 * The services that Messages opens. They belong to others and need an account there, so nobody
 * can be reached through Messages itself. Each `id` is one from stores/web-apps.js, and `hosts` are more
 * addresses that its notifications can come from.
 */
export const messengers = [
  {
    id: 'web-google-messages',
    name: 'Google Messages',
    color: '#1a73e8',
    page: 'https://messages.google.com/web/',
    about: 'SMS from your Android phone',
    start:
      'Reads and sends the SMS of your Android phone. Open Messages on the phone, choose Device pairing, and scan the code.',
  },
  {
    id: 'wa',
    name: 'WhatsApp',
    color: '#1fae5b',
    page: 'https://web.whatsapp.com/',
    about: 'Linked with your phone',
    start: 'Open WhatsApp on your phone, choose Linked devices, and scan the code.',
  },
  {
    id: 'web-telegram',
    name: 'Telegram',
    color: '#2b9fe0',
    page: 'https://web.telegram.org/',
    about: 'With your phone number',
    start: 'Sign in with your phone number, or scan the code with Telegram on your phone.',
  },
  {
    id: 'web-messenger',
    name: 'Messenger',
    color: '#0a7cff',
    page: 'https://www.facebook.com/messages/',
    hosts: ['www.messenger.com'],
    about: 'With your Facebook account',
    start: 'Sign in with your Facebook account.',
  },
  {
    id: 'web-instagram',
    name: 'Instagram',
    color: '#d6336c',
    page: 'https://www.instagram.com/',
    about: 'With your Instagram account',
    start: 'Sign in with your Instagram account. Your messages are behind the paper plane icon.',
  },
  {
    id: 'web-discord',
    name: 'Discord',
    color: '#5865f2',
    page: 'https://discord.com/app',
    about: 'Text and voice',
    start: 'Sign in with your Discord account.',
  },
  {
    id: 'web-slack',
    name: 'Slack',
    color: '#611f69',
    page: 'https://app.slack.com/',
    about: 'The messages of your team',
    start: 'Sign in to the workspace of your team.',
  },
  {
    id: 'web-microsoft-teams',
    name: 'Microsoft Teams',
    color: '#5b5fc7',
    page: 'https://teams.microsoft.com/',
    hosts: ['teams.live.com', 'teams.cloud.microsoft'],
    about: 'Work, school and family',
    start: 'Sign in with your Microsoft account.',
  },
];
