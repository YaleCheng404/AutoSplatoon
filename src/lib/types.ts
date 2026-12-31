export type ThemePreference = "system" | "light" | "dark";
export type LanguagePreference = "system" | "zh-CN" | "en";

export type Preset = "lineArt" | "inkXDog" | "threshold" | "atkinson" | "halftone";
export type HalftoneSize = "4" | "8";

export interface AppSettings {
  settingsVersion?: number;
  theme: ThemePreference;
  language: LanguagePreference;
  reduceMotion: boolean;
  guideSeen: boolean;
  intervalMs: number;
  saveWhenFinished: boolean;
}

export interface ProcessOptions {
  preset: Preset;
  detail: number;
  denoise: number;
  thickness: number;
  threshold: number;
  halftoneSize: HalftoneSize;
  brightness: number;
  contrast: number;
  sharpen: number;
  invert: boolean;
}

export interface CompositionTransform {
  offsetX: number;
  offsetY: number;
  scale: number;
}

export interface PixelEdit {
  x: number;
  y: number;
  value: 0 | 255;
}

export interface PlanSummary {
  blackPixels: number;
  skippedPixels: number;
  durationMs: number;
  frameCount: number;
}

export interface SampleCardPayload {
  id: string;
  credit: string;
  thumbnailDataUrl: string;
}

export interface LoadedImagePayload {
  width: number;
  height: number;
  previewDataUrl: string;
  defaultTransform: CompositionTransform;
  label: string;
}

export interface ProcessPayload {
  baseBitmapB64: string;
  finalBitmapB64: string;
  otsuThreshold: number;
  planSummary: PlanSummary;
}

export interface SerialPortInfo {
  portName: string;
  description: string;
}

export interface SerialStateSnapshot {
  connecting: boolean;
  ready: boolean;
  hidActive: boolean;
  resetUnavailable: boolean;
  statusCode: string;
  statusDetail: string | null;
  error: string | null;
}

export interface DrawingProgressPayload {
  currentFrame: number;
  totalFrames: number;
  percent: number;
  row: number;
  column: number;
  elapsedMs: number;
}

export interface DrawingStatePayload {
  state: "idle" | "running" | "paused" | "finished" | "stopped" | "overrun";
  lateByMs?: number | null;
  elapsedMs?: number | null;
}

export interface FlashProgressPayload {
  percent: number;
  logLine: string | null;
  done: boolean;
  success: boolean;
  canceled?: boolean;
  error: string | null;
}

export const CANVAS_WIDTH = 320;
export const CANVAS_HEIGHT = 120;
export const CANVAS_LEN = CANVAS_WIDTH * CANVAS_HEIGHT;
