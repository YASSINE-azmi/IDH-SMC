// Runs the WebAssembly module off the main thread. Messages are
// `{ id, op, args }`; replies are `{ id, result }`, `{ id, error }`, or
// `{ id, progress }` while a sweep runs.
import init, * as idh from './pkg/idh_wasm.js';
import { toGray } from './shared/image.js';

const ready = init();

/** Runs a sweep as a loop of lab runs, reporting each finished point. */
function sweep({ params, param, range, steps, trials }, id) {
  const [lo, hi] = range;
  steps = Math.min(Math.max(Math.trunc(steps) || 1, 1), 20);
  const points = [];
  let cap = trials;
  for (let i = 0; i < steps; i++) {
    let x = steps === 1 ? lo : lo + ((hi - lo) * i) / (steps - 1);
    if (param === 'jpeg_quality') x = Math.round(x);
    let successes = 0;
    for (let k = 0; k < cap; k++) {
      const p = { ...params, seed: k, distortion: { ...params.distortion, [param]: x } };
      const report = JSON.parse(idh.lab_run(JSON.stringify(p)));
      if (i === 0 && k === 0) cap = idh.sweep_cap(trials, report.version);
      if (report.bit_exact) successes++;
    }
    const point = { x, successes, trials: cap };
    points.push(point);
    postMessage({ id, progress: { done: i + 1, total: steps, point } });
  }
  return { points, cancelled: false };
}

self.onmessage = async ({ data: { id, op, args } }) => {
  try {
    await ready;
    let result;
    switch (op) {
      case 'encode':
        result = JSON.parse(idh.encode(JSON.stringify(args.input), args.version ?? 0, args.ecc));
        break;
      case 'lab':
        result = JSON.parse(idh.lab_run(JSON.stringify(args)));
        break;
      case 'sweep':
        result = sweep(args, id);
        break;
      case 'decode': {
        const { w, h, gray } = await toGray(args.blob);
        result = JSON.parse(idh.decode_gray(w, h, gray));
        break;
      }
      case 'bench':
        result = JSON.parse(idh.bench(args.version, args.ecc, args.damage));
        break;
      default:
        throw new Error(`unknown operation ${op}`);
    }
    postMessage({ id, result });
  } catch (e) {
    // A trap (out of memory, a panic) can leave the module unusable: ask for a fresh worker.
    postMessage({ id, error: String(e?.message ?? e), fatal: e instanceof WebAssembly.RuntimeError });
  }
};
