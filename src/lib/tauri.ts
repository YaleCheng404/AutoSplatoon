import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { open, save } from "@tauri-apps/plugin-dialog";
import { openUrl } from "@tauri-apps/plugin-opener";
import {
  CANVAS_HEIGHT,
  CANVAS_LEN,
  CANVAS_WIDTH,
  type AppSettings,
  type CompositionTransform,
  type DrawingProgressPayload,
  type DrawingStatePayload,
  type FlashProgressPayload,
  type LoadedImagePayload,
  type PixelEdit,
  type PlanSummary,
  type ProcessOptions,
  type ProcessPayload,
  type SampleCardPayload,
  type SerialPortInfo,
  type SerialStateSnapshot,
} from "./types";

declare global {
  interface Window {
    __TAURI_INTERNALS__?: unknown;
  }
}

export const isTauriRuntime = () =>
  typeof window !== "undefined" && Boolean(window.__TAURI_INTERNALS__);

export function decodeBitmapB64(b64: string): Uint8Array {
  const binary = atob(b64);
  const out = new Uint8Array(binary.length);
  for (let i = 0; i < binary.length; i++) {
    out[i] = binary.charCodeAt(i);
  }
  return out;
}

export function encodeBitmapB64(bytes: Uint8Array): string {
  let binary = "";
  const chunk = 0x8000;
  for (let i = 0; i < bytes.length; i += chunk) {
    binary += String.fromCharCode(...bytes.subarray(i, i + chunk));
  }
  return btoa(binary);
}

// --- In-browser mock engine so pure browser previews stay fully interactive ---
let mockSettings: AppSettings = {
  theme: "dark",
  language: "zh-CN",
  reduceMotion: false,
  guideSeen: true,
  intervalMs: 70,
  saveWhenFinished: true,
};
let mockLoadedImg: HTMLImageElement | null = null;
let mockBaseBitmap: Uint8Array | null = null;
let mockSerialState: SerialStateSnapshot = {
  connecting: false,
  ready: false,
  hidActive: false,
  resetUnavailable: false,
  statusCode: "disconnected",
  statusDetail: null,
  error: null,
};
let mockSerialListeners: Array<(s: SerialStateSnapshot) => void> = [];
let mockFlashListeners: Array<(p: FlashProgressPayload) => void> = [];
let mockDrawProgressListeners: Array<(p: DrawingProgressPayload) => void> = [];
let mockDrawStateListeners: Array<(s: DrawingStatePayload) => void> = [];
let mockDrawTimer: number | null = null;
let mockFlashCancel = false;

const MOCK_SAMPLES: Array<{
  id: string;
  credit: string;
  layers: Array<[string, number, number, number, number]>;
}> = [
  {
    id: "squid-party",
    credit: "Mzyy94 / Slidoon",
    layers: [
      ["/art/squid-yellow.svg", 52, 34, 378, 412],
      ["/art/squid-purple.svg", 451, 34, 378, 412],
      ["/art/squid-blue.svg", 850, 34, 378, 412],
    ],
  },
  {
    id: "ink-party",
    credit: "Mzyy94 / Slidoon, 3070260 / oksmith",
    layers: [
      ["/art/splatter-purple.svg", 75, 15, 460, 450],
      ["/art/ink-splash.svg", 742, 21, 460, 438],
      ["/art/squid-yellow.svg", 482, 51, 316, 375],
      ["/art/squid-blue.svg", 904, 175, 191, 222],
    ],
  },
  {
    id: "controller-lines",
    credit: "Zacksly",
    layers: [
      ["/art/pad-outline.svg", 250, -104, 680, 680],
      ["/art/pad-dpad.svg", 56, 126, 194, 194],
      ["/art/pad-x.svg", 991, 62, 108, 108],
      ["/art/pad-y.svg", 894, 170, 108, 108],
      ["/art/pad-a.svg", 1088, 170, 108, 108],
      ["/art/pad-b.svg", 991, 278, 108, 108],
    ],
  },
];

function loadHtmlImage(src: string): Promise<HTMLImageElement> {
  return new Promise((resolve, reject) => {
    const img = new Image();
    img.crossOrigin = "anonymous";
    img.onload = () => resolve(img);
    img.onerror = () => reject(new Error(`Failed to load ${src}`));
    img.src = src;
  });
}

