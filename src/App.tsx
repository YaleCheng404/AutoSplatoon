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
import { api, isTauriRuntime } from "./lib/tauri";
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
              showToast(formatText(getDict(resolveLanguage(useWorkbenchStore.getState().settings.language)).importFailed, { error: String(err) }), "error");
            }
          }
        })
        .then((u) => unsubs.push(u));
    }

    return () => {
      unsubs.forEach((u) => u());
    };
  }, [init, handleSerialEvent, handleDrawingProgress, handleDrawingState, handleFlashProgress, applyLoadedImage, showToast]);

  // Apply theme & reduce motion attributes to document root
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
    };
    apply();
    mq.addEventListener("change", apply);
    return () => mq.removeEventListener("change", apply);
  }, [settings.theme, settings.reduceMotion, lang]);

  // Global keyboard shortcuts for pixel undo/redo (Ctrl/Cmd+Z, Ctrl/Cmd+Y)
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      const target = e.target as HTMLElement | null;
      if (target && (target.tagName === "INPUT" || target.tagName === "TEXTAREA" || target.tagName === "SELECT")) {
        return;
      }
      const mod = e.ctrlKey || e.metaKey;
      if (mod && e.key.toLowerCase() === "z") {
        e.preventDefault();
        if (e.shiftKey) useWorkbenchStore.getState().redoEdit();
        else useWorkbenchStore.getState().undoEdit();
      } else if (mod && e.key.toLowerCase() === "y") {
        e.preventDefault();
        useWorkbenchStore.getState().redoEdit();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  // Collapse inspector automatically when starting on narrow screens
  useEffect(() => {
    if (window.innerWidth < 1024) {
      setInspectorOpen(false);
    }
  }, [setInspectorOpen]);

  return (
    <div className="flex h-screen w-screen flex-col overflow-hidden" style={{ backgroundColor: "var(--bg-app)", color: "var(--text-primary)" }}>
      {!isTauriRuntime() && (
        <div
          className="px-3 py-1 text-center text-[11px] font-bold"
          style={{ backgroundColor: "var(--ink-purple)", color: "#ffffff" }}
        >
          {t.mockBanner}
        </div>
      )}

      <HeaderBar />

      {/* Responsive main workspace */}
      <main className="relative flex min-h-0 flex-1 overflow-hidden">
        <div className="ink-stage-bg min-w-0 flex-1 overflow-hidden">
          {loadedImage ? <CanvasWorkbench /> : <SampleGallery />}
        </div>

        {/* Desktop collapsible sidebar */}
        {inspectorOpen && (
          <div className="hidden h-full w-[332px] shrink-0 lg:block">
            <InspectorPanel />
          </div>
        )}

        {/* Narrow-viewport slide-over drawer */}
        {inspectorOpen && (
          <div className="fixed inset-0 z-40 flex justify-end bg-black/50 backdrop-blur-[2px] lg:hidden" onClick={() => setInspectorOpen(false)}>
            <div className="h-full w-[min(340px,92vw)]" onClick={(e) => e.stopPropagation()}>
              <InspectorPanel />
            </div>
          </div>
        )}
      </main>

      <TaskStrip />

      {/* Toast notification */}
      {toast && (
        <div
          className="ink-card ink-pop-in fixed bottom-24 right-4 z-50 max-w-sm px-3.5 py-2 text-[12.5px] font-bold"
          style={{
            backgroundColor:
              toast.kind === "error"
                ? "var(--ink-magenta)"
                : toast.kind === "success"
                  ? "var(--ink-lime)"
                  : "var(--bg-surface)",
            color:
              toast.kind === "error"
                ? "#ffffff"
                : toast.kind === "success"
                  ? "#14131d"
                  : "var(--text-primary)",
            borderColor: "#14131d",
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
        <div className="pointer-events-none fixed inset-0 z-50 flex items-center justify-center bg-black/55 p-6 backdrop-blur-sm">
          <div
            className="ink-card flex flex-col items-center gap-3 border-dashed px-10 py-8"
            style={{
              borderColor: "var(--ink-lime)",
              backgroundColor: "var(--bg-surface)",
              boxShadow: "var(--shadow-sticker-purple)",
            }}
          >
            <div
              className="flex h-14 w-14 items-center justify-center rounded-2xl border-2"
              style={{
                backgroundColor: "var(--ink-lime)",
                borderColor: "#14131d",
                color: "#14131d",
              }}
            >
              <UploadCloud className="h-8 w-8" />
            </div>
            <div className="text-xl font-black">{t.dropActiveTitle}</div>
          </div>
        </div>
      )}
    </div>
  );
}
