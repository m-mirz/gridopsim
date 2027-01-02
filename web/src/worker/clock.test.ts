import { expect, test } from 'vitest';
import { Clock } from './clock';

test('ticks come at the speed, whatever the steps', () => {
  const clock = new Clock();
  clock.pass(100);
  expect(clock.take(1.25)).toBe(false);
  clock.speed = 4;
  let ticks = 0;
  for (let i = 0; i < 1000; i++) {
    clock.pass(0.01);
    while (clock.take(1.25)) ticks++;
  }
  // Ten seconds at four times the speed.
  expect(ticks).toBeGreaterThanOrEqual(31);
  expect(ticks).toBeLessThanOrEqual(32);
});

test('each tick is paid for by its own length', () => {
  const clock = new Clock();
  clock.speed = 1;
  clock.pass(3);
  expect(clock.take(1.25)).toBe(true);
  expect(clock.take(1)).toBe(true);
  expect(clock.take(1)).toBe(false);
  clock.forget();
  clock.pass(0.5);
  expect(clock.take(1)).toBe(false);
});
