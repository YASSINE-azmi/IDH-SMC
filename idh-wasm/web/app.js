import { createWasmBackend } from './backend-wasm.js';
import { drawGray, fileToRgb, toBase64 } from './shared/image.js';
import { mountLab } from './shared/lab.js';
import { mountScanner } from './shared/scanner.js';

const backend = createWasmBackend();
const $ = (id) => document.getElementById(id);

// Tabs: selection follows focus; arrow keys, Home and End move between tabs.
const tabs = [...document.querySelectorAll('[role="tab"]')];
function select(tab) {
  for (const t of tabs) {
    const on = t === tab;
    t.ariaSelected = String(on);
    t.tabIndex = on ? 0 : -1;
    document.querySelector(`[aria-labelledby="${t.id}"]`).hidden = !on;
  }
}
for (const tab of tabs) {
  tab.addEventListener('click', () => select(tab));
  tab.addEventListener('keydown', (e) => {
    const i = tabs.indexOf(tab);
    const next = { ArrowRight: i + 1, ArrowLeft: i - 1, Home: 0, End: tabs.length - 1 }[e.key];
    if (next === undefined) return;
    e.preventDefault();
    const t = tabs[(next + tabs.length) % tabs.length];
    select(t);
    t.focus();
  });
}

// Encode tab.
const kind = $('enc-kind');
kind.addEventListener('change', () => {
  $('enc-text-field').hidden = kind.value === 'image';
  $('enc-image-fields').hidden = kind.value !== 'image';
});

let lastName = 'code';
$('enc-run').addEventListener('click', async () => {
  const status = $('enc-status');
  status.textContent = 'Encoding…';
  try {
    let input;
    if (kind.value === 'image') {
      const f = $('enc-file').files[0];
      if (!f) throw new Error('Choose an image file first.');
      input = { rgb: await fileToRgb(f, Number($('enc-side').value)) };
    } else {
      input = { bytes_b64: toBase64(new TextEncoder().encode($('enc-text').value)) };
    }
    const v = $('enc-version').value;
    const r = await backend.encode(input, v === '' ? null : Number(v), $('enc-ecc').value);
    drawGray($('enc-canvas'), r.image.width, r.image.height, r.image.gray_b64);
    lastName = `idh-v${r.version}-${r.ecc}`;
    $('enc-caption').textContent = `Version ${r.version}, level ${r.ecc}: ${r.modules} × ${r.modules} modules.`;
    $('enc-download').disabled = false;
    status.textContent = '';
  } catch (e) {
    status.textContent = `Error: ${e.message}`;
  }
});

$('enc-download').addEventListener('click', () => {
  $('enc-canvas').toBlob((blob) => {
    const a = Object.assign(document.createElement('a'), { href: URL.createObjectURL(blob), download: `${lastName}.png` });
    a.click();
    setTimeout(() => URL.revokeObjectURL(a.href), 1000);
  }, 'image/png');
});

// Benchmark tab.
const median = (xs) => [...xs].sort((a, b) => a - b)[Math.floor(xs.length / 2)];
let markdown = '';
$('bench-run').addEventListener('click', async () => {
  const status = $('bench-status');
  const body = $('bench-table').tBodies[0];
  $('bench-run').disabled = true;
  body.replaceChildren();
  $('bench-table').hidden = false;
  const rows = [];
  try {
    for (const version of [10, 40, 80]) {
      for (const damage of [false, true]) {
        status.textContent = `Version ${version}${damage ? ', damaged' : ''}…`;
        const runs = [];
        for (let i = 0; i < 5; i++) runs.push(await backend.bench(version, 'M', damage));
        const row = [version, damage ? 'damaged' : 'clean', median(runs.map((r) => r.encode_ms)).toFixed(1), median(runs.map((r) => r.decode_ms)).toFixed(1)];
        rows.push(row);
        const tr = document.createElement('tr');
        for (const v of row) tr.append(Object.assign(document.createElement('td'), { textContent: v }));
        body.append(tr);
      }
    }
    markdown = ['| Version | Damage | Encode | Decode |', '|---|---|---|---|', ...rows.map(([v, d, e, x]) => `| ${v} | ${d} | ${e} ms | ${x} ms |`)].join('\n');
    $('bench-copy').disabled = false;
    status.textContent = `Done in ${navigator.userAgent.match(/(Firefox|Edg|Chrome|Safari)\/[\d.]+/)?.[0] ?? 'this browser'}.`;
  } catch (e) {
    status.textContent = `Error: ${e.message}`;
  } finally {
    $('bench-run').disabled = false;
  }
});
$('bench-copy').addEventListener('click', async () => {
  try {
    await navigator.clipboard.writeText(markdown);
    $('bench-status').textContent = 'Copied.';
  } catch {
    $('bench-status').textContent = 'Copy failed: select the table and copy it instead.';
  }
});

mountLab($('panel-lab'), backend);
mountScanner($('panel-scan'), backend);
