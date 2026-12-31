import { describe, expect, test } from 'vitest';
import type { Line, Point } from '../worker/protocol';
import { beside, contour, distanceTo, drawnRoutes, lengthOf } from './geometry';
import { fitted, panned, scaleBar, toScreen, toWorld, zoomed, type View } from './view';

const view: View = { x: 5, y: -3, scale: 8, width: 1000, height: 600 };
const close = (a: Point, b: Point) => {
  expect(a[0]).toBeCloseTo(b[0]);
  expect(a[1]).toBeCloseTo(b[1]);
};

describe('view', () => {
  test('screen and world undo each other, and north is up', () => {
    close(toWorld(view, toScreen(view, [12, 7])), [12, 7]);
    expect(toScreen(view, [0, 10])[1]).toBeLessThan(toScreen(view, [0, 0])[1]);
  });

  test('zooming keeps what is under the pointer, also at the limit', () => {
    const at: Point = [200, 450];
    for (const factor of [1.3, 0.5, 100]) close(toWorld(zoomed(view, factor, at), at), toWorld(view, at));
  });

  test('panning moves the map with the pointer', () => {
    close(toWorld(panned(view, 30, -20), [130, 80]), toWorld(view, [100, 100]));
  });

  test('fitting leaves the margins free', () => {
    const corners: Point[] = [[-50, -40], [50, 40]];
    const v = fitted(view, corners, { top: 80, right: 300, bottom: 20, left: 10 });
    for (const [x, y] of corners.map((c) => toScreen(v, c))) {
      expect(x).toBeGreaterThanOrEqual(10 - 1e-6);
      expect(x).toBeLessThanOrEqual(700 + 1e-6);
      expect(y).toBeGreaterThanOrEqual(80 - 1e-6);
      expect(y).toBeLessThanOrEqual(580 + 1e-6);
    }
  });

  test('the scale bar is a round distance', () => {
    expect(scaleBar({ ...view, scale: 8 }, 100)).toBe(10);
    expect(scaleBar({ ...view, scale: 4 }, 100)).toBe(20);
    expect(scaleBar({ ...view, scale: 60 }, 100)).toBe(1);
  });
});

describe('geometry', () => {
  const route: Point[] = [[0, 0], [10, 0], [10, 10]];

  test('length and distance follow the bends', () => {
    expect(lengthOf(route)).toBe(20);
    expect(distanceTo(route, [5, 3])).toBe(3);
    expect(distanceTo(route, [13, 14])).toBe(5);
  });

  test('a route beside another keeps its distance around a corner', () => {
    close(beside(route, 1)[1], [9, 1]);
    close(beside(route, 1)[0], [0, 1]);
  });

  test('circuits lie side by side, whichever way each was drawn', () => {
    const line = (id: number, from: number, to: number, circuit: number, route: Point[]) => ({ id, from, to, circuit, route }) as Line;
    const drawn = drawnRoutes([line(1, 7, 8, 1, [[0, 0], [10, 0]]), line(2, 8, 7, 2, [[10, 0], [0, 0]]), line(3, 7, 9, 1, [[0, 0], [0, 5]])], 2);
    const ys = [drawn.get(1)![0][1], drawn.get(2)![0][1]].sort((a, b) => a - b);
    expect(ys).toEqual([-1, 1]);
    expect(drawn.get(3)).toEqual([[0, 0], [0, 5]]);
  });

  test('a contour lies within the coast', () => {
    const coast = Array.from({ length: 60 }, (_, i): Point => [50 * Math.cos((i * Math.PI) / 30), 50 * Math.sin((i * Math.PI) / 30)]);
    for (const p of contour(coast, [0, 0], 0.6)) expect(Math.hypot(...p)).toBeLessThan(31);
  });
});
