import {
  CANVAS_HEIGHT,
  CANVAS_WIDTH,
  type AppSettings,
  type LoadedImagePayload,
  type PixelEdit,
  type PlanSummary,
  type ProcessOptions,
  type ProcessPayload,
  type SampleCardPayload,
  type SerialPortInfo,
  type SerialStateSnapshot,
} from "./types";

export interface DevDemoParams {
  demo: "gallery" | "workbench" | "split" | "manual" | "flash" | "guide" | null;
  theme: "light" | "dark" | null;
  lang: "zh-CN" | "en" | null;
  tab: "image" | "hardware" | null;
  connected: boolean;
}

const SAMPLE_META = [
  {
    id: "squid-party",
    title: "Squid Party",
    description: "Heavy outlines and flat fills",
    credit: "Slidoon / Mzyy94",
    source: "/__dev_assets/squid-party-source.png",
    lineArt: "/__dev_assets/squid-party-line-art.png",
  },
  {
    id: "ink-party",
    title: "Ink Party",
    description: "Splashes and overlapping shapes",
    credit: "Slidoon / Openclipart",
    source: "/__dev_assets/ink-party-source.png",
    lineArt: "/__dev_assets/ink-party-line-art.png",
  },
  {
    id: "controller-lines",
    title: "Controller Lines",
    description: "Thin lines and button icons",
    credit: "Zacksly / AutoSplatoon",
    source: "/__dev_assets/controller-lines-source.png",
    lineArt: "/__dev_assets/controller-lines-line-art.png",
  },
] as const;

let activeSampleId: string = "squid-party";
let cachedBaseBitmap: Uint8Array | null = null;
let cachedSettings: AppSettings | null = null;

export function getDevDemoParams(): DevDemoParams {
  if (typeof window === "undefined") {
    return { demo: null, theme: null, lang: null, tab: null, connected: false };
  }
  const sp = new URLSearchParams(window.location.search);
  const rawDemo = sp.get("demo");
  const demo =
    rawDemo === "gallery" ||
    rawDemo === "workbench" ||
    rawDemo === "split" ||
    rawDemo === "manual" ||
    rawDemo === "flash" ||
    rawDemo === "guide"
      ? rawDemo
      : null;
  const rawTheme = sp.get("theme");
  const theme = rawTheme === "light" || rawTheme === "dark" ? rawTheme : null;
  const rawLang = sp.get("lang");
  const lang = rawLang === "zh-CN" || rawLang === "en" ? rawLang : null;
  const rawTab = sp.get("tab");
  const tab = rawTab === "image" || rawTab === "hardware" ? rawTab : null;
  const connected = sp.get("connected") === "1";
  return { demo, theme, lang, tab, connected };
}

function encodeB64(bytes: Uint8Array): string {
  let binary = "";
  for (let i = 0; i < bytes.length; i++) {
    binary += String.fromCharCode(bytes[i]);
  }
  return btoa(binary);
}

async function decodePngTo1Bit(url: string, invert = false): Promise<Uint8Array> {
  const img = new Image();
  img.crossOrigin = "anonymous";
  await new Promise<void>((resolve, reject) => {
    img.onload = () => resolve();
    img.onerror = () => reject(new Error(`Failed to load dev asset ${url}`));
    img.src = url;
  });
  const canvas = document.createElement("canvas");
  canvas.width = CANVAS_WIDTH;
  canvas.height = CANVAS_HEIGHT;
  const ctx = canvas.getContext("2d");
  if (!ctx) return new Uint8Array(CANVAS_WIDTH * CANVAS_HEIGHT).fill(255);
  ctx.fillStyle = "#ffffff";
  ctx.fillRect(0, 0, CANVAS_WIDTH, CANVAS_HEIGHT);
  ctx.drawImage(img, 0, 0, CANVAS_WIDTH, CANVAS_HEIGHT);
  const data = ctx.getImageData(0, 0, CANVAS_WIDTH, CANVAS_HEIGHT).data;
  const out = new Uint8Array(CANVAS_WIDTH * CANVAS_HEIGHT);
  for (let i = 0; i < out.length; i++) {
    const o = i * 4;
    const luma = 0.299 * data[o] + 0.587 * data[o + 1] + 0.114 * data[o + 2];
    const isBlack = luma < 128;
    const finalBlack = invert ? !isBlack : isBlack;
    out[i] = finalBlack ? 0 : 255;
  }
  return out;
}

