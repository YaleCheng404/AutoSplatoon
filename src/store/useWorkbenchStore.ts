import { create } from "zustand";
import { api, decodeBitmapB64 } from "../lib/tauri";
import { isTauriRuntime } from "../lib/window";
import {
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
  type SampleCardPayload,
  type SerialPortInfo,
  type SerialStateSnapshot,
} from "../lib/types";

export type ViewMode = "preview" | "composition" | "split";
export type TouchupTool = "hand" | "pen" | "eraser";
export type InspectorTab = "image" | "hardware";
export type SplitOrientation = "vertical" | "horizontal";

const DEFAULT_OPTIONS: ProcessOptions = {
  preset: "lineArt",
  detail: 50,
  denoise: 1,
  thickness: 1,
  threshold: 160,
  halftoneSize: "4",
  brightness: 0,
  contrast: 0,
  sharpen: 0,
  invert: false,
};

function mergeEditsMap(base: Uint8Array | null, map: Map<number, 0 | 255>): Uint8Array | null {
  if (!base) return null;
  const out = new Uint8Array(base);
  map.forEach((val, idx) => {
    out[idx] = val;
  });
  return out;
}

function mapToPixelEdits(map: Map<number, 0 | 255>): PixelEdit[] {
  const out: PixelEdit[] = [];
  map.forEach((value, idx) => {
    out.push({ x: idx % CANVAS_WIDTH, y: Math.floor(idx / CANVAS_WIDTH), value });
  });
  return out;
}

let processSeq = 0;
let debounceHandle: number | null = null;

interface WorkbenchStore {
  settings: AppSettings;
  samples: SampleCardPayload[];
  loadedImage: LoadedImagePayload | null;
  transform: CompositionTransform;
  options: ProcessOptions;
  baseBitmap: Uint8Array | null;
  finalBitmap: Uint8Array | null;
  otsuThreshold: number;
  planSummary: PlanSummary | null;
  processing: boolean;
  processError: string | null;
  toast: { message: string; kind: "info" | "success" | "error" } | null;

  // Touch-up state (sparse delta mask + undo/redo stroke stacks)
  editMap: Map<number, 0 | 255>;
  undoStack: Array<Array<{ idx: number; prev: 0 | 255 | null; next: 0 | 255 | null }>>;
  redoStack: Array<Array<{ idx: number; prev: 0 | 255 | null; next: 0 | 255 | null }>>;
  viewMode: ViewMode;
  splitOrientation: SplitOrientation;
  pixelGrid: boolean;
  touchupTool: TouchupTool;

  // Drawing settings
  startRow: number;
  startCol: number;
  intervalMs: number;
  saveWhenFinished: boolean;

  // Hardware & task state
  ports: SerialPortInfo[];
  selectedPort: string;
  serial: SerialStateSnapshot;
  drawingState: DrawingStatePayload["state"];
  drawingProgress: DrawingProgressPayload | null;
  overrunMs: number | null;
  lastElapsedMs: number;

  // UI chrome
  inspectorOpen: boolean;
  inspectorTab: InspectorTab;
  manualModalOpen: boolean;
  flashModalOpen: boolean;
  guideModalOpen: boolean;
  flashLogs: string[];
  flashPercent: number;
  flashing: boolean;
  flashDone: boolean;
  flashSuccess: boolean;
  flashCanceled: boolean;
  flashError: string | null;

  // Actions
  init: () => Promise<void>;
  updateSettings: (patch: Partial<AppSettings>) => Promise<void>;
  showToast: (message: string, kind?: "info" | "success" | "error") => void;
  clearToast: () => void;
  setViewMode: (mode: ViewMode) => void;
  setSplitOrientation: (dir: SplitOrientation) => void;
  setPixelGrid: (v: boolean) => void;
  setTouchupTool: (tool: TouchupTool) => void;
  setInspectorOpen: (open: boolean) => void;
  setInspectorTab: (tab: InspectorTab) => void;
  openHardwareInspector: () => void;
  returnToGallery: () => void;
  setManualModalOpen: (open: boolean) => void;
  setFlashModalOpen: (open: boolean) => void;
  setGuideModalOpen: (open: boolean) => void;

