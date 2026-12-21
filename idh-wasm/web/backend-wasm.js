// The in-browser backend: everything runs in a Web Worker. Cancelling a
// sweep terminates the worker and starts a fresh one, so the page stays
// responsive however long a trial takes.

export function createWasmBackend() {
  let worker;
  let seq = 0;
  const pending = new Map();

  function rejectAll(err) {
    for (const p of pending.values()) p.reject(err);
    pending.clear();
  }

  function start() {
    worker = new Worker(new URL('./worker.js', import.meta.url), { type: 'module' });
    worker.onmessage = ({ data }) => {
      const p = pending.get(data.id);
      if (!p) return;
      if ('progress' in data) {
        p.onProgress?.(data.progress);
      } else {
        pending.delete(data.id);
        if ('error' in data) {
          p.reject(new Error(data.error));
          if (data.fatal) restart();
        } else {
          p.resolve(data.result);
        }
      }
    };
    worker.onerror = (e) => {
      e.preventDefault();
      rejectAll(new Error(e.message || 'The demo worker failed to start'));
    };
  }

  function restart() {
    worker.terminate();
    rejectAll(new DOMException('Cancelled', 'AbortError'));
    start();
  }

  function call(op, args, onProgress) {
    const id = ++seq;
    return new Promise((resolve, reject) => {
      pending.set(id, { resolve, reject, onProgress });
      worker.postMessage({ id, op, args });
    });
  }

  start();

  return {
    caps: { maxTrials: 50, maxTrialsHighVersion: 20, defaultVersion: 30 },
    encode: (input, version, ecc) => call('encode', { input, version, ecc }),
    run: (params) => call('lab', params),
    async sweep(params, param, range, steps, trials, onProgress, signal) {
      const points = [];
      const onAbort = () => restart();
      signal?.addEventListener('abort', onAbort, { once: true });
      try {
        return await call('sweep', { params, param, range, steps, trials }, (pr) => {
          points.push(pr.point);
          onProgress?.(pr);
        });
      } catch (e) {
        if (signal?.aborted) return { points, cancelled: true };
        throw e;
      } finally {
        signal?.removeEventListener('abort', onAbort);
      }
    },
    decodeFrame: (blob) => call('decode', { blob }),
    async decodeFiles(files) {
      const out = [];
      for (const blob of files) out.push(...(await call('decode', { blob })));
      return out;
    },
    bench: (version, ecc, damage) => call('bench', { version, ecc, damage }),
  };
}
