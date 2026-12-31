// Which part of the island is on the screen. Pixels count from the top left, y down; km from the
// island's centre, y north.

import type { Point } from '../worker/protocol';

export interface View {
  /** What is in the middle, km. */
  x: number;
  y: number;
  /** Pixels per km. */
  scale: number;
  /** Pixels. */
  width: number;
  height: number;
}

const FARTHEST = 3;
const CLOSEST = 60;

export const toScreen = (v: View, [x, y]: Point): Point => [
  v.width / 2 + (x - v.x) * v.scale,
  v.height / 2 - (y - v.y) * v.scale,
];

export const toWorld = (v: View, [px, py]: Point): Point => [
  v.x + (px - v.width / 2) / v.scale,
  v.y - (py - v.height / 2) / v.scale,
];

/** Closer by `factor`, with what is at `at` on the screen staying there. */
export function zoomed(v: View, factor: number, at: Point): View {
  const scale = Math.min(CLOSEST, Math.max(FARTHEST, v.scale * factor));
  const [x, y] = toWorld(v, at);
  return { ...v, scale, x: x - (at[0] - v.width / 2) / scale, y: y + (at[1] - v.height / 2) / scale };
}

/** Moved by pixels, as if the map were dragged. */
export const panned = (v: View, dx: number, dy: number): View => ({ ...v, x: v.x - dx / v.scale, y: v.y + dy / v.scale });

/** All of `points` in view, with these margins, in pixels, for what lies over the map. */
export function fitted(v: View, points: Point[], margin: { top: number; right: number; bottom: number; left: number }): View {
  if (!points.length) return v;
  const xs = points.map((p) => p[0]);
  const ys = points.map((p) => p[1]);
  const [x1, x2, y1, y2] = [Math.min(...xs), Math.max(...xs), Math.min(...ys), Math.max(...ys)];
  const width = Math.max(100, v.width - margin.left - margin.right);
  const height = Math.max(100, v.height - margin.top - margin.bottom);
  const scale = Math.min(CLOSEST, Math.max(FARTHEST, Math.min(width / (x2 - x1 || 1), height / (y2 - y1 || 1))));
  return {
    ...v,
    scale,
    x: (x1 + x2) / 2 - (margin.left - margin.right) / 2 / scale,
    y: (y1 + y2) / 2 + (margin.top - margin.bottom) / 2 / scale,
  };
}

/** The longest round distance that is at most `pixels` long, km. */
export function scaleBar(v: View, pixels: number): number {
  const most = pixels / v.scale;
  const power = 10 ** Math.floor(Math.log10(most));
  return (most >= 5 * power ? 5 : most >= 2 * power ? 2 : 1) * power;
}
