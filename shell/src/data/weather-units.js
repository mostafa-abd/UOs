/** Celsius or Fahrenheit, with the speed and the length that belong to them. */
import { prefs } from '../core/prefs.js';

const isAmerican = () => prefs.weatherUnit === 'f';

export const heat = (celsius) => Math.round(isAmerican() ? celsius * 1.8 + 32 : celsius) + 0;
export const speed = (metersPerSecond) =>
  isAmerican()
    ? `${Math.round(metersPerSecond * 2.237)} mph`
    : `${Math.round(metersPerSecond * 3.6)} km/h`;
export function rainfall(millimeters) {
  if (isAmerican()) {
    const inches = millimeters / 25.4;
    return inches > 0 && inches < 0.01 ? '<0.01 in' : `${Number(inches.toFixed(2))} in`;
  }
  return `${millimeters < 10 ? Math.round(millimeters * 10) / 10 : Math.round(millimeters)} mm`;
}

/** How warm the air feels to a person in the shade: the apparent temperature after Steadman. */
export function feelsLike({ air_temperature: air, relative_humidity: damp, wind_speed: wind }) {
  const vapor = (damp / 100) * 6.105 * Math.exp((17.27 * air) / (237.7 + air));
  return air + 0.33 * vapor - 0.7 * wind - 4;
}