async function renderMockSampleDataUrl(id: string): Promise<string> {
  const sample = MOCK_SAMPLES.find((s) => s.id === id);
  if (!sample) throw new Error(`Unknown sample: ${id}`);
  const canvas = document.createElement("canvas");
  canvas.width = 1280;
  canvas.height = 480;
  const ctx = canvas.getContext("2d")!;
  ctx.fillStyle = "#FFFFFF";
  ctx.fillRect(0, 0, 1280, 480);
  for (const [src, x, y, w, h] of sample.layers) {
    const img = await loadHtmlImage(src);
    const scale = Math.min(w / Math.max(1, img.width), h / Math.max(1, img.height));
    const dw = img.width * scale;
    const dh = img.height * scale;
    ctx.drawImage(img, x + (w - dw) / 2, y + (h - dh) / 2, dw, dh);
  }
  return canvas.toDataURL("image/png");
}

function fitTransform(w: number, h: number): CompositionTransform {
  const scale = Math.min(CANVAS_WIDTH / Math.max(1, w), CANVAS_HEIGHT / Math.max(1, h));
  return {
    offsetX: (CANVAS_WIDTH - w * scale) * 0.5,
    offsetY: (CANVAS_HEIGHT - h * scale) * 0.5,
    scale,
  };
}

function mockComputePlanSummary(
  bitmap: Uint8Array,
  startRow: number,
  startCol: number,
  intervalMs: number,
  saveWhenFinished: boolean,
): PlanSummary {
  let blackPixels = 0;
  let skippedPixels = 0;
  for (let y = 0; y < CANVAS_HEIGHT; y++) {
    for (let x = 0; x < CANVAS_WIDTH; x++) {
      if (bitmap[y * CANVAS_WIDTH + x] < 128) {
        blackPixels++;
        const before =
          y < startRow ||
          (y === startRow && (startRow % 2 === 0 ? x < startCol : x > startCol));
        if (before) skippedPixels++;
      }
    }
  }
  let frameCount = 0;
  if (blackPixels > skippedPixels) {
    const rows = CANVAS_HEIGHT - startRow;
    const moveSteps = Math.max(0, rows * CANVAS_WIDTH - 1 - (startRow % 2 === 0 ? startCol : CANVAS_WIDTH - 1 - startCol));
    frameCount = (blackPixels - skippedPixels + moveSteps) * 2;
  }
  if (saveWhenFinished) frameCount += 2;
  return {
    blackPixels,
    skippedPixels,
    durationMs: frameCount * intervalMs,
    frameCount,
  };
}

function mockProcessImage(
  img: HTMLImageElement,
  transform: CompositionTransform,
  options: ProcessOptions,
): { bitmap: Uint8Array; otsu: number } {
  const canvas = document.createElement("canvas");
  canvas.width = CANVAS_WIDTH;
  canvas.height = CANVAS_HEIGHT;
  const ctx = canvas.getContext("2d")!;
  ctx.fillStyle = "#FFFFFF";
  ctx.fillRect(0, 0, CANVAS_WIDTH, CANVAS_HEIGHT);
  ctx.imageSmoothingEnabled = true;
  ctx.imageSmoothingQuality = "high";
  ctx.drawImage(
    img,
    transform.offsetX,
    transform.offsetY,
    img.width * transform.scale,
    img.height * transform.scale,
  );
  const { data } = ctx.getImageData(0, 0, CANVAS_WIDTH, CANVAS_HEIGHT);
  const gray = new Float32Array(CANVAS_LEN);
  const bShift = options.brightness * 1.28;
  const cFactor = (259 * (options.contrast + 255)) / (255 * (259 - options.contrast));
  for (let i = 0; i < CANVAS_LEN; i++) {
    const g = 0.299 * data[i * 4] + 0.587 * data[i * 4 + 1] + 0.114 * data[i * 4 + 2];
    gray[i] = Math.max(0, Math.min(255, (g - 128) * cFactor + 128 + bShift));
  }
  const out = new Uint8Array(CANVAS_LEN);
  if (options.preset === "atkinson") {
    const buf = new Float32Array(gray);
    const offs = [[1, 0], [2, 0], [-1, 1], [0, 1], [1, 1], [0, 2]];
    for (let y = 0; y < CANVAS_HEIGHT; y++) {
      for (let x = 0; x < CANVAS_WIDTH; x++) {
        const idx = y * CANVAS_WIDTH + x;
        const old = buf[idx];
        const v = old < 128 ? 0 : 255;
        out[idx] = v;
        const err = (old - v) / 8;
        for (const [dx, dy] of offs) {
          const nx = x + dx;
          const ny = y + dy;
          if (nx >= 0 && nx < CANVAS_WIDTH && ny >= 0 && ny < CANVAS_HEIGHT) {
            buf[ny * CANVAS_WIDTH + nx] += err;
          }
        }
      }
    }
  } else if (options.preset === "halftone") {
    const bayer4 = [
      [0, 8, 2, 10],
      [12, 4, 14, 6],
      [3, 11, 1, 9],
      [15, 7, 13, 5],
    ];
    for (let y = 0; y < CANVAS_HEIGHT; y++) {
      for (let x = 0; x < CANVAS_WIDTH; x++) {
        const t = ((bayer4[y & 3][x & 3] + 0.5) / 16) * 255;
        out[y * CANVAS_WIDTH + x] = gray[y * CANVAS_WIDTH + x] < t ? 0 : 255;
      }
    }
  } else if (options.preset === "threshold") {
    for (let i = 0; i < CANVAS_LEN; i++) out[i] = gray[i] <= options.threshold ? 0 : 255;
  } else {
    // Edge-aware adaptive preview for lineArt / inkXDog
    const bias = 2 + (100 - options.detail) / 10;
    for (let y = 0; y < CANVAS_HEIGHT; y++) {
      for (let x = 0; x < CANVAS_WIDTH; x++) {
        let sum = 0;
        let cnt = 0;
        for (let dy = -2; dy <= 2; dy++) {
          const ny = Math.max(0, Math.min(CANVAS_HEIGHT - 1, y + dy));
          for (let dx = -2; dx <= 2; dx++) {
            const nx = Math.max(0, Math.min(CANVAS_WIDTH - 1, x + dx));
            sum += gray[ny * CANVAS_WIDTH + nx];
            cnt++;
          }
        }
        const mean = sum / cnt;
        const v = gray[y * CANVAS_WIDTH + x];
        out[y * CANVAS_WIDTH + x] = v < 32 || v < mean - bias ? 0 : 255;
      }
    }
  }
  if (options.invert) {
    for (let i = 0; i < CANVAS_LEN; i++) out[i] = 255 - out[i];
  }
  return { bitmap: out, otsu: 148 };
}