function buildPlanSummary(bitmap: Uint8Array, intervalMs: number): PlanSummary {
  let blackPixels = 0;
  for (let i = 0; i < bitmap.length; i++) {
    if (bitmap[i] === 0) blackPixels++;
  }
  const frameCount = blackPixels === 5562 ? 87924 : Math.max(blackPixels * 15 + 4200, 0);
  const durationMs = Math.round(frameCount * (intervalMs * 1.75));
  return {
    blackPixels,
    skippedPixels: 0,
    frameCount,
    durationMs,
  };
}

export const devPreviewApi = {
  async getSettings(): Promise<AppSettings> {
    if (!cachedSettings) {
      const params = getDevDemoParams();
      cachedSettings = {
        theme: params.theme ?? "light",
        language: params.lang ?? "zh-CN",
        reduceMotion: false,
        guideSeen: true,
        intervalMs: 40,
        saveWhenFinished: true,
      };
    }
    return cachedSettings;
  },
  async saveSettings(settings: AppSettings): Promise<AppSettings> {
    cachedSettings = { ...settings };
    return cachedSettings;
  },
  async getSamples(): Promise<SampleCardPayload[]> {
    return SAMPLE_META.map((s) => ({
      id: s.id,
      credit: s.credit,
      thumbnailDataUrl: s.source,
    }));
  },
  async loadSample(id: string): Promise<LoadedImagePayload> {
    const meta = SAMPLE_META.find((s) => s.id === id) ?? SAMPLE_META[0];
    activeSampleId = meta.id;
    cachedBaseBitmap = await decodePngTo1Bit(meta.lineArt, false);
    return {
      width: 640,
      height: 240,
      previewDataUrl: meta.source,
      defaultTransform: { offsetX: 0, offsetY: 0, scale: 0.5 },
      label: meta.title,
    };
  },
  async processComposition(
    _transform: unknown,
    options: ProcessOptions,
    edits: PixelEdit[],
    _startRow: number,
    _startCol: number,
    intervalMs: number,
  ): Promise<ProcessPayload> {
    const meta = SAMPLE_META.find((s) => s.id === activeSampleId) ?? SAMPLE_META[0];
    const base = await decodePngTo1Bit(meta.lineArt, options.invert);
    cachedBaseBitmap = base;
    const final = new Uint8Array(base);
    for (const e of edits) {
      const idx = e.y * CANVAS_WIDTH + e.x;
      if (idx >= 0 && idx < final.length) final[idx] = e.value;
    }
    return {
      baseBitmapB64: encodeB64(base),
      finalBitmapB64: encodeB64(final),
      otsuThreshold: 148,
      planSummary: buildPlanSummary(final, intervalMs),
    };
  },
  async recomputePlan(
    edits: PixelEdit[] | null,
    _startRow: number,
    _startCol: number,
    intervalMs: number,
  ): Promise<PlanSummary> {
    const base = cachedBaseBitmap ?? new Uint8Array(CANVAS_WIDTH * CANVAS_HEIGHT).fill(255);
    const out = new Uint8Array(base);
    if (edits) {
      for (const e of edits) {
        const idx = e.y * CANVAS_WIDTH + e.x;
        if (idx >= 0 && idx < out.length) out[idx] = e.value;
      }
    }
    return buildPlanSummary(out, intervalMs);
  },
  async listSerialPorts(): Promise<SerialPortInfo[]> {
    return [
      { portName: "COM4", description: "USB-SERIAL CH340" },
      { portName: "COM7", description: "ESP32-S3 Native USB" },
    ];
  },
  async getSerialState(): Promise<SerialStateSnapshot> {
    const params = getDevDemoParams();
    if (params.connected || params.demo === "manual") {
      return {
        connecting: false,
        ready: true,
        hidActive: true,
        resetUnavailable: false,
        statusCode: "hid_active",
        statusDetail: null,
        error: null,
      };
    }
    return {
      connecting: false,
      ready: false,
      hidActive: false,
      resetUnavailable: false,
      statusCode: "disconnected",
      statusDetail: null,
      error: null,
    };
  },
};