  loadSample: (id: string) => Promise<void>;
  applyLoadedImage: (payload: LoadedImagePayload, resetOptions?: boolean) => void;
  setTransform: (tf: CompositionTransform) => void;
  resetComposition: () => void;
  updateOptions: (patch: Partial<ProcessOptions>) => void;
  resetTone: () => void;
  scheduleProcess: (immediate?: boolean) => void;

  commitStroke: (changes: Array<{ idx: number; prev: 0 | 255 | null; next: 0 | 255 | null }>) => void;
  undoEdit: () => void;
  redoEdit: () => void;
  clearAllEdits: () => void;

  setDrawingParams: (patch: Partial<{ startRow: number; startCol: number; intervalMs: number; saveWhenFinished: boolean }>) => void;
  refreshPorts: () => Promise<void>;
  setSelectedPort: (port: string) => void;
  connectPort: () => Promise<void>;
  disconnectPort: () => Promise<void>;
  startDrawing: () => Promise<void>;
  pauseDrawing: () => Promise<void>;
  resumeDrawing: () => Promise<void>;
  stopDrawing: () => Promise<void>;
  startFlash: () => Promise<void>;
  cancelFlash: () => Promise<void>;
  handleSerialEvent: (s: SerialStateSnapshot) => void;
  handleDrawingProgress: (p: DrawingProgressPayload) => void;
  handleDrawingState: (s: DrawingStatePayload) => void;
  handleFlashProgress: (p: FlashProgressPayload) => void;
}

