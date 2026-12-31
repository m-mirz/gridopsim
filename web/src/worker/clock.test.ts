import { expect, test } from 'vitest';
import { Clock } from './clock';

test('ticks come at the speed, whatever the steps', () => {
  const clock = new Clock(1.25);
  expect(clock.pass(100)).toBe(0);
  clock.speed = 4;
  let ticks = 0;
  for (let i = 0; i < 1000; i++) ticks += clock.pass(0.01);
  // Ten seconds at four times the speed.
  expect(ticks).toBeGreaterThanOrEqual(31);
  expect(ticks).toBeLessThanOrEqual(32);
});

test('a long gap is not caught up', () => {
  const clock = new Clock(1.25);
  clock.speed = 1;
  expect(clock.pass(3600)).toBe(8);
  expect(clock.pass(0.01)).toBe(0);
});