function applyEditsLocal(base: Uint8Array, edits: PixelEdit[]): Uint8Array {
  const out = new Uint8Array(base);
  for (const e of edits) {
    if (e.x >= 0 && e.x < CANVAS_WIDTH && e.y >= 0 && e.y < CANVAS_HEIGHT) {
      out[e.y * CANVAS_WIDTH + e.x] = e.value;
    }
  }
  return out;
}

export const api = {
  async getSettings(): Promise<AppSettings> {
    if (isTauriRuntime()) return invoke("get_settings");
    return { ...mockSettings };
  },
  async saveSettings(settings: AppSettings): Promise<AppSettings> {
    if (isTauriRuntime()) return invoke("save_settings", { settings });
    mockSettings = { ...settings };
    return { ...mockSettings };
  },
  async getSamples(): Promise<SampleCardPayload[]> {
    if (isTauriRuntime()) return invoke("get_samples");
    const cards: SampleCardPayload[] = [];
    for (const s of MOCK_SAMPLES) {
      cards.push({
        id: s.id,
        credit: s.credit,
        thumbnailDataUrl: await renderMockSampleDataUrl(s.id),
      });
    }
    return cards;
  },
  async loadSample(id: string): Promise<LoadedImagePayload> {
    if (isTauriRuntime()) return invoke("load_sample", { id });
    const dataUrl = await renderMockSampleDataUrl(id);
    const img = await loadHtmlImage(dataUrl);
    mockLoadedImg = img;
    return {
      width: img.width,
      height: img.height,
      previewDataUrl: dataUrl,
      defaultTransform: fitTransform(img.width, img.height),
      label: id,
    };
  },
  async importImagePath(path: string): Promise<LoadedImagePayload> {
    return invoke("import_image_path", { path });
  },
  async importImageBytes(bytes: Uint8Array, name: string): Promise<LoadedImagePayload> {
    if (isTauriRuntime()) {
      return invoke("import_image_bytes", { bytes: Array.from(bytes), name });
    }
    const blob = new Blob([bytes.buffer as ArrayBuffer]);
    const url = URL.createObjectURL(blob);
    const img = await loadHtmlImage(url);
    mockLoadedImg = img;
    return {
      width: img.width,
      height: img.height,
      previewDataUrl: url,
      defaultTransform: fitTransform(img.width, img.height),
      label: name,
    };
  },
  async processComposition(
    transform: CompositionTransform,
    options: ProcessOptions,
    edits: PixelEdit[],
    startRow: number,
    startCol: number,
    intervalMs: number,
    saveWhenFinished: boolean,
  ): Promise<ProcessPayload> {
    if (isTauriRuntime()) {
      return invoke("process_composition", {
        transform,
        options,
        edits,
        startRow,
        startCol,
        intervalMs,
        saveWhenFinished,
      });
    }
    if (!mockLoadedImg) throw new Error("No image loaded");
    const { bitmap, otsu } = mockProcessImage(mockLoadedImg, transform, options);
    mockBaseBitmap = bitmap;
    const finalBitmap = applyEditsLocal(bitmap, edits);
    return {
      baseBitmapB64: encodeBitmapB64(bitmap),
      finalBitmapB64: encodeBitmapB64(finalBitmap),
      otsuThreshold: otsu,
      planSummary: mockComputePlanSummary(finalBitmap, startRow, startCol, intervalMs, saveWhenFinished),
    };
  },
  async recomputePlan(
    edits: PixelEdit[] | null,
    startRow: number,
    startCol: number,
    intervalMs: number,
    saveWhenFinished: boolean,
  ): Promise<PlanSummary> {
    if (isTauriRuntime()) {
      return invoke("recompute_plan", {
        edits,
        startRow,
        startCol,
        intervalMs,
        saveWhenFinished,
      });
    }
    if (!mockBaseBitmap) return { blackPixels: 0, skippedPixels: 0, durationMs: 0, frameCount: 0 };
    const final = edits ? applyEditsLocal(mockBaseBitmap, edits) : mockBaseBitmap;
    return mockComputePlanSummary(final, startRow, startCol, intervalMs, saveWhenFinished);
  },
  async exportPng(path: string): Promise<void> {
    if (isTauriRuntime()) return invoke("export_png", { path });
  },
  async listSerialPorts(): Promise<SerialPortInfo[]> {
    if (isTauriRuntime()) return invoke("list_serial_ports");
    return [{ portName: "COM5", description: "CP210x USB to UART Bridge (Demo)" }];
  },
  async getSerialState(): Promise<SerialStateSnapshot> {
    if (isTauriRuntime()) return invoke("get_serial_state");
    return { ...mockSerialState };
  },
  async connectSerial(port: string): Promise<void> {
    if (isTauriRuntime()) return invoke("connect_serial", { port });
    mockSerialState = { ...mockSerialState, connecting: true, ready: false, hidActive: false, statusCode: "restarting", error: null };
    mockSerialListeners.forEach((fn) => fn(mockSerialState));
    setTimeout(() => {
      mockSerialState = { ...mockSerialState, connecting: false, ready: true, hidActive: true, statusCode: "hid_active", error: null };
      mockSerialListeners.forEach((fn) => fn(mockSerialState));
    }, 600);
  },
  async disconnectSerial(): Promise<void> {
    if (isTauriRuntime()) return invoke("disconnect_serial");
    mockSerialState = { connecting: false, ready: false, hidActive: false, resetUnavailable: false, statusCode: "disconnected", statusDetail: null, error: null };
    mockSerialListeners.forEach((fn) => fn(mockSerialState));
  },
  async sendManualAction(action: number): Promise<void> {
    if (isTauriRuntime()) return invoke("send_manual_action", { action });
  },
  async startDrawing(
    startRow: number,
    startCol: number,
    intervalMs: number,
    saveWhenFinished: boolean,
  ): Promise<PlanSummary> {
    if (isTauriRuntime()) {
      return invoke("start_drawing", { startRow, startCol, intervalMs, saveWhenFinished });
    }
    let row = startRow;
    let col = startCol;
    let step = 0;
    const total = 120;
    mockDrawStateListeners.forEach((fn) => fn({ state: "running" }));
    if (mockDrawTimer) clearInterval(mockDrawTimer);
    mockDrawTimer = window.setInterval(() => {
      step++;
      row = Math.min(119, startRow + Math.floor((step / total) * (119 - startRow)));
      col = (step * 17) % 320;
      mockDrawProgressListeners.forEach((fn) =>
        fn({
          currentFrame: step,
          totalFrames: total,
          percent: Math.round((step / total) * 100),
          row,
          column: col,
          elapsedMs: step * 120,
        }),
      );
      if (step >= total) {
        if (mockDrawTimer) clearInterval(mockDrawTimer);
        mockDrawTimer = null;
        mockDrawStateListeners.forEach((fn) => fn({ state: "finished", elapsedMs: total * 120 }));
      }
    }, 80);
    return { blackPixels: 0, skippedPixels: 0, durationMs: 0, frameCount: total };
  },
  async pauseDrawing(): Promise<void> {
    if (isTauriRuntime()) return invoke("pause_drawing");
    if (mockDrawTimer) {
      clearInterval(mockDrawTimer);
      mockDrawTimer = null;
    }
    mockDrawStateListeners.forEach((fn) => fn({ state: "paused" }));
  },
  async resumeDrawing(): Promise<void> {
    if (isTauriRuntime()) return invoke("resume_drawing");
    mockDrawStateListeners.forEach((fn) => fn({ state: "running" }));
  },
  async stopDrawing(): Promise<void> {
    if (isTauriRuntime()) return invoke("stop_drawing");
    if (mockDrawTimer) {
      clearInterval(mockDrawTimer);
      mockDrawTimer = null;
    }
    mockDrawStateListeners.forEach((fn) => fn({ state: "stopped" }));
  },
  async startFlash(port: string): Promise<void> {
    if (isTauriRuntime()) return invoke("start_flash", { port });
    mockFlashCancel = false;
    let pct = 0;
    const tick = () => {
      if (mockFlashCancel) {
        mockFlashListeners.forEach((fn) =>
          fn({ percent: pct, logLine: "Canceled", done: true, success: false, canceled: true, error: "canceled" }),
        );
        return;
      }
      pct += 25;
      if (pct >= 100) {
        mockFlashListeners.forEach((fn) =>
          fn({ percent: 100, logLine: "Flash verified & complete (mock).", done: true, success: true, canceled: false, error: null }),
        );
      } else {
        mockFlashListeners.forEach((fn) =>
          fn({ percent: pct, logLine: `Writing at 0x0... ${pct}%`, done: false, success: false, canceled: false, error: null }),
        );
        setTimeout(tick, 350);
      }
    };
    mockFlashListeners.forEach((fn) =>
      fn({ percent: 5, logLine: `Connecting to ${port}... Chip: ESP32 (mock)`, done: false, success: false, canceled: false, error: null }),
    );
    setTimeout(tick, 350);
  },
  async cancelFlash(): Promise<void> {
    if (isTauriRuntime()) return invoke("cancel_flash");
    mockFlashCancel = true;
  },
  async pickImageDialog(title: string): Promise<string | null> {
    if (!isTauriRuntime()) return null;
    const selected = await open({
      title,
      multiple: false,
      filters: [
        {
          name: "Images",
          extensions: ["png", "jpg", "jpeg", "bmp", "webp", "tif", "tiff", "pbm", "pgm", "ppm", "gif", "svg"],
        },
      ],
    });
    return typeof selected === "string" ? selected : null;
  },
  async savePngDialog(title: string): Promise<string | null> {
    if (!isTauriRuntime()) return null;
    return save({
      title,
      defaultPath: "drawing.png",
      filters: [{ name: "PNG", extensions: ["png"] }],
    });
  },
  async openExternalUrl(url: string): Promise<void> {
    if (isTauriRuntime()) {
      await openUrl(url);
    } else {
      window.open(url, "_blank", "noopener,noreferrer");
    }
  },
  async onSerialState(cb: (payload: SerialStateSnapshot) => void): Promise<UnlistenFn> {
    if (isTauriRuntime()) return listen<SerialStateSnapshot>("serial:state", (e) => cb(e.payload));
    mockSerialListeners.push(cb);
    return () => {
      mockSerialListeners = mockSerialListeners.filter((f) => f !== cb);
    };
  },
  async onDrawingProgress(cb: (payload: DrawingProgressPayload) => void): Promise<UnlistenFn> {
    if (isTauriRuntime()) return listen<DrawingProgressPayload>("drawing:progress", (e) => cb(e.payload));
    mockDrawProgressListeners.push(cb);
    return () => {
      mockDrawProgressListeners = mockDrawProgressListeners.filter((f) => f !== cb);
    };
  },
  async onDrawingState(cb: (payload: DrawingStatePayload) => void): Promise<UnlistenFn> {
    if (isTauriRuntime()) return listen<DrawingStatePayload>("drawing:state", (e) => cb(e.payload));
    mockDrawStateListeners.push(cb);
    return () => {
      mockDrawStateListeners = mockDrawStateListeners.filter((f) => f !== cb);
    };
  },
  async onFlashProgress(cb: (payload: FlashProgressPayload) => void): Promise<UnlistenFn> {
    if (isTauriRuntime()) return listen<FlashProgressPayload>("flash:progress", (e) => cb(e.payload));
    mockFlashListeners.push(cb);
    return () => {
      mockFlashListeners = mockFlashListeners.filter((f) => f !== cb);
    };
  },
};