export const useWorkbenchStore = create<WorkbenchStore>((set, get) => ({
  settings: {
    theme: "system",
    language: "system",
    reduceMotion: false,
    guideSeen: true,
    intervalMs: 40,
    saveWhenFinished: true,
  },
  samples: [],
  loadedImage: null,
  transform: { offsetX: 0, offsetY: 0, scale: 1 },
  options: { ...DEFAULT_OPTIONS },
  baseBitmap: null,
  finalBitmap: null,
  otsuThreshold: 128,
  planSummary: null,
  processing: false,
  processError: null,
  toast: null,

  editMap: new Map(),
  undoStack: [],
  redoStack: [],
  viewMode: "preview",
  splitOrientation: "vertical",
  pixelGrid: false,
  touchupTool: "hand",

  startRow: 0,
  startCol: 0,
  intervalMs: 40,
  saveWhenFinished: true,

  ports: [],
  selectedPort: "",
  serial: {
    connecting: false,
    ready: false,
    hidActive: false,
    resetUnavailable: false,
    statusCode: "disconnected",
    statusDetail: null,
    error: null,
  },
  drawingState: "idle",
  drawingProgress: null,
  overrunMs: null,
  lastElapsedMs: 0,

  inspectorOpen: false,
  inspectorTab: "image",
  manualModalOpen: false,
  flashModalOpen: false,
  guideModalOpen: false,
  flashLogs: [],
  flashPercent: 0,
  flashing: false,
  flashDone: false,
  flashSuccess: false,
  flashCanceled: false,
  flashError: null,

  async init() {
    const [settings, samples, serial] = await Promise.all([
      api.getSettings(),
      api.getSamples(),
      api.getSerialState(),
    ]);
    set({
      settings,
      samples,
      serial,
      intervalMs: settings.intervalMs,
      saveWhenFinished: settings.saveWhenFinished,
      guideModalOpen: !settings.guideSeen,
    });
    await get().refreshPorts();

    if (import.meta.env.DEV && !isTauriRuntime()) {
      const { getDevDemoParams } = await import("../lib/devPreview");
      const params = getDevDemoParams();
      if (params.demo && params.demo !== "gallery") {
        await get().loadSample("squid-party");
        if (params.demo === "split") {
          set({ viewMode: "split", splitOrientation: "vertical" });
        } else if (params.demo === "manual") {
          set({ manualModalOpen: true });
        } else if (params.demo === "flash") {
          set({
            flashModalOpen: true,
            inspectorTab: "hardware",
          });
        } else if (params.demo === "guide") {
          set({ guideModalOpen: true });
        }
      } else if (params.demo === "gallery") {
        set({
          loadedImage: null,
          inspectorOpen: false,
          guideModalOpen: false,
        });
      }
      if (params.tab) {
        set({ inspectorTab: params.tab, inspectorOpen: true });
      }
    }
  },

  async updateSettings(patch) {
    const next = { ...get().settings, ...patch };
    set({ settings: next });
    try {
      const saved = await api.saveSettings(next);
      set({ settings: saved });
    } catch {
      // Keep local choice responsive even if disk write fails.
    }
  },

  showToast(message, kind = "info") {
    set({ toast: { message, kind } });
    window.setTimeout(() => {
      if (get().toast?.message === message) {
        set({ toast: null });
      }
    }, 3200);
  },

  clearToast: () => set({ toast: null }),
  setViewMode: (viewMode) => set({ viewMode }),
  setSplitOrientation: (splitOrientation) => set({ splitOrientation }),
  setPixelGrid: (pixelGrid) => set({ pixelGrid }),
  setTouchupTool: (touchupTool) => set({ touchupTool }),
  setInspectorOpen: (inspectorOpen) => set({ inspectorOpen }),
  setInspectorTab: (inspectorTab) => set({ inspectorTab }),
  openHardwareInspector: () => set({ inspectorOpen: true, inspectorTab: "hardware" }),
  returnToGallery: () => {
    const s = get();
    if (s.drawingState === "running" || s.drawingState === "paused") return;
    set({
      loadedImage: null,
      baseBitmap: null,
      finalBitmap: null,
      planSummary: null,
      editMap: new Map(),
      undoStack: [],
      redoStack: [],
      inspectorOpen: false,
      viewMode: "preview",
      touchupTool: "hand",
    });
  },
  setManualModalOpen: (manualModalOpen) => set({ manualModalOpen }),
  setFlashModalOpen: (flashModalOpen) => {
    if (flashModalOpen && get().flashing) return;
    set({
      flashModalOpen,
      ...(flashModalOpen
        ? {
            flashLogs: [],
            flashPercent: 0,
            flashDone: false,
            flashSuccess: false,
            flashCanceled: false,
            flashError: null,
          }
        : {}),
    });
  },
  setGuideModalOpen: (guideModalOpen) => {
    set({ guideModalOpen });
    if (!guideModalOpen && !get().settings.guideSeen) {
      void get().updateSettings({ guideSeen: true });
    }
  },

  async loadSample(id) {
    if (get().drawingState === "running" || get().drawingState === "paused") return;
    const payload = await api.loadSample(id);
    get().applyLoadedImage(payload, true);
  },

  applyLoadedImage(payload, resetOptions = false) {
    set((s) => ({
      loadedImage: payload,
      transform: payload.defaultTransform,
      options: resetOptions ? { ...DEFAULT_OPTIONS } : s.options,
      baseBitmap: null,
      finalBitmap: null,
      planSummary: null,
      editMap: new Map(),
      undoStack: [],
      redoStack: [],
      touchupTool: "hand",
      viewMode: s.viewMode === "composition" ? "preview" : s.viewMode,
      drawingState: s.drawingState === "finished" ? "idle" : s.drawingState,
      drawingProgress: null,
      inspectorOpen: window.innerWidth >= 1024 ? true : s.inspectorOpen,
      inspectorTab: "image",
    }));
    get().scheduleProcess(true);
  },

  setTransform(transform) {
    set({ transform });
    get().scheduleProcess(false);
  },

  resetComposition() {
    const img = get().loadedImage;
    if (!img) return;
    set({ transform: img.defaultTransform });
    get().scheduleProcess(true);
  },

  updateOptions(patch) {
    set((s) => ({ options: { ...s.options, ...patch } }));
    get().scheduleProcess(false);
  },

  resetTone() {
    set((s) => ({
      options: { ...s.options, brightness: 0, contrast: 0, sharpen: 0 },
    }));
    get().scheduleProcess(true);
  },

  scheduleProcess(immediate = false) {
    if (!get().loadedImage) return;
    if (get().drawingState === "running" || get().drawingState === "paused") return;
    if (debounceHandle !== null) {
      window.clearTimeout(debounceHandle);
      debounceHandle = null;
    }
    const seq = ++processSeq;
    set({ processing: true, processError: null });

    const run = async () => {
      const s = get();
      if (!s.loadedImage) return;
      try {
        const res = await api.processComposition(
          s.transform,
          s.options,
          mapToPixelEdits(s.editMap),
          s.startRow,
          s.startCol,
          s.intervalMs,
          s.saveWhenFinished,
        );
        if (seq !== processSeq) return;
        set({
          processing: false,
          baseBitmap: decodeBitmapB64(res.baseBitmapB64),
          finalBitmap: decodeBitmapB64(res.finalBitmapB64),
          otsuThreshold: res.otsuThreshold,
          planSummary: res.planSummary,
          processError: null,
        });
      } catch (err) {
        if (seq !== processSeq) return;
        set({
          processing: false,
          processError: err instanceof Error ? err.message : String(err),
        });
      }
    };

    if (immediate) {
      void run();
    } else {
      debounceHandle = window.setTimeout(() => {
        debounceHandle = null;
        void run();
      }, 45);
    }
  },

  commitStroke(changes) {
    if (changes.length === 0) return;
    const s = get();
    const nextMap = new Map(s.editMap);
    for (const c of changes) {
      if (c.next === null) nextMap.delete(c.idx);
      else nextMap.set(c.idx, c.next);
    }
    const nextBitmap = mergeEditsMap(s.baseBitmap, nextMap);
    set({
      editMap: nextMap,
      undoStack: [...s.undoStack.slice(-49), changes],
      redoStack: [],
      finalBitmap: nextBitmap,
    });
    void api
      .recomputePlan(mapToPixelEdits(nextMap), s.startRow, s.startCol, s.intervalMs, s.saveWhenFinished)
      .then((planSummary) => set({ planSummary }))
      .catch(() => {});
  },

  undoEdit() {
    const s = get();
    if (s.undoStack.length === 0) return;
    const last = s.undoStack[s.undoStack.length - 1];
    const nextMap = new Map(s.editMap);
    for (const c of last) {
      if (c.prev === null) nextMap.delete(c.idx);
      else nextMap.set(c.idx, c.prev);
    }
    const nextBitmap = mergeEditsMap(s.baseBitmap, nextMap);
    set({
      editMap: nextMap,
      undoStack: s.undoStack.slice(0, -1),
      redoStack: [...s.redoStack, last],
      finalBitmap: nextBitmap,
    });
    void api
      .recomputePlan(mapToPixelEdits(nextMap), s.startRow, s.startCol, s.intervalMs, s.saveWhenFinished)
      .then((planSummary) => set({ planSummary }))
      .catch(() => {});
  },

  redoEdit() {
    const s = get();
    if (s.redoStack.length === 0) return;
    const next = s.redoStack[s.redoStack.length - 1];
    const nextMap = new Map(s.editMap);
    for (const c of next) {
      if (c.next === null) nextMap.delete(c.idx);
      else nextMap.set(c.idx, c.next);
    }
    const nextBitmap = mergeEditsMap(s.baseBitmap, nextMap);
    set({
      editMap: nextMap,
      undoStack: [...s.undoStack, next],
      redoStack: s.redoStack.slice(0, -1),
      finalBitmap: nextBitmap,
    });
    void api
      .recomputePlan(mapToPixelEdits(nextMap), s.startRow, s.startCol, s.intervalMs, s.saveWhenFinished)
      .then((planSummary) => set({ planSummary }))
      .catch(() => {});
  },

  clearAllEdits() {
    const s = get();
    if (s.editMap.size === 0) return;
    const changes: Array<{ idx: number; prev: 0 | 255 | null; next: 0 | 255 | null }> = [];
    s.editMap.forEach((val, idx) => changes.push({ idx, prev: val, next: null }));
    const nextMap = new Map<number, 0 | 255>();
    set({
      editMap: nextMap,
      undoStack: [...s.undoStack.slice(-49), changes],
      redoStack: [],
      finalBitmap: s.baseBitmap ? new Uint8Array(s.baseBitmap) : null,
    });
    void api
      .recomputePlan([], s.startRow, s.startCol, s.intervalMs, s.saveWhenFinished)
      .then((planSummary) => set({ planSummary }))
      .catch(() => {});
  },

  setDrawingParams(patch) {
    set(patch);
    const s = get();
    if (patch.intervalMs !== undefined || patch.saveWhenFinished !== undefined) {
      void s.updateSettings({
        intervalMs: s.intervalMs,
        saveWhenFinished: s.saveWhenFinished,
      });
    }
    if (s.baseBitmap) {
      void api
        .recomputePlan(null, s.startRow, s.startCol, s.intervalMs, s.saveWhenFinished)
        .then((planSummary) => set({ planSummary }))
        .catch(() => {});
    }
  },

  async refreshPorts() {
    if (get().serial.connecting) return;
    const ports = await api.listSerialPorts();
    const current = get().selectedPort;
    const exists = ports.some((p) => p.portName === current);
    set({
      ports,
      selectedPort: exists ? current : ports[0]?.portName ?? "",
    });
  },

  setSelectedPort: (selectedPort) => set({ selectedPort }),

  async connectPort() {
    const s = get();
    if (s.serial.connecting || !s.selectedPort) return;
    await api.connectSerial(s.selectedPort);
  },

  async disconnectPort() {
    await api.disconnectSerial();
    set({ manualModalOpen: false });
  },

  async startDrawing() {
    const s = get();
    if (s.processing || !s.finalBitmap || !s.serial.ready || !s.serial.hidActive) return;
    set({ overrunMs: null, lastElapsedMs: 0, drawingProgress: null, touchupTool: "hand" });
    try {
      const summary = await api.startDrawing(s.startRow, s.startCol, s.intervalMs, s.saveWhenFinished);
      set({ planSummary: summary, drawingState: "running" });
    } catch (err) {
      get().showToast(err instanceof Error ? err.message : String(err), "error");
    }
  },

  async pauseDrawing() {
    await api.pauseDrawing();
  },

  async resumeDrawing() {
    set({ overrunMs: null });
    await api.resumeDrawing();
  },

  async stopDrawing() {
    await api.stopDrawing();
  },

  async startFlash() {
    const port = get().selectedPort;
    if (!port || get().flashing) return;
    set({
      flashing: true,
      flashDone: false,
      flashSuccess: false,
      flashCanceled: false,
      flashError: null,
      flashPercent: 0,
      flashLogs: [],
    });
    try {
      await api.startFlash(port);
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      set((s) => ({
        flashing: false,
        flashDone: true,
        flashSuccess: false,
        flashCanceled: false,
        flashError: msg,
        flashLogs: [...s.flashLogs, msg],
      }));
    }
  },

  async cancelFlash() {
    await api.cancelFlash();
  },

  handleSerialEvent(serial) {
    set((s) => ({
      serial,
      manualModalOpen: !serial.ready && !serial.connecting ? false : s.manualModalOpen,
    }));
  },

  handleDrawingProgress(drawingProgress) {
    set({ drawingProgress, lastElapsedMs: drawingProgress.elapsedMs });
  },

  handleDrawingState(payload) {
    set((s) => ({
      drawingState: payload.state,
      overrunMs: payload.state === "overrun" ? payload.lateByMs ?? null : s.overrunMs,
      lastElapsedMs: payload.elapsedMs ?? s.lastElapsedMs,
    }));
  },

  handleFlashProgress(p) {
    set((s) => ({
      flashPercent: p.percent,
      flashLogs: p.logLine ? [...s.flashLogs.slice(-200), p.logLine] : s.flashLogs,
      flashing: !p.done,
      flashDone: p.done,
      flashSuccess: p.success,
      flashCanceled: Boolean(p.canceled),
      flashError: p.error ?? null,
    }));
  },
}));
