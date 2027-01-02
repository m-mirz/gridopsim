// How loaded a line looks: one place for the map, the key and the panels.

import type { Line, Supply } from '../worker/protocol';

export const COLOURS = {
  sea: '#c5d8de',
  shelf: '#d0e0e4',
  land: '#eceee2',
  heights: ['#e6e8d6', '#dfe1ca', '#d8dabe'],
  contour: '#c3c6aa',
  coast: '#7f979c',
  graticule: '#5f7c86',
  casing: '#ffffff',
  normal: '#1c5fc4',
  high: '#d07a00',
  over: '#c8201a',
  off: '#8a9296',
  tripped: '#c8201a',
  works: '#4d636c',
};

/** Loading from which a line is shown as nearly full. */
export const HIGH = 0.8;

export type Load = 'normal' | 'high' | 'over' | 'off' | 'tripped' | 'works';

export function loadOf(line: Line): Load {
  if (line.works) return 'works';
  if (line.tripped !== null) return 'tripped';
  if (!line.flow) return 'off';
  if (line.flow.loading > 1) return 'over';
  return line.flow.loading >= HIGH ? 'high' : 'normal';
}

/** Pixels: the more a line is loaded, the wider. */
export const widthOf = (line: Line) => 2.5 + 3 * Math.min(1, line.flow?.loading ?? 0);

/** Below this, in MW, nothing is seen to flow. */
const STILL = 0.5;
const SLOWEST = 8;
const FASTEST = 60;

/** Pixels per second that the dashes move, positive from `from` to `to`; at full load two thirds of the fastest. */
export function speedOf(line: Line): number {
  if (!line.flow) return 0;
  const p = (line.flow.p[0] - line.flow.p[1]) / 2;
  if (Math.abs(p) < STILL) return 0;
  return Math.sign(p) * (SLOWEST + (FASTEST - SLOWEST) * Math.min(1, line.flow.loading / 1.5));
}

export const CAUSE = {
  capacity: 'The plants cannot cover the demand.',
  undervoltage: 'With more load, the voltage would be too low.',
  collapse: 'The lines cannot carry the demand: the voltage would collapse.',
};

export const SUPPLY: Record<Supply, string> = {
  waiting: 'Not connected yet',
  full: 'Fully supplied',
  part: 'Partly cut off',
  dark: 'Without power',
};
