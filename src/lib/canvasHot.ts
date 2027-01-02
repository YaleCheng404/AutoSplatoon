export const HOT_CANVAS_WIDTH = 320;
export const HOT_CANVAS_HEIGHT = 120;

export interface StrokePixel {
  idx: number;
  prev: 0 | 255 | null;
  next: 0 | 255 | null;
}

export interface CanvasCtxLike {
  fillStyle: unknown;
  fillRect(x: number, y: number, w: number, h: number): void;
}

const IS_LITTLE_ENDIAN = (() => {
  const probe = new Uint8Array([1, 0, 0, 0]);
  return new Uint32Array(probe.buffer)[0] === 1;
})();

export function decodeBitmapB64(b64: string): Uint8Array {
  const bin = atob(b64);
  const len = bin.length;
  const out = new Uint8Array(len);
  for (let i = 0; i < len; i++) {
    out[i] = bin.charCodeAt(i);
  }
  return out;
}

export function mergeEditsMap(
  base: Uint8Array | null,
  map: Map<number, 0 | 255>,
): Uint8Array | null {
  if (!base) return null;
  const out = new Uint8Array(base);
  for (const [idx, val] of map) {
    out[idx] = val;
  }
  return out;
}

export function renderBitmapToRgba(bitmap: Uint8Array, rgba: Uint8ClampedArray): void {
  const len = bitmap.length;
  if (rgba.byteLength < len * 4) {
    throw new RangeError(`RGBA buffer too small: need ${len * 4}, got ${rgba.byteLength}`);
  }
  if (IS_LITTLE_ENDIAN && (rgba.byteOffset & 3) === 0) {
    const out32 = new Uint32Array(rgba.buffer, rgba.byteOffset, len);
    for (let i = 0; i < len; i++) {
      out32[i] = bitmap[i] < 128 ? 0xff000000 : 0xffffffff;
    }
    return;
  }
  for (let i = 0; i < len; i++) {
    const v = bitmap[i] < 128 ? 0 : 255;
    const o = i * 4;
    rgba[o] = v;
    rgba[o + 1] = v;
    rgba[o + 2] = v;
    rgba[o + 3] = 255;
  }
}

export function strokeLinePixels(
  x0: number,
  y0: number,
  x1: number,
  y1: number,
  value: 0 | 255,
  finalBitmap: Uint8Array,
  editMap: Map<number, 0 | 255>,
  stroke: Map<number, StrokePixel>,
  ctx: CanvasCtxLike | null,
): { x: number; y: number; value: 0 | 255 } | null {
  const maxX = HOT_CANVAS_WIDTH - 1;
  const maxY = HOT_CANVAS_HEIGHT - 1;
  let cx = x0 < 0 ? 0 : x0 > maxX ? maxX : x0 | 0;
  let cy = y0 < 0 ? 0 : y0 > maxY ? maxY : y0 | 0;
  const ex = x1 < 0 ? 0 : x1 > maxX ? maxX : x1 | 0;
  const ey = y1 < 0 ? 0 : y1 > maxY ? maxY : y1 | 0;

  const dx = ex >= cx ? ex - cx : cx - ex;
  const dy = ey >= cy ? ey - cy : cy - ey;
  const sx = cx < ex ? 1 : -1;
  const sy = cy < ey ? 1 : -1;
  let err = dx - dy;

  if (ctx) {
    ctx.fillStyle = value === 0 ? "#000000" : "#FFFFFF";
  }

  let paintedX = -1;
  let paintedY = -1;
  for (;;) {
    const idx = cy * HOT_CANVAS_WIDTH + cx;
    const existing = stroke.get(idx);
    const currentPixel = existing ? existing.next : finalBitmap[idx];
    if (currentPixel !== value) {
      if (existing) {
        existing.next = value;
      } else {
        stroke.set(idx, { idx, prev: editMap.get(idx) ?? null, next: value });
      }
      if (ctx) {
        ctx.fillRect(cx, cy, 1, 1);
      }
      paintedX = cx;
      paintedY = cy;
    }
    if (cx === ex && cy === ey) break;
    const e2 = err << 1;
    if (e2 > -dy) {
      err -= dy;
      cx += sx;
    }
    if (e2 < dx) {
      err += dx;
      cy += sy;
    }
  }

  return paintedX >= 0 ? { x: paintedX, y: paintedY, value } : null;
}
