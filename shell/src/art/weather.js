const sun =
  '<circle cx="12" cy="12" r="4.600" fill="#ffd02e"/><path d="M12 2.500v2.400M12 19.100v2.400M2.500 12h2.400M19.100 12h2.400M5.300 5.300 7 7M17 17l1.700 1.700M18.700 5.300 17 7M7 17l-1.700 1.700" stroke="#ffd02e" stroke-width="1.700" stroke-linecap="round"/>';
const cloud =
  '<path d="M7 19a4.200 4.200 0 0 1-.4-8.400 6 6 0 0 1 11.500-.7A4.600 4.600 0 0 1 17.500 19z" fill="#fff"/>';

const art = {
  sun,
  cloud,
  cloudSun: `<g transform="translate(6.500 -2.500) scale(.72)">${sun}</g>${cloud}`,
  rain: `<g transform="translate(0 -3.500)">${cloud}</g><path d="m8 18-1 3M12.500 18l-1 3M17 18l-1 3" stroke="#7fd0ff" stroke-width="1.700" stroke-linecap="round"/>`,
};

export const weatherIcon = (name) =>
  `<svg class="weather-icon" viewBox="0 0 24 24" fill="none" aria-hidden="true">${art[name]}</svg>`;
