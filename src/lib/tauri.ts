import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { open, save } from "@tauri-apps/plugin-dialog";
import { openUrl } from "@tauri-apps/plugin-opener";
import { isTauriRuntime } from "./window";
import type {
  AppSettings,
  CompositionTransform,
  DrawingProgressPayload,
  DrawingStatePayload,
  FlashProgressPayload,
  LoadedImagePayload,
  PixelEdit,
  PlanSummary,
  ProcessOptions,
  ProcessPayload,
  SampleCardPayload,
  SerialPortInfo,
  SerialStateSnapshot,
} from "./types";

const useDevBridge = () => import.meta.env.DEV && !isTauriRuntime();

async function devApi() {
  if (!import.meta.env.DEV) {
    throw new Error("Dev preview bridge is disabled in production builds");
  }
  const mod = await import("./devPreview");
  return mod.devPreviewApi;
}

export function decodeBitmapB64(b64: string): Uint8Array {
  const binary = atob(b64);
  const out = new Uint8Array(binary.length);
  for (let i = 0; i < binary.length; i++) {
    out[i] = binary.charCodeAt(i);
  }
  return out;
}

export const api = {
  getSettings: async () =>
    useDevBridge() ? (await devApi()).getSettings() : invoke<AppSettings>("get_settings"),
  saveSettings: async (settings: AppSettings) =>
    useDevBridge()
      ? (await devApi()).saveSettings(settings)
      : invoke<AppSettings>("save_settings", { settings }),
  getSamples: async () =>
    useDevBridge() ? (await devApi()).getSamples() : invoke<SampleCardPayload[]>("get_samples"),
  loadSample: async (id: string) =>
    useDevBridge()
      ? (await devApi()).loadSample(id)
      : invoke<LoadedImagePayload>("load_sample", { id }),
  importImagePath: (path: string) => invoke<LoadedImagePayload>("import_image_path", { path }),
  processComposition: async (
    transform: CompositionTransform,
    options: ProcessOptions,
    edits: PixelEdit[],
    startRow: number,
    startCol: number,
    intervalMs: number,
    saveWhenFinished: boolean,
  ) =>
    useDevBridge()
      ? (await devApi()).processComposition(
          transform,
          options,
          edits,
          startRow,
          startCol,
          intervalMs,
        )
      : invoke<ProcessPayload>("process_composition", {
          transform,
          options,
          edits,
          startRow,
          startCol,
          intervalMs,
          saveWhenFinished,
        }),
  recomputePlan: async (
    edits: PixelEdit[] | null,
    startRow: number,
    startCol: number,
    intervalMs: number,
    saveWhenFinished: boolean,
  ) =>
    useDevBridge()
      ? (await devApi()).recomputePlan(edits, startRow, startCol, intervalMs)
      : invoke<PlanSummary>("recompute_plan", {
          edits,
          startRow,
          startCol,
          intervalMs,
          saveWhenFinished,
        }),
  exportPng: async (path: string) => {
    if (useDevBridge()) return;
    return invoke<void>("export_png", { path });
  },
  listSerialPorts: async () =>
    useDevBridge()
      ? (await devApi()).listSerialPorts()
      : invoke<SerialPortInfo[]>("list_serial_ports"),
  getSerialState: async () =>
    useDevBridge()
      ? (await devApi()).getSerialState()
      : invoke<SerialStateSnapshot>("get_serial_state"),
  connectSerial: async (port: string) => {
    if (useDevBridge()) return;
    return invoke<void>("connect_serial", { port });
  },
  disconnectSerial: async () => {
    if (useDevBridge()) return;
    return invoke<void>("disconnect_serial");
  },
  sendManualAction: async (action: number) => {
    if (useDevBridge()) return;
    return invoke<void>("send_manual_action", { action });
  },
  startDrawing: (
    startRow: number,
    startCol: number,
    intervalMs: number,
    saveWhenFinished: boolean,
  ) =>
    invoke<PlanSummary>("start_drawing", {
      startRow,
      startCol,
      intervalMs,
      saveWhenFinished,
    }),
  pauseDrawing: () => invoke<void>("pause_drawing"),
  resumeDrawing: () => invoke<void>("resume_drawing"),
  stopDrawing: () => invoke<void>("stop_drawing"),
  startFlash: async (port: string) => {
    if (useDevBridge()) return;
    return invoke<void>("start_flash", { port });
  },
  cancelFlash: async () => {
    if (useDevBridge()) return;
    return invoke<void>("cancel_flash");
  },
  async pickImageDialog(title: string): Promise<string | null> {
    if (useDevBridge()) return null;
    const selected = await open({
      title,
      multiple: false,
      filters: [
        {
          name: "Images",
          extensions: [
            "png",
            "jpg",
            "jpeg",
            "bmp",
            "webp",
            "tif",
            "tiff",
            "pbm",
            "pgm",
            "ppm",
            "gif",
            "svg",
          ],
        },
      ],
    });
    return typeof selected === "string" ? selected : null;
  },
  savePngDialog: async (title: string) => {
    if (useDevBridge()) return null;
    return save({
      title,
      defaultPath: "drawing.png",
      filters: [{ name: "PNG", extensions: ["png"] }],
    });
  },
  openExternalUrl: async (url: string) => {
    if (useDevBridge()) {
      window.open(url, "_blank", "noopener,noreferrer");
      return;
    }
    return openUrl(url);
  },
  onSerialState: async (cb: (payload: SerialStateSnapshot) => void): Promise<UnlistenFn> =>
    useDevBridge()
      ? () => {}
      : listen<SerialStateSnapshot>("serial:state", (e) => cb(e.payload)),
  onDrawingProgress: async (cb: (payload: DrawingProgressPayload) => void): Promise<UnlistenFn> =>
    useDevBridge()
      ? () => {}
      : listen<DrawingProgressPayload>("drawing:progress", (e) => cb(e.payload)),
  onDrawingState: async (cb: (payload: DrawingStatePayload) => void): Promise<UnlistenFn> =>
    useDevBridge()
      ? () => {}
      : listen<DrawingStatePayload>("drawing:state", (e) => cb(e.payload)),
  onFlashProgress: async (cb: (payload: FlashProgressPayload) => void): Promise<UnlistenFn> =>
    useDevBridge()
      ? () => {}
      : listen<FlashProgressPayload>("flash:progress", (e) => cb(e.payload)),
};
