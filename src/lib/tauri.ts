import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { open, save } from "@tauri-apps/plugin-dialog";
import { openUrl } from "@tauri-apps/plugin-opener";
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

export function decodeBitmapB64(b64: string): Uint8Array {
  const binary = atob(b64);
  const out = new Uint8Array(binary.length);
  for (let i = 0; i < binary.length; i++) {
    out[i] = binary.charCodeAt(i);
  }
  return out;
}

export const api = {
  getSettings: () => invoke<AppSettings>("get_settings"),
  saveSettings: (settings: AppSettings) => invoke<AppSettings>("save_settings", { settings }),
  getSamples: () => invoke<SampleCardPayload[]>("get_samples"),
  loadSample: (id: string) => invoke<LoadedImagePayload>("load_sample", { id }),
  importImagePath: (path: string) => invoke<LoadedImagePayload>("import_image_path", { path }),
  processComposition: (
    transform: CompositionTransform,
    options: ProcessOptions,
    edits: PixelEdit[],
    startRow: number,
    startCol: number,
    intervalMs: number,
    saveWhenFinished: boolean,
  ) =>
    invoke<ProcessPayload>("process_composition", {
      transform,
      options,
      edits,
      startRow,
      startCol,
      intervalMs,
      saveWhenFinished,
    }),
  recomputePlan: (
    edits: PixelEdit[] | null,
    startRow: number,
    startCol: number,
    intervalMs: number,
    saveWhenFinished: boolean,
  ) =>
    invoke<PlanSummary>("recompute_plan", {
      edits,
      startRow,
      startCol,
      intervalMs,
      saveWhenFinished,
    }),
  exportPng: (path: string) => invoke<void>("export_png", { path }),
  listSerialPorts: () => invoke<SerialPortInfo[]>("list_serial_ports"),
  getSerialState: () => invoke<SerialStateSnapshot>("get_serial_state"),
  connectSerial: (port: string) => invoke<void>("connect_serial", { port }),
  disconnectSerial: () => invoke<void>("disconnect_serial"),
  sendManualAction: (action: number) => invoke<void>("send_manual_action", { action }),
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
  startFlash: (port: string) => invoke<void>("start_flash", { port }),
  cancelFlash: () => invoke<void>("cancel_flash"),
  async pickImageDialog(title: string): Promise<string | null> {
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
  savePngDialog: (title: string) =>
    save({
      title,
      defaultPath: "drawing.png",
      filters: [{ name: "PNG", extensions: ["png"] }],
    }),
  openExternalUrl: (url: string) => openUrl(url),
  onSerialState: (cb: (payload: SerialStateSnapshot) => void): Promise<UnlistenFn> =>
    listen<SerialStateSnapshot>("serial:state", (e) => cb(e.payload)),
  onDrawingProgress: (cb: (payload: DrawingProgressPayload) => void): Promise<UnlistenFn> =>
    listen<DrawingProgressPayload>("drawing:progress", (e) => cb(e.payload)),
  onDrawingState: (cb: (payload: DrawingStatePayload) => void): Promise<UnlistenFn> =>
    listen<DrawingStatePayload>("drawing:state", (e) => cb(e.payload)),
  onFlashProgress: (cb: (payload: FlashProgressPayload) => void): Promise<UnlistenFn> =>
    listen<FlashProgressPayload>("flash:progress", (e) => cb(e.payload)),
};
