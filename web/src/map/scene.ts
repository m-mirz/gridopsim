// The map drawn with three.js, seen from above: the island, the lines and what flows in them. Labels
// and symbols lie over it as HTML (MapView.svelte).

import * as THREE from 'three';
import { Line2 } from 'three/addons/lines/Line2.js';
import { LineGeometry } from 'three/addons/lines/LineGeometry.js';
import { LineMaterial } from 'three/addons/lines/LineMaterial.js';
import type { Line, Point } from '../worker/protocol';
import { contour, drawnRoutes, lengthOf } from './geometry';
import { COLOURS, loadOf, speedOf, widthOf } from './look';
import type { View } from './view';

/** A line on its way to be built. */
export interface Draft {
  route: Point[];
  refused: boolean;
}

/** Pixels between circuits side by side. */
const CIRCUIT_GAP = 9;
/** Pixels. */
const DASH = { flow: { on: 4, off: 14 }, off: { on: 6, off: 5 }, draft: { on: 8, off: 5 }, works: { on: 2, off: 5 } };
const FRAME_MS = 1000 / 40;

/** A line in pixels of width, whatever the zoom. */
class Stroke {
  readonly material: LineMaterial;
  readonly object: Line2;
  private dash: { on: number; off: number } | null = null;

  constructor(order: number, colour: string, width: number) {
    this.material = new LineMaterial({ color: colour, linewidth: width, transparent: true, depthTest: false });
    this.object = new Line2(new LineGeometry(), this.material);
    this.object.renderOrder = order;
    this.object.frustumCulled = false;
  }

  route(points: Point[]) {
    // A geometry keeps its first length, so another length needs another one.
    this.object.geometry.dispose();
    this.object.geometry = new LineGeometry();
    this.object.geometry.setPositions(points.flatMap(([x, y]) => [x, y, 0]));
    this.object.computeLineDistances();
  }

  look(colour: string, width: number, dash: { on: number; off: number } | null, scale: number) {
    this.material.color.set(colour);
    this.material.linewidth = width;
    this.dash = dash;
    this.rescale(scale);
  }

  /** Dashes are in km along the line, and stay the same on the screen. */
  rescale(scale: number) {
    if (this.material.dashed !== !!this.dash) {
      this.material.dashed = !!this.dash;
      this.material.needsUpdate = true;
    }
    if (!this.dash) return;
    this.material.dashSize = this.dash.on / scale;
    this.material.gapSize = this.dash.off / scale;
  }

  dispose() {
    this.object.geometry.dispose();
    this.material.dispose();
    this.object.removeFromParent();
  }
}

interface Drawn {
  casing: Stroke;
  body: Stroke;
  flow: Stroke;
  speed: number;
  /** Pixels the dashes have moved. */
  moved: number;
  route: string;
}

function shapeOf(points: Point[]): THREE.ShapeGeometry {
  return new THREE.ShapeGeometry(new THREE.Shape(points.map(([x, y]) => new THREE.Vector2(x, y))));
}

export class MapScene {
  private readonly renderer: THREE.WebGLRenderer;
  private readonly scene = new THREE.Scene();
  private readonly camera = new THREE.OrthographicCamera();
  private readonly land = new THREE.Group();
  private readonly drawn = new Map<number, Drawn>();
  private readonly draft = new Stroke(30, COLOURS.normal, 3);
  private readonly still = matchMedia('(prefers-reduced-motion: reduce)');
  private view: View = { x: 0, y: 0, scale: 1, width: 1, height: 1 };
  private lines: Line[] = [];
  private selected: number | null = null;
  private dirty = true;
  private frame = 0;
  private last = 0;

  /** Throws where WebGL 2 cannot start. */
  constructor(canvas: HTMLCanvasElement) {
    this.renderer = new THREE.WebGLRenderer({ canvas, antialias: true });
    this.renderer.setClearColor(COLOURS.sea);
    this.draft.object.visible = false;
    this.scene.add(this.land, this.draft.object);
    this.camera.position.z = 10;
    this.frame = requestAnimationFrame(this.step);
  }

  setCoast(coast: Point[]) {
    this.land.traverse((o) => {
      if (o instanceof THREE.Mesh || o instanceof THREE.LineSegments || o instanceof THREE.LineLoop) {
        o.geometry.dispose();
        o.material.dispose();
      }
    });
    this.land.clear();
    let order = 0;
    const fill = (points: Point[], colour: string) => {
      const mesh = new THREE.Mesh(shapeOf(points), new THREE.MeshBasicMaterial({ color: colour, depthTest: false, side: THREE.DoubleSide }));
      mesh.renderOrder = order++;
      this.land.add(mesh);
    };
    const outline = (points: Point[], colour: string) => {
      const geometry = new THREE.BufferGeometry().setFromPoints(points.map(([x, y]) => new THREE.Vector3(x, y, 0)));
      const loop = new THREE.LineLoop(geometry, new THREE.LineBasicMaterial({ color: colour, depthTest: false, transparent: true }));
      loop.renderOrder = order++;
      this.land.add(loop);
    };
    fill(contour(coast, [0, 0], 1.09), COLOURS.shelf);
    fill(coast, COLOURS.land);
    outline(coast, COLOURS.coast);
    // Land that rises towards one place, off the middle: for the looks only, heights play no part.
    for (const [i, colour] of COLOURS.heights.entries()) {
      const height = contour(coast, [-9, 11], 0.76 - 0.23 * i);
      fill(height, colour);
      outline(height, COLOURS.contour);
    }
    const every: THREE.Vector3[] = [];
    const far = 250;
    for (let k = -far; k <= far; k += 10) {
      every.push(new THREE.Vector3(k, -far, 0), new THREE.Vector3(k, far, 0), new THREE.Vector3(-far, k, 0), new THREE.Vector3(far, k, 0));
    }
    const graticule = new THREE.LineSegments(
      new THREE.BufferGeometry().setFromPoints(every),
      new THREE.LineBasicMaterial({ color: COLOURS.graticule, transparent: true, opacity: 0.13, depthTest: false }),
    );
    graticule.renderOrder = order++;
    this.land.add(graticule);
    this.dirty = true;
  }

