import { useEffect, useRef, useState } from "react";
import {
  ChevronDown,
  Download,
  HelpCircle,
  ImagePlus,
  Monitor,
  Moon,
  PanelRightClose,
  PanelRightOpen,
  Sparkles,
  Sun,
} from "lucide-react";
import { useWorkbenchStore } from "../store/useWorkbenchStore";
import { api, isTauriRuntime } from "../lib/tauri";
import type { LanguagePreference, ThemePreference } from "../lib/types";
import { formatText, getDict, resolveLanguage } from "../i18n";

export function HeaderBar() {
  const {
    settings,
    samples,
    finalBitmap,
    processing,
    drawingState,
    inspectorOpen,
    updateSettings,
    setInspectorOpen,
    setGuideModalOpen,
    loadSample,
    applyLoadedImage,
    showToast,
  } = useWorkbenchStore();

  const lang = resolveLanguage(settings.language);
  const t = getDict(lang);
  const isDrawing = drawingState === "running" || drawingState === "paused";
  const [menuOpen, setMenuOpen] = useState(false);
  const menuRef = useRef<HTMLDivElement>(null);
  const fileInputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    const close = (e: MouseEvent) => {
      if (menuRef.current && !menuRef.current.contains(e.target as Node)) {
        setMenuOpen(false);
      }
    };
    window.addEventListener("mousedown", close);
    return () => window.removeEventListener("mousedown", close);
  }, []);

  const handleImportFile = async () => {
    if (isDrawing) return;
    setMenuOpen(false);
    if (isTauriRuntime()) {
      const path = await api.pickImageDialog(t.importImage);
      if (!path) return;
      try {
        const payload = await api.importImagePath(path);
        applyLoadedImage(payload, false);
      } catch (err) {
        showToast(formatText(t.importFailed, { error: String(err) }), "error");
      }
    } else {
      fileInputRef.current?.click();
    }
  };

  const handleBrowserFile = async (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    e.target.value = "";
    if (!file) return;
    try {
      const buf = new Uint8Array(await file.arrayBuffer());
      const payload = await api.importImageBytes(buf, file.name);
      applyLoadedImage(payload, false);
    } catch (err) {
      showToast(formatText(t.importFailed, { error: String(err) }), "error");
    }
  };

  const handleExport = async () => {
    if (!finalBitmap || processing) return;
    if (isTauriRuntime()) {
      const path = await api.savePngDialog(t.exportPng);
      if (!path) return;
      try {
        await api.exportPng(path);
        showToast(formatText(t.exportSuccess, { path }), "success");
      } catch (err) {
        showToast(formatText(t.exportFailed, { error: String(err) }), "error");
      }
    } else {
      // Browser fallback PNG download
      const canvas = document.createElement("canvas");
      canvas.width = 320;
      canvas.height = 120;
      const ctx = canvas.getContext("2d")!;
      const imgData = ctx.createImageData(320, 120);
      for (let i = 0; i < finalBitmap.length; i++) {
        const v = finalBitmap[i];
        imgData.data[i * 4] = v;
        imgData.data[i * 4 + 1] = v;
        imgData.data[i * 4 + 2] = v;
        imgData.data[i * 4 + 3] = 255;
      }
      ctx.putImageData(imgData, 0, 0);
      const a = document.createElement("a");
      a.download = "drawing.png";
      a.href = canvas.toDataURL("image/png");
      a.click();
      showToast(formatText(t.exportSuccess, { path: "drawing.png" }), "success");
    }
  };

  const sampleTitle = (id: string) => {
    if (id === "squid-party") return t.sampleSquidPartyTitle;
    if (id === "ink-party") return t.sampleInkPartyTitle;
    return t.sampleControllerLinesTitle;
  };

  const nextTheme = (pref: ThemePreference) => void updateSettings({ theme: pref });
  const nextLang = (pref: LanguagePreference) => void updateSettings({ language: pref });

  return (
    <header
      className="relative z-30 flex flex-wrap items-center justify-between gap-2 px-3 py-2 sm:px-4"
      style={{
        backgroundColor: "var(--bg-surface)",
        borderBottom: "2px solid var(--border)",
      }}
    >
      {/* Subtle ink splatter accent behind brand */}
      <img
        src="/art/splatter-purple.svg"
        alt=""
        aria-hidden
        className="pointer-events-none absolute -top-10 left-28 h-28 w-28 select-none opacity-15"
      />

      <input
        ref={fileInputRef}
        type="file"
        accept="image/*,.svg"
        className="hidden"
        onChange={handleBrowserFile}
      />

      {/* Brand */}
      <div className="relative flex items-center gap-2.5">
        <div
          className="flex h-9 w-9 shrink-0 items-center justify-center rounded-xl border-2"
          style={{
            backgroundColor: "var(--ink-lime)",
            borderColor: "#14131d",
            boxShadow: "2px 2px 0px var(--ink-purple)",
          }}
        >
          <img src="/art/squid-yellow.svg" alt="" className="h-7 w-7 object-contain" />
        </div>
        <div className="leading-tight">
          <div className="flex items-center gap-1.5">
            <span className="text-[16px] font-black tracking-tight">AutoSplatoon</span>
            <span
              className="rounded-md px-1.5 py-0.5 text-[10px] font-extrabold uppercase tracking-wider"
              style={{
                backgroundColor: "var(--ink-purple)",
                color: "#fff",
              }}
            >
              Rust
            </span>
          </div>
          <div className="text-[11px] font-medium" style={{ color: "var(--text-muted)" }}>
            {t.appSubtitle}
          </div>
        </div>
      </div>

      {/* Actions */}
      <div className="relative flex flex-wrap items-center gap-2">
        {/* Split Import Button */}
        <div className="relative flex" ref={menuRef}>
          <button
            type="button"
            disabled={isDrawing}
            onClick={handleImportFile}
            className="ink-btn ink-btn-primary rounded-r-none border-r-0 px-3 py-1.5 text-[12.5px]"
          >
            <ImagePlus className="h-4 w-4" />
            <span>{t.importImage}</span>
          </button>
          <button
            type="button"
            disabled={isDrawing}
            aria-label={t.samples}
            onClick={() => setMenuOpen((o) => !o)}
            className="ink-btn ink-btn-primary rounded-l-none px-1.5 py-1.5"
          >
            <ChevronDown className="h-3.5 w-3.5" />
          </button>

          {menuOpen && (
            <div
              className="ink-card absolute left-0 top-full z-50 mt-2 w-52 p-1.5"
              style={{ boxShadow: "var(--shadow-panel)" }}
            >
              <button
                type="button"
                onClick={handleImportFile}
                className="flex w-full items-center gap-2 rounded-lg px-2.5 py-2 text-left text-[12.5px] font-semibold hover:bg-[var(--bg-hover)]"
              >
                <ImagePlus className="h-4 w-4" style={{ color: "var(--ink-purple)" }} />
                {t.importFromFile}
              </button>
              <div className="my-1 border-t" style={{ borderColor: "var(--border)" }} />
              <div
                className="px-2.5 py-1 text-[10px] font-bold uppercase tracking-wider"
                style={{ color: "var(--text-muted)" }}
              >
                {t.samples}
              </div>
              {samples.map((s) => (
                <button
                  key={s.id}
                  type="button"
                  onClick={() => {
                    setMenuOpen(false);
                    void loadSample(s.id);
                  }}
                  className="flex w-full items-center gap-2 rounded-lg px-2 py-1.5 text-left text-[12.5px] font-semibold hover:bg-[var(--bg-hover)]"
                >
                  <img
                    src={s.thumbnailDataUrl}
                    alt=""
                    className="h-5 w-12 rounded border bg-white object-cover"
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
          className="ink-btn px-2.5 py-1.5 text-[12.5px]"
        >
          <Download className="h-4 w-4" />
          <span className="hidden sm:inline">{t.exportPng}</span>
        </button>

        <button
          type="button"
          disabled={isDrawing}
          onClick={() => setGuideModalOpen(true)}
          className="ink-btn px-2.5 py-1.5 text-[12.5px]"
          title={t.guide}
        >
          <HelpCircle className="h-4 w-4" />
          <span className="hidden md:inline">{t.guide}</span>
        </button>

        {/* Reduce motion toggle */}
        <button
          type="button"
          onClick={() => void updateSettings({ reduceMotion: !settings.reduceMotion })}
          className="ink-btn px-2 py-1.5 text-[12px]"
          style={
            settings.reduceMotion
              ? {
                  backgroundColor: "var(--ink-lime)",
                  color: "#14131d",
                  borderColor: "#14131d",
                }
              : undefined
          }
          title={t.reduceMotionTip}
          aria-pressed={settings.reduceMotion}
        >
          <Sparkles className="h-3.5 w-3.5" />
          <span className="hidden xl:inline">{t.reduceMotion}</span>
        </button>

        {/* Theme segmented switcher */}
        <div
          className="flex items-center overflow-hidden rounded-lg border-2"
          style={{ borderColor: "var(--border)", backgroundColor: "var(--bg-input)" }}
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
                onClick={() => nextTheme(mode)}
                title={label}
                aria-label={label}
                className="flex h-7 w-7 cursor-pointer items-center justify-center transition-colors disabled:opacity-45"
                style={{
                  backgroundColor: active ? "var(--ink-purple)" : "transparent",
                  color: active ? "#ffffff" : "var(--text-secondary)",
                }}
              >
                <Icon className="h-3.5 w-3.5" />
              </button>
            );
          })}
        </div>

        {/* Instant Language switcher */}
        <div
          className="flex items-center overflow-hidden rounded-lg border-2 text-[11px] font-extrabold"
          style={{ borderColor: "var(--border)", backgroundColor: "var(--bg-input)" }}
          role="group"
          aria-label={t.languageLabel}
        >
          {(
            [
              ["zh-CN", "中"],
              ["en", "EN"],
              ["system", "AUTO"],
            ] as const
          ).map(([code, label]) => {
            const active = settings.language === code;
            return (
              <button
                key={code}
                type="button"
                onClick={() => nextLang(code)}
                className="cursor-pointer px-2 py-1 transition-colors"
                style={{
                  backgroundColor: active ? "var(--ink-lime)" : "transparent",
                  color: active ? "#14131d" : "var(--text-secondary)",
                }}
              >
                {label}
              </button>
            );
          })}
        </div>

        {/* Toggle inspector */}
        <button
          type="button"
          onClick={() => setInspectorOpen(!inspectorOpen)}
          className="ink-btn px-2 py-1.5"
          title={t.toggleInspector}
          aria-label={t.toggleInspector}
        >
          {inspectorOpen ? (
            <PanelRightClose className="h-4 w-4" />
          ) : (
            <PanelRightOpen className="h-4 w-4" />
          )}
        </button>
      </div>
    </header>
  );
}
