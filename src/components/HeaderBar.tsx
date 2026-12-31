import { useEffect, useRef, useState } from "react";
import {
  ChevronDown,
  Copy,
  Download,
  HelpCircle,
  Home,
  ImagePlus,
  Minus,
  Monitor,
  Moon,
  PanelRightClose,
  PanelRightOpen,
  Settings2,
  Square,
  Sun,
  X,
} from "lucide-react";
import { useWorkbenchStore } from "../store/useWorkbenchStore";
import { isTauri } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { api } from "../lib/tauri";
import type { LanguagePreference, ThemePreference } from "../lib/types";
import { formatText, getDict, resolveLanguage } from "../i18n";

export function HeaderBar() {
  const {
    settings,
    samples,
    loadedImage,
    finalBitmap,
    processing,
    serial,
    selectedPort,
    drawingState,
    inspectorOpen,
    updateSettings,
    setInspectorOpen,
    openHardwareInspector,
    returnToGallery,
    setGuideModalOpen,
    loadSample,
    applyLoadedImage,
    showToast,
  } = useWorkbenchStore();

  const lang = resolveLanguage(settings.language);
  const t = getDict(lang);
  const isDrawing = drawingState === "running" || drawingState === "paused";
  const inTauri = isTauri();

  const [importOpen, setImportOpen] = useState(false);
  const [prefsOpen, setPrefsOpen] = useState(false);
  const [maximized, setMaximized] = useState(false);
  const importRef = useRef<HTMLDivElement>(null);
  const prefsRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const closeOutside = (e: MouseEvent) => {
      const node = e.target as Node;
      if (importRef.current && !importRef.current.contains(node)) setImportOpen(false);
      if (prefsRef.current && !prefsRef.current.contains(node)) setPrefsOpen(false);
    };
    const closeEsc = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        setImportOpen(false);
        setPrefsOpen(false);
      }
    };
    window.addEventListener("mousedown", closeOutside);
    window.addEventListener("keydown", closeEsc);
    return () => {
      window.removeEventListener("mousedown", closeOutside);
      window.removeEventListener("keydown", closeEsc);
    };
  }, []);

  useEffect(() => {
    if (!inTauri) return;
    let unsub: (() => void) | undefined;
    const win = getCurrentWindow();
    const syncMax = () => {
      void win.isMaximized().then(setMaximized).catch(() => {});
    };
    syncMax();
    void win.onResized(syncMax).then((u) => {
      unsub = u;
    }).catch(() => {});
    return () => unsub?.();
  }, [inTauri]);

  const handleTitlebarMouseDown = (e: React.MouseEvent<HTMLElement>) => {
    if (!inTauri || e.buttons !== 1) return;
    const target = e.target as HTMLElement | null;
    if (target?.closest("button, input, select, a, [data-no-drag]")) return;
    if (e.detail === 2) {
      void getCurrentWindow().toggleMaximize().catch(() => {});
      return;
    }
    void getCurrentWindow().startDragging().catch(() => {});
  };

  const handleImportFile = async () => {
    if (isDrawing) return;
    setImportOpen(false);
    const path = await api.pickImageDialog(t.importImage);
    if (!path) return;
    try {
      const payload = await api.importImagePath(path);
      applyLoadedImage(payload, false);
    } catch (err) {
      showToast(formatText(t.importFailed, { error: String(err) }), "error");
    }
  };

  const handleExport = async () => {
    if (!finalBitmap || processing) return;
    const path = await api.savePngDialog(t.exportPng);
    if (!path) return;
    try {
      await api.exportPng(path);
      showToast(formatText(t.exportSuccess, { path }), "success");
    } catch (err) {
      showToast(formatText(t.exportFailed, { error: String(err) }), "error");
    }
  };

  const sampleTitles: Record<string, string> = {
    "squid-party": t.sampleSquidPartyTitle,
    "ink-party": t.sampleInkPartyTitle,
    "controller-lines": t.sampleControllerLinesTitle,
  };
  const sampleTitle = (id: string) => sampleTitles[id] ?? t.sampleControllerLinesTitle;

  const pillDotColor = serial.error
    ? "var(--magenta)"
    : serial.connecting
      ? "var(--status-warn)"
      : serial.hidActive
        ? "var(--status-ok)"
        : serial.ready
          ? "var(--status-warn)"
          : "var(--text-muted)";

  const pillPort = (serial.hidActive || serial.ready) && selectedPort ? selectedPort : null;
  const pillText = isDrawing
    ? t.hardwarePillDrawing
    : serial.connecting
      ? t.hardwarePillConnecting
      : serial.hidActive
        ? t.hardwarePillReady
        : serial.ready
          ? t.hardwarePillPairing
          : t.hardwarePillOffline;

  const setTheme = (pref: ThemePreference) => void updateSettings({ theme: pref });
  const setLang = (pref: LanguagePreference) => void updateSettings({ language: pref });

  return (
    <header
      onMouseDown={handleTitlebarMouseDown}
      className="relative z-30 flex h-[52px] shrink-0 select-none items-center justify-between gap-2 px-3 sm:pl-4 sm:pr-0"
      style={{
        backgroundColor: "var(--bg-surface)",
        borderBottom: "1px solid var(--border)",
      }}
    >
      {/* Left: Brand + Primary Actions */}
      <div className="flex min-w-0 items-center gap-2 sm:gap-2.5">
        <button
          type="button"
          onClick={() => loadedImage && !isDrawing && returnToGallery()}
          className={`flex shrink-0 items-center gap-2 rounded-full pr-1.5 text-left transition-opacity ${
            loadedImage && !isDrawing ? "cursor-pointer hover:opacity-80" : "cursor-default"
          }`}
          title={loadedImage && !isDrawing ? t.returnHome : undefined}
        >
          <img
            src="/art/app.svg"
            alt=""
            className="h-7 w-7 shrink-0 select-none object-contain"
          />
          <span className="hidden text-[14.5px] font-bold tracking-tight sm:inline">AutoSplatoon</span>
        </button>

        <div className="mx-0.5 hidden h-4 w-px sm:block" style={{ backgroundColor: "var(--border-strong)" }} />

        {/* Import Split Pill */}
        <div className="relative flex shrink-0" ref={importRef} data-no-drag>
          <button
            type="button"
            disabled={isDrawing}
            onClick={handleImportFile}
            className="ceramic-btn ceramic-btn-lime rounded-r-none border-r-0 px-2.5 py-1.5 text-[12.5px] sm:px-3"
          >
            <ImagePlus className="h-3.5 w-3.5" />
            <span className="hidden sm:inline">{t.importImage}</span>
          </button>
          <button
            type="button"
            disabled={isDrawing}
            aria-label={t.samples}
            aria-expanded={importOpen}
            onClick={() => {
              setPrefsOpen(false);
              setImportOpen((o) => !o);
            }}
            className="ceramic-btn ceramic-btn-lime rounded-l-none px-1.5 py-1.5"
            style={{ borderLeft: "1px solid rgba(19, 26, 0, 0.16)" }}
          >
            <ChevronDown className="h-3.5 w-3.5" />
          </button>

          {importOpen && (
            <div
              className="ceramic-card popover-origin-tl absolute left-0 top-full z-50 mt-2 w-60 p-1.5"
              style={{ boxShadow: "var(--shadow-ceramic-lg)" }}
            >
              <button
                type="button"
                onClick={handleImportFile}
                className="flex w-full cursor-pointer items-center gap-2 rounded-xl px-2.5 py-2 text-left text-[12.5px] font-medium transition-colors hover:bg-[var(--bg-hover)]"
              >
                <ImagePlus className="h-4 w-4" />
                <span>{t.importFromFile}</span>
              </button>
              {loadedImage && (
                <button
                  type="button"
                  onClick={() => {
                    setImportOpen(false);
                    returnToGallery();
                  }}
                  className="flex w-full cursor-pointer items-center gap-2 rounded-xl px-2.5 py-2 text-left text-[12.5px] font-medium transition-colors hover:bg-[var(--bg-hover)]"
                >
                  <Home className="h-4 w-4" style={{ color: "var(--text-secondary)" }} />
                  <span>{t.returnHome}</span>
                </button>
              )}
              <div className="my-1 border-t" style={{ borderColor: "var(--border)" }} />
              <div
                className="px-2.5 py-1 text-[11px] font-medium"
                style={{ color: "var(--text-muted)" }}
              >
                {t.samples}
              </div>
              {samples.map((s) => (
                <button
                  key={s.id}
                  type="button"
                  onClick={() => {
                    setImportOpen(false);
                    void loadSample(s.id);
                  }}
                  className="flex w-full cursor-pointer items-center gap-2.5 rounded-xl px-2 py-1.5 text-left text-[12.5px] font-medium transition-colors hover:bg-[var(--bg-hover)]"
                >
                  <img
                    src={s.thumbnailDataUrl}
                    alt=""
                    className="h-6 w-14 shrink-0 rounded-md border bg-white object-cover"
                    style={{ borderColor: "var(--border)" }}
                  />
                  <span className="truncate">{sampleTitle(s.id)}</span>
                </button>
              ))}
            </div>
          )}
        </div>

        <button
          type="button"
          disabled={!finalBitmap || processing}
          onClick={handleExport}
          className="ceramic-btn px-2.5 py-1.5 text-[12.5px] sm:px-3"
          title={t.exportPng}
          aria-label={t.exportPng}
        >
          <Download className="h-3.5 w-3.5" />
          <span className="hidden md:inline">{t.exportPng}</span>
        </button>
      </div>

      {/* Right: Hardware Status Pill + Guide + Preferences Popover + Inspector + Window Controls */}
      <div className="flex h-full shrink-0 items-center gap-1.5 sm:gap-2">
        <button
          type="button"
          onClick={openHardwareInspector}
          title={t.openHardwareHint}
          className="ceramic-btn px-2.5 py-1 text-[12px]"
          style={
            serial.hidActive
              ? {
                  backgroundColor: "var(--bg-subtle)",
                  borderColor: "var(--border-strong)",
                }
              : undefined
          }
        >
          <span
            className={`inline-block h-2 w-2 shrink-0 rounded-full ${
              serial.connecting || isDrawing ? "led-breath" : ""
            }`}
            style={{
              backgroundColor: pillDotColor,
              boxShadow: serial.hidActive
                ? "0 0 0 3px var(--status-ok-glow)"
                : serial.connecting
                  ? "0 0 0 3px var(--status-warn-glow)"
                  : undefined,
            }}
          />
          <span className="hidden max-w-[180px] items-center gap-1.5 truncate text-[12px] sm:inline-flex">
            {pillPort && (
              <>
                <span className="font-mono-num font-semibold">{pillPort}</span>
                <span aria-hidden style={{ color: "var(--text-muted)" }}>
                  ·
                </span>
              </>
            )}
            <span className="font-medium">{pillText}</span>
          </span>
        </button>

        <button
          type="button"
          disabled={isDrawing}
          onClick={() => setGuideModalOpen(true)}
          className="ceramic-btn hidden h-8 w-8 p-0 sm:inline-flex"
          title={t.guide}
          aria-label={t.guide}
        >
          <HelpCircle className="h-4 w-4" />
        </button>

        {/* Preferences Popover */}
        <div className="relative" ref={prefsRef} data-no-drag>
          <button
            type="button"
            onClick={() => {
              setImportOpen(false);
              setPrefsOpen((o) => !o);
            }}
            className="ceramic-btn h-8 w-8 p-0"
            style={
              prefsOpen
                ? {
                    backgroundColor: "var(--bg-hover)",
                    borderColor: "var(--lime-line)",
                  }
                : undefined
            }
            title={t.preferences}
            aria-label={t.preferences}
            aria-expanded={prefsOpen}
          >
            <Settings2 className="h-4 w-4" />
          </button>

          {prefsOpen && (
            <div
              className="ceramic-card popover-origin-tr absolute right-0 top-full z-50 mt-2 w-64 space-y-3 p-3.5"
              style={{ boxShadow: "var(--shadow-ceramic-lg)" }}
              role="dialog"
              aria-label={t.preferences}
            >
              <div className="space-y-1.5">
                <div className="text-[11.5px] font-medium" style={{ color: "var(--text-muted)" }}>
                  {t.themeLabel}
                </div>
                <div
                  className="grid grid-cols-3 gap-1 rounded-full p-1"
                  style={{ backgroundColor: "var(--bg-well)", border: "1px solid var(--border)" }}
                  role="group"
                  aria-label={t.themeLabel}
                >
                  {(
                    [
                      ["system", Monitor, t.themeSystem],
                      ["light", Sun, t.themeLight],
                      ["dark", Moon, t.themeDark],
                    ] as const
                  ).map(([mode, Icon, label]) => {
                    const active = settings.theme === mode;
                    return (
                      <button
                        key={mode}
                        type="button"
                        disabled={isDrawing}
                        onClick={() => setTheme(mode)}
                        className="flex cursor-pointer items-center justify-center gap-1 rounded-full py-1 text-[11.5px] font-medium transition-colors disabled:opacity-40"
                        style={{
                          backgroundColor: active ? "var(--bg-surface)" : "transparent",
                          color: active ? "var(--text-primary)" : "var(--text-secondary)",
                          boxShadow: active ? "var(--shadow-ceramic-sm)" : "none",
                        }}
                      >
                        <Icon className="h-3.5 w-3.5" />
                        <span>{label === "跟随系统" ? "自动" : label === "System" ? "Auto" : label}</span>
                      </button>
                    );
                  })}
                </div>
              </div>

              <div className="space-y-1.5">
                <div className="text-[11.5px] font-medium" style={{ color: "var(--text-muted)" }}>
                  {t.languageLabel}
                </div>
                <div
                  className="grid grid-cols-3 gap-1 rounded-full p-1 text-[11.5px] font-medium"
                  style={{ backgroundColor: "var(--bg-well)", border: "1px solid var(--border)" }}
                  role="group"
                  aria-label={t.languageLabel}
                >
                  {(
                    [
                      ["zh-CN", "中文"],
                      ["en", "EN"],
                      ["system", "Auto"],
                    ] as const
                  ).map(([code, label]) => {
                    const active = settings.language === code;
                    return (
                      <button
                        key={code}
                        type="button"
                        onClick={() => setLang(code)}
                        className="cursor-pointer rounded-full py-1 transition-colors"
                        style={{
                          backgroundColor: active ? "var(--lime)" : "transparent",
                          color: active ? "var(--lime-ink)" : "var(--text-secondary)",
                          fontWeight: active ? 600 : 500,
                        }}
                      >
                        {label}
                      </button>
                    );
                  })}
                </div>
              </div>

              <div className="border-t pt-2.5" style={{ borderColor: "var(--border)" }}>
                <div className="flex items-center justify-between gap-2">
                  <div>
                    <div className="text-[12.5px] font-medium">{t.reduceMotion}</div>
                    <div className="text-[11px]" style={{ color: "var(--text-muted)" }}>
                      {t.reduceMotionTip}
                    </div>
                  </div>
                  <button
                    type="button"
                    role="switch"
                    aria-checked={settings.reduceMotion}
                    aria-label={t.reduceMotion}
                    data-checked={settings.reduceMotion}
                    onClick={() => void updateSettings({ reduceMotion: !settings.reduceMotion })}
                    className="ceramic-switch"
                  >
                    <span className="ceramic-switch-thumb" />
                  </button>
                </div>
              </div>
            </div>
          )}
        </div>

        <button
          type="button"
          onClick={() => setInspectorOpen(!inspectorOpen)}
          className="ceramic-btn h-8 w-8 p-0"
          style={
            inspectorOpen
              ? { backgroundColor: "var(--bg-hover)" }
              : undefined
          }
          title={t.toggleInspector}
          aria-label={t.toggleInspector}
          aria-pressed={inspectorOpen}
        >
          {inspectorOpen ? (
            <PanelRightClose className="h-4 w-4" />
          ) : (
            <PanelRightOpen className="h-4 w-4" />
          )}
        </button>

        {/* Integrated Frameless Window Controls */}
        <div
          className="ml-1 hidden h-full items-stretch border-l sm:flex"
          style={{ borderColor: "var(--border)" }}
          data-no-drag
        >
          <button
            type="button"
            onClick={() => void getCurrentWindow().minimize().catch(() => {})}
            className="win-ctrl-btn"
            aria-label={t.windowMinimize}
            title={t.windowMinimize}
          >
            <Minus className="h-3.5 w-3.5" />
          </button>
          <button
            type="button"
            onClick={() => void getCurrentWindow().toggleMaximize().catch(() => {})}
            className="win-ctrl-btn"
            aria-label={maximized ? t.windowRestore : t.windowMaximize}
            title={maximized ? t.windowRestore : t.windowMaximize}
          >
            {maximized ? (
              <Copy className="h-3 w-3" />
            ) : (
              <Square className="h-3 w-3" />
            )}
          </button>
          <button
            type="button"
            onClick={() => void getCurrentWindow().close().catch(() => {})}
            className="win-ctrl-btn is-close"
            aria-label={t.windowClose}
            title={t.windowClose}
          >
            <X className="h-4 w-4" />
          </button>
        </div>
      </div>
    </header>
  );
}
