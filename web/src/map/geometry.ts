import type { Line, Point } from '../worker/protocol';

export const distance = (a: Point, b: Point) => Math.hypot(a[0] - b[0], a[1] - b[1]);

export const lengthOf = (route: Point[]) => route.slice(1).reduce((sum, p, i) => sum + distance(route[i], p), 0);

/** How far `p` is from the way over `route`. */
export function distanceTo(route: Point[], p: Point): number {
  let least = Infinity;
  for (let i = 1; i < route.length; i++) {
    const [a, b] = [route[i - 1], route[i]];
    const [dx, dy] = [b[0] - a[0], b[1] - a[1]];
    const along = ((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / (dx * dx + dy * dy || 1);
    const t = Math.min(1, Math.max(0, along));
    least = Math.min(least, distance(p, [a[0] + t * dx, a[1] + t * dy]));
  }
  return least;
}

/** `route` moved by `by` to the left of its way, its corners mitred. */
export function beside(route: Point[], by: number): Point[] {
  if (!by || route.length < 2) return route;
  const normals = route.slice(1).map((b, i): Point => {
    const a = route[i];
    const length = distance(a, b) || 1;
    return [-(b[1] - a[1]) / length, (b[0] - a[0]) / length];
  });
  return route.map((p, i) => {
    const before = normals[Math.max(0, i - 1)];
    const after = normals[Math.min(normals.length - 1, i)];
    const sum: Point = [before[0] + after[0], before[1] + after[1]];
    // A mitre as long as the corner asks for, but not a spike where the way turns back.
    const scale = (by * 2) / Math.max(0.5, sum[0] ** 2 + sum[1] ** 2);
    return [p[0] + sum[0] * scale, p[1] + sum[1] * scale];
  });
}

const pair = (l: Line) => `${Math.min(l.from, l.to)}-${Math.max(l.from, l.to)}`;

/**
 * Where to draw each line: circuits between the same substations side by side, `gap` apart, so that
 * each can be seen and clicked.
 */
export function drawnRoutes(lines: Line[], gap: number): Map<number, Point[]> {
  const groups = Map.groupBy(lines, pair);
  const drawn = new Map<number, Point[]>();
  for (const group of groups.values()) {
    group.sort((a, b) => a.circuit - b.circuit);
    for (const [i, line] of group.entries()) {
      const side = (i - (group.length - 1) / 2) * gap;
      // Left is one side on the way there and the other on the way back.
      drawn.set(line.id, beside(line.route, line.from < line.to ? side : -side));
    }
  }
  return drawn;
}

/** The coast drawn smaller about a place, and rounder the smaller: the land's contour lines. */
export function contour(coast: Point[], about: Point, share: number): Point[] {
  const n = coast.length;
  const reach = Math.round((1 - share) * n * 0.12);
  return coast.map((_, i) => {
    let [x, y] = [0, 0];
    for (let k = -reach; k <= reach; k++) {
      const p = coast[(i + k + n) % n];
      x += p[0];
      y += p[1];
    }
    const count = 2 * reach + 1;
    return [about[0] + share * (x / count - about[0]), about[1] + share * (y / count - about[1])];
  });
}
