import { symbol } from './icons.js';
import { weatherIcon } from './weather.js';

/** A picture of the sky. The moon is a line symbol, all others have colors of their own. */
export const skyIcon = (name) =>
  name === 'moon'
    ? symbol('moon').replace('class="symbol"', 'class="symbol weather-icon"')
    : weatherIcon(name);
