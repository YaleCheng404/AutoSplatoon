import { useEffect, useState } from "react";
import { UploadCloud } from "lucide-react";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { HeaderBar } from "./components/HeaderBar";
import { SampleGallery } from "./components/SampleGallery";
import { CanvasWorkbench } from "./components/CanvasWorkbench";
import { InspectorPanel } from "./components/InspectorPanel";
import { TaskStrip } from "./components/TaskStrip";
import { ManualControlModal } from "./components/ManualControlModal";
import { FlashFirmwareModal } from "./components/FlashFirmwareModal";
import { QuickGuideModal } from "./components/QuickGuideModal";
import { useWorkbenchStore } from "./store/useWorkbenchStore";
import { api } from "./lib/tauri";
import { isTauriRuntime } from "./lib/window";
import { formatText, getDict, resolveLanguage } from "./i18n";

export default function App() {
  const {
    settings,
    loadedImage,
    inspectorOpen,
    toast,
    init,
    handleSerialEvent,
    handleDrawingProgress,
    handleDrawingState,
    handleFlashProgress,
    applyLoadedImage,
    showToast,
    setInspectorOpen,
  } = useWorkbenchStore();

  const lang = resolveLanguage(settings.language);
  const t = getDict(lang);
  const [isDraggingFile, setIsDraggingFile] = useState(false);

  // Boot state + native event subscriptions
  useEffect(() => {
    void init();
    const unsubs: Array<() => void> = [];

    void api.onSerialState(handleSerialEvent).then((u) => unsubs.push(u));
    void api.onDrawingProgress(handleDrawingProgress).then((u) => unsubs.push(u));
    void api.onDrawingState(handleDrawingState).then((u) => unsubs.push(u));
    void api.onFlashProgress(handleFlashProgress).then((u) => unsubs.push(u));

    if (isTauriRuntime()) {
      void getCurrentWebview()
        .onDragDropEvent(async (event) => {
          if (event.payload.type === "enter" || event.payload.type === "over") {
            setIsDraggingFile(true);
          } else if (event.payload.type === "leave") {
            setIsDraggingFile(false);
          } else if (event.payload.type === "drop") {
            setIsDraggingFile(false);
            const path = event.payload.paths?.[0];
            if (!path) return;
            try {
              const payload = await api.importImagePath(path);
              applyLoadedImage(payload, false);
            } catch (err) {
              showToast(
                formatText(
                  getDict(resolveLanguage(useWorkbenchStore.getState().settings.language))
                    .importFailed,
                  { error: String(err) },
                ),
                "error",
              );
            }
          }
        })
        .then((u) => unsubs.push(u));
    }

    return () => {
      unsubs.forEach((u) => u());
    };
  }, [init, handleSerialEvent, handleDrawingProgress, handleDrawingState, handleFlashProgress, applyLoadedImage, showToast]);

  // Apply theme, theme-color meta, reduce-motion, and document lang
  useEffect(() => {
    const mq = window.matchMedia("(prefers-color-scheme: dark)");
    const apply = () => {
      const resolved =
        settings.theme === "system" ? (mq.matches ? "dark" : "light") : settings.theme;
      document.documentElement.setAttribute("data-theme", resolved);
      document.documentElement.setAttribute(
        "data-reduce-motion",
        settings.reduceMotion ? "true" : "false",
      );
      document.documentElement.lang = lang;
      const meta = document.querySelector('meta[name="theme-color"]:not([media])');
      if (meta) {
        meta.setAttribute("content", resolved === "dark" ? "#111318" : "#f5f6f3");
      }
    };
    apply();
    mq.addEventListener("change", apply);
    return () => mq.removeEventListener("change", apply);
  }, [settings.theme, settings.reduceMotion, lang]);

  // Global keyboard shortcuts (instant, zero animation per motion-craft.md)
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      const target = e.target as HTMLElement | null;
      if (
        target &&
        (target.tagName === "INPUT" ||
          target.tagName === "TEXTAREA" ||
          target.tagName === "SELECT" ||
          target.isContentEditable)
      ) {
        return;
      }
      const state = useWorkbenchStore.getState();
      const mod = e.ctrlKey || e.metaKey;
      if (mod && e.key.toLowerCase() === "z") {
        e.preventDefault();
        if (e.shiftKey) state.redoEdit();
        else state.undoEdit();
        return;
      }
      if (mod && e.key.toLowerCase() === "y") {
        e.preventDefault();
        state.redoEdit();
        return;
      }

      if (
        !state.loadedImage ||
        state.manualModalOpen ||
        state.flashModalOpen ||
        state.guideModalOpen ||
        state.drawingState === "running" ||
        state.drawingState === "paused" ||
        mod ||
        e.altKey
      ) {
        return;
      }

      const k = e.key.toLowerCase();
      if (k === "h" || k === "v") {
        state.setTouchupTool("hand");
      } else if (k === "b") {
        state.setTouchupTool("pen");
      } else if (k === "e") {
        state.setTouchupTool("eraser");
      } else if (k === "g") {
        state.setPixelGrid(!state.pixelGrid);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  return (
    <div
      className="flex h-dvh w-full flex-col overflow-hidden"
      style={{
        backgroundColor: "var(--bg-app)",
        color: "var(--text-primary)",
        border: "1px solid var(--border)",
      }}
    >
      <HeaderBar />

      {/* Main Workspace */}
      <main className="relative flex min-h-0 flex-1 overflow-hidden">
        <div className="ceramic-stage-bg min-h-0 min-w-0 flex-1 overflow-hidden">
          {loadedImage ? <CanvasWorkbench /> : <SampleGallery />}
        </div>

        {/* Desktop docked dual-tab inspector */}
        {inspectorOpen && (
          <div className="hidden h-full min-h-0 w-[324px] shrink-0 lg:block">
            <InspectorPanel />
          </div>
        )}

        {/* Narrow-viewport slide-over drawer */}
        {inspectorOpen && (
          <div
            className="fixed inset-0 z-40 flex justify-end backdrop-blur-[2px] lg:hidden"
            style={{ backgroundColor: "var(--scrim)" }}
            onClick={() => setInspectorOpen(false)}
          >
            <div className="h-full w-[min(336px,92vw)]" onClick={(e) => e.stopPropagation()}>
              <InspectorPanel />
            </div>
          </div>
        )}
      </main>

      <TaskStrip />

      {/* Toast notification */}
      {toast && (
        <div
          className="ceramic-card modal-enter fixed bottom-16 right-4 z-50 max-w-sm px-4 py-2.5 text-[12.5px] font-medium"
          role="status"
          aria-live="polite"
          style={{
            backgroundColor:
              toast.kind === "error"
                ? "var(--magenta)"
                : toast.kind === "success"
                  ? "var(--lime)"
                  : "var(--bg-surface)",
            color:
              toast.kind === "error"
                ? "#ffffff"
                : toast.kind === "success"
                  ? "var(--lime-ink)"
                  : "var(--text-primary)",
            borderColor:
              toast.kind === "error"
                ? "var(--magenta)"
                : toast.kind === "success"
                  ? "var(--lime-line)"
                  : "var(--border-strong)",
            boxShadow: "var(--shadow-ceramic-lg)",
          }}
        >
          {toast.message}
        </div>
      )}

      <ManualControlModal />
      <FlashFirmwareModal />
      <QuickGuideModal />

      {/* Global file drag-and-drop overlay */}
      {isDraggingFile && (
        <div
          className="pointer-events-none fixed inset-0 z-50 flex items-center justify-center p-6 backdrop-blur-sm"
          style={{ backgroundColor: "var(--scrim)" }}
        >
          <div
            className="ceramic-card modal-enter turf-drop-band flex flex-col items-center gap-3.5 border-dashed px-12 py-9"
            style={{
              borderColor: "var(--lime-line)",
              backgroundColor: "var(--bg-surface)",
              boxShadow: "var(--shadow-ceramic-lg)",
            }}
          >
            <div
              className="flex h-14 w-14 items-center justify-center rounded-2xl"
              style={{
                backgroundColor: "var(--lime)",
                color: "var(--lime-ink)",
                boxShadow: "var(--shadow-lime)",
              }}
            >
              <UploadCloud className="h-7 w-7" />
            </div>
            <div className="text-[19px] font-semibold">{t.dropActiveTitle}</div>
          </div>
        </div>
      )}
    </div>
  );
}
