import type { GameDate } from './worker/protocol';

const MONTHS = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];

export const monthOf = (date: GameDate) => MONTHS[date.month - 1];
const two = (n: number) => String(n).padStart(2, '0');
export const timeOf = (date: GameDate) => `${two(date.hour)}:${two(date.minute)}`;

/** With `digits` after the point, and never `-0.0`. */
export function num(value: number, digits = 0): string {
  const text = value.toFixed(digits);
  return Number(text) === 0 ? (0).toFixed(digits) : text;
}

export const percent = (share: number) => `${num(share * 100)} %`;

/** Million euros. */
export const meur = (value: number) => `€${num(value, 1)} M`;

/** A month is played as two days. */
export const halfMonthOf = (date: GameDate) => `${date.day === 1 ? 'early' : 'late'} ${monthOf(date)}`;
