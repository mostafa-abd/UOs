/** Wind, rain and how the air feels, in the measures of Language & Region. */
import { decimal, degrees, measurement, numberText, speedText } from '../core/region.js';

/** Without a "-0". */
export const heat = (celsius) => degrees(celsius) + 0;
export const speed = (metersPerSecond) => speedText(metersPerSecond * 3.6);
export function rainfall(millimeters) {
  if (measurement() === 'us') {
    const inches = millimeters / 25.4;
    return inches > 0 && inches < 0.01
      ? `<${decimal(0.01, 2)} in`
      : `${numberText(inches, { maximumFractionDigits: 2 })} in`;
  }
  return `${numberText(millimeters, { maximumFractionDigits: millimeters < 10 ? 1 : 0 })} mm`;
}

/** How warm the air feels to a person in the shade: the apparent temperature after Steadman. */
export function feelsLike({ air_temperature: air, relative_humidity: damp, wind_speed: wind }) {
  const vapor = (damp / 100) * 6.105 * Math.exp((17.27 * air) / (237.7 + air));
  return air + 0.33 * vapor - 0.7 * wind - 4;
}
