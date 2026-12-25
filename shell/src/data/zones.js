/** Old names of time zones that browsers still use, and the names that the system knows. */
const renamed = {
  'Africa/Asmera': 'Africa/Asmara',
  'America/Buenos_Aires': 'America/Argentina/Buenos_Aires',
  'America/Catamarca': 'America/Argentina/Catamarca',
  'America/Cordoba': 'America/Argentina/Cordoba',
  'America/Godthab': 'America/Nuuk',
  'America/Indianapolis': 'America/Indiana/Indianapolis',
  'America/Jujuy': 'America/Argentina/Jujuy',
  'America/Louisville': 'America/Kentucky/Louisville',
  'America/Mendoza': 'America/Argentina/Mendoza',
  'Asia/Calcutta': 'Asia/Kolkata',
  'Asia/Katmandu': 'Asia/Kathmandu',
  'Asia/Rangoon': 'Asia/Yangon',
  'Asia/Saigon': 'Asia/Ho_Chi_Minh',
  'Atlantic/Faeroe': 'Atlantic/Faroe',
  'Europe/Kiev': 'Europe/Kyiv',
  'Pacific/Enderbury': 'Pacific/Kanton',
  'Pacific/Ponape': 'Pacific/Pohnpei',
  'Pacific/Truk': 'Pacific/Chuuk',
};
export const systemName = (zone) => renamed[zone] ?? zone;

export const currentZone = () => systemName(Intl.DateTimeFormat().resolvedOptions().timeZone);

/** Every time zone by name, with the current one in any case. */
export const allZones = () =>
  [
    ...new Set(['UTC', currentZone(), ...Intl.supportedValuesOf('timeZone').map(systemName)]),
  ].sort();

/** "America/Argentina/Buenos_Aires" is Buenos Aires. */
export const cityOf = (zone) => zone.split('/').at(-1).replaceAll('_', ' ');