  setView(view: View) {
    const rescaled = view.scale !== this.view.scale;
    if (view.width !== this.view.width || view.height !== this.view.height || this.renderer.getPixelRatio() !== devicePixelRatio) {
      this.renderer.setPixelRatio(devicePixelRatio);
      this.renderer.setSize(view.width, view.height, false);
    }
    this.view = view;
    const [w, h] = [view.width / 2 / view.scale, view.height / 2 / view.scale];
    Object.assign(this.camera, { left: view.x - w, right: view.x + w, top: view.y + h, bottom: view.y - h });
    this.camera.updateProjectionMatrix();
    if (rescaled) {
      this.place();
      for (const d of this.drawn.values()) for (const s of [d.body, d.flow]) s.rescale(view.scale);
      this.draft.rescale(view.scale);
    }
    this.dirty = true;
  }

  setLines(lines: Line[], selected: number | null) {
    this.lines = lines;
    this.selected = selected;
    const there = new Set(lines.map((l) => l.id));
    for (const [id, d] of this.drawn) {
      if (there.has(id)) continue;
      for (const s of [d.casing, d.body, d.flow]) s.dispose();
      this.drawn.delete(id);
    }
    for (const line of lines) {
      let d = this.drawn.get(line.id);
      if (!d) {
        d = {
          casing: new Stroke(20, COLOURS.casing, 5),
          body: new Stroke(21, COLOURS.normal, 3),
          flow: new Stroke(22, COLOURS.casing, 2),
          speed: 0,
          moved: 0,
          route: '',
        };
        this.scene.add(d.casing.object, d.body.object, d.flow.object);
        this.drawn.set(line.id, d);
      }
      const load = loadOf(line);
      const width = widthOf(line);
      const { scale } = this.view;
      const marked = line.id === this.selected;
      const mark = load === 'works' ? '#f2b134' : '#17303a';
      d.casing.look(marked ? mark : COLOURS.casing, width + (marked ? 6 : 3), null, scale);
      d.body.look(COLOURS[load], width, load === 'works' ? DASH.works : load === 'off' || load === 'tripped' ? DASH.off : null, scale);
      d.flow.look(COLOURS.casing, Math.max(1.4, width - 2), DASH.flow, scale);
      d.speed = speedOf(line);
      d.flow.object.visible = d.speed !== 0;
    }
    this.place();
    this.dirty = true;
  }

  /** Where the lines are drawn, for finding the one under the pointer. */
  routes(): Map<number, Point[]> {
    return drawnRoutes(this.lines, CIRCUIT_GAP / this.view.scale);
  }

  setDraft(draft: Draft | null) {
    this.draft.object.visible = !!draft && draft.route.length > 1 && lengthOf(draft.route) > 0;
    if (draft && this.draft.object.visible) {
      this.draft.route(draft.route);
      this.draft.look(draft.refused ? COLOURS.over : COLOURS.normal, 3, DASH.draft, this.view.scale);
    }
    this.dirty = true;
  }

  dispose() {
    cancelAnimationFrame(this.frame);
    this.renderer.dispose();
  }

  private place() {
    for (const [id, route] of this.routes()) {
      const d = this.drawn.get(id);
      const key = JSON.stringify(route);
      if (!d || d.route === key) continue;
      d.route = key;
      for (const s of [d.casing, d.body, d.flow]) s.route(route);
    }
  }

  private readonly step = (now: number) => {
    this.frame = requestAnimationFrame(this.step);
    const passed = now - this.last;
    if (passed < FRAME_MS) return;
    this.last = now;
    const period = DASH.flow.on + DASH.flow.off;
    for (const d of this.drawn.values()) {
      if (!d.speed || this.still.matches) continue;
      d.moved = (d.moved + (d.speed * Math.min(passed, 100)) / 1000) % period;
      // A smaller offset moves the dashes along the line.
      d.flow.material.dashOffset = -d.moved / this.view.scale;
      this.dirty = true;
    }
    if (!this.dirty) return;
    this.dirty = false;
    this.renderer.render(this.scene, this.camera);
  };
}
