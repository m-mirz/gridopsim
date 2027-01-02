/// <reference lib="webworker" />
/** Holds the game and its clock, so that the page stays smooth whatever a tick costs. */

import init, { Game } from '../wasm/gridopsim_wasm';
import { Clock } from './clock';
import type { Message, Request } from './protocol';

const ready = init();
let game: Game | undefined;
let clock: Clock | undefined;
let ms = 0;

const post = (message: Message) => postMessage(message);

function show(game: Game) {
  post({ kind: 'snapshot', snapshot: JSON.parse(game.snapshot()), ms });
}

function answer(request: Request): unknown {
  if (request.kind === 'start') {
    game?.free();
    game = new Game(request.seed);
    clock = new Clock();
    show(game);
    return JSON.parse(game.coast());
  }
  if (!game || !clock) throw new Error('There is no game yet');
  switch (request.kind) {
    case 'apply': {
      const refusal = game.apply(JSON.stringify(request.command)) ?? null;
      if (refusal === null) show(game);
      return refusal;
    }
    case 'quote':
      return JSON.parse(game.quote(JSON.stringify(request.command)));
    case 'quoteRoute':
      return JSON.parse(game.quoteRoute(request.from, JSON.stringify(request.over)));
    case 'speed':
      clock.speed = request.speed;
      return null;
  }
}

/** A trap leaves the module in no state to go on: nothing more is asked of it. */
function stop(error: unknown) {
  clearInterval(timer);
  game = undefined;
  post({ kind: 'stopped', error: String(error) });
}

onmessage = async ({ data }: MessageEvent<Request>) => {
  await ready;
  try {
    post({ kind: 'answer', id: data.id, answer: answer(data) });
  } catch (error) {
    post({ kind: 'error', id: data.id, error: String(error) });
    if (error instanceof WebAssembly.RuntimeError) stop(error);
  }
};

const EVERY_MS = 20;
/** Most ticks at once: after a pause of the browser's, time is lost rather than caught up. */
const MOST = 8;
let last = performance.now();
const timer = setInterval(() => {
  const now = performance.now();
  const passed = (now - last) / 1000;
  last = now;
  if (!game || !clock) return;
  clock.pass(passed);
  try {
    let ticks = 0;
    for (; ticks < MOST && clock.take(game.secondsToTick()); ticks++) game.tick();
    if (!ticks) return;
    if (ticks === MOST) clock.forget();
    ms = (performance.now() - now) / ticks;
    show(game);
  } catch (error) {
    stop(error);
  }
}, EVERY_MS);
