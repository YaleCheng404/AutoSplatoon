import { performance } from "node:perf_hooks";
import {
  HOT_CANVAS_HEIGHT,
  HOT_CANVAS_WIDTH,
  decodeBitmapB64,
  mergeEditsMap,
  renderBitmapToRgba,
  strokeLinePixels,
} from "../src/lib/canvasHot.ts";

function benchMedianUs(warmupMs, samples, fn) {
  const warmupEnd = performance.now() + warmupMs;
  while (performance.now() < warmupEnd) fn();
  const times = [];
  for (let i = 0; i < samples; i++) {
    const t0 = performance.now();
    fn();
    times.push((performance.now() - t0) * 1000);
  }
  times.sort((a, b) => a - b);
  const mid = times.length >> 1;
  const med = times.length & 1 ? times[mid] : (times[mid - 1] + times[mid]) * 0.5;
  return Math.round(med * 10) / 10;
}

const jsonMode = process.argv.includes("--json");
const len = HOT_CANVAS_WIDTH * HOT_CANVAS_HEIGHT;
const base = new Uint8Array(len);
let seed = 0x12345678;
for (let i = 0; i < len; i++) {
  seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0;
  base[i] = seed & 1 ? 0 : 255;
}
const b64 = Buffer.from(base).toString("base64");

const editMap = new Map();
for (let i = 0; i < 2000; i++) {
  seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0;
  editMap.set(seed % len, i & 1 ? 0 : 255);
}

const rgba = new Uint8ClampedArray(len * 4);
const noopCtx = { fillStyle: "", fillRect() {} };

let sink = 0;
const benchmarks = {
  "node.frontend.decode_b64_100x": benchMedianUs(350, 21, () => {
    for (let i = 0; i < 100; i++) {
      const out = decodeBitmapB64(b64);
      sink += out[i];
    }
  }),
  "node.frontend.merge_edits_500x": benchMedianUs(350, 21, () => {
    for (let i = 0; i < 500; i++) {
      const out = mergeEditsMap(base, editMap);
      sink += out[i % 100];
    }
  }),
  "node.frontend.render_rgba_100x": benchMedianUs(350, 21, () => {
    for (let i = 0; i < 100; i++) {
      renderBitmapToRgba(base, rgba);
      sink += rgba[i * 4];
    }
  }),
  "node.frontend.stroke_line_500x": benchMedianUs(350, 21, () => {
    const stroke = new Map();
    for (let i = 0; i < 500; i++) {
      stroke.clear();
      const last = strokeLinePixels(0, 0, 319, 119, 0, base, editMap, stroke, noopCtx);
      if (last) sink += last.x;
    }
  }),
};

if (sink === -1) console.log(sink);

if (jsonMode) {
  console.log(JSON.stringify({ benchmarks }));
} else {
  console.log("AutoSplatoon Frontend perf_frontend (median microseconds)");
  for (const [name, val] of Object.entries(benchmarks)) {
    console.log(`  ${name.padEnd(36)} ${val.toFixed(1).padStart(10)} us`);
  }
}
