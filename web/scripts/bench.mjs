// How long one power flow of the game takes in WebAssembly: `npm run bench`. Natively, see
// crates/gridopsim-wasm/examples/solve_time.rs. Node runs the same engine as Chrome.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

const dir = join(import.meta.dirname, '..', 'bench-wasm');
const { initSync, Bench } = await import(join(dir, 'bench.js'));
initSync({ module: readFileSync(join(dir, 'bench_bg.wasm')) });

const solve = (bench, times) => {
  if (!bench.solve(times)) throw new Error('a grid without a solution');
};
for (const side of [3, 7, 14]) {
  const bench = new Bench(side);
  solve(bench, 200);
  const start = performance.now();
  solve(bench, 2000);
  const each = ((performance.now() - start) * 1000) / 2000;
  console.log(`${String(side * side).padStart(4)} buses: ${each.toFixed(0)} µs per solve`);
}
