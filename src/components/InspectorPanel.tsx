import { useState } from "react";
import {
  ChevronDown,
  ChevronUp,
  Cpu,
  Gamepad2,
  Paintbrush,
  RefreshCw,
  RotateCcw,
  Sliders,
  Sparkles,
  Usb,
  Wand2,
  X,
  Zap,
} from "lucide-react";
import { useWorkbenchStore } from "../store/useWorkbenchStore";
import { api } from "../lib/tauri";
import type { Preset } from "../lib/types";
import { getDict, resolveLanguage } from "../i18n";

interface DualSliderProps {
  label: string;
  value: number;
  min: number;
  max: number;
  step?: number;
  suffix?: string;
  disabled?: boolean;
  onChange: (v: number) => void;
}

function DualSlider({ label, value, min, max, step = 1, suffix = "", disabled, onChange }: DualSliderProps) {
  return (
    <div className="space-y-1">
      <div className="flex items-center justify-between text-[12px]">
        <span className="font-bold" style={{ color: "var(--text-secondary)" }}>
          {label}
        </span>
        <div className="flex items-center gap-1">
          <input
            type="number"
            min={min}
            max={max}
            step={step}
            disabled={disabled}
            value={value}
            onChange={(e) => {
              const n = Number(e.target.value);
              if (!Number.isNaN(n)) onChange(Math.max(min, Math.min(max, n)));
            }}
            className="tabular-nums w-14 rounded-md border px-1.5 py-0.5 text-right text-[12px] font-bold"
            style={{
              backgroundColor: "var(--bg-input)",
              borderColor: "var(--border)",
              color: "var(--text-primary)",
            }}
          />
          {suffix && (
            <span className="text-[11px] font-semibold" style={{ color: "var(--text-muted)" }}>
              {suffix}
            </span>
          )}
        </div>
      </div>
      <input
        type="range"
        className="ink-slider w-full"
        min={min}
        max={max}
        step={step}
        disabled={disabled}
        value={value}
        onChange={(e) => onChange(Number(e.target.value))}
      />
    </div>
  );
}

export function InspectorPanel() {
  const {
    settings,
    options,
    otsuThreshold,
    ports,
    selectedPort,
    serial,
    drawingState,
    flashing,
    startRow,
    startCol,
    intervalMs,
    saveWhenFinished,
    updateOptions,
    resetTone,
    setDrawingParams,
    refreshPorts,
    setSelectedPort,
    connectPort,
    disconnectPort,
    setManualModalOpen,
    setFlashModalOpen,
    setInspectorOpen,
  } = useWorkbenchStore();

  const lang = resolveLanguage(settings.language);
  const t = getDict(lang);
  const isDrawing = drawingState === "running" || drawingState === "paused";
  const [toneOpen, setToneOpen] = useState(false);
  const [driverOpen, setDriverOpen] = useState(false);

  const presets: Array<{ id: Preset; label: string; desc: string }> = [
    { id: "lineArt", label: t.presetLineArt, desc: t.presetLineArtDesc },
    { id: "inkXDog", label: t.presetInkXDog, desc: t.presetInkXDogDesc },
    { id: "threshold", label: t.presetThreshold, desc: t.presetThresholdDesc },
    { id: "atkinson", label: t.presetAtkinson, desc: t.presetAtkinsonDesc },
    { id: "halftone", label: t.presetHalftone, desc: t.presetHalftoneDesc },
  ];

  const activePreset = presets.find((p) => p.id === options.preset) ?? presets[0];
  const hasDetail = options.preset === "lineArt" || options.preset === "inkXDog";
  const hasDenoise = options.preset === "lineArt" || options.preset === "inkXDog" || options.preset === "threshold";
  const hasThickness = hasDenoise;
  const hasThreshold = options.preset === "threshold" || options.preset === "inkXDog";
  const hasHalftone = options.preset === "halftone";

  return (
    <aside
      className="flex h-full w-full flex-col overflow-hidden"
      style={{
        backgroundColor: "var(--bg-surface)",
        borderLeft: "2px solid var(--border)",
      }}
    >
      {/* Inspector header */}
      <div
        className="flex items-center justify-between border-b-2 px-3.5 py-2.5"
        style={{ borderColor: "var(--border)" }}
      >
        <div className="flex items-center gap-2">
          <Sliders className="h-4 w-4" style={{ color: "var(--ink-purple)" }} />
          <span className="text-[13.5px] font-black tracking-wide">{t.inspector}</span>
        </div>
        <button
          type="button"
          onClick={() => setInspectorOpen(false)}
          className="cursor-pointer rounded-md p-1 hover:bg-[var(--bg-hover)] lg:hidden"
          aria-label={t.flashClose}
        >
          <X className="h-4 w-4" />
        </button>
      </div>

      <div className="flex-1 space-y-4 overflow-y-auto p-3.5">
        {/* Image Style */}
        <section className="space-y-3" aria-disabled={isDrawing}>
          <div className="flex items-center gap-1.5 text-[11.5px] font-black uppercase tracking-wider" style={{ color: "var(--ink-purple)" }}>
            <Sparkles className="h-3.5 w-3.5" />
            <span>{t.sectionStyle}</span>
          </div>

          <div className="grid grid-cols-2 gap-1.5">
            {presets.map((p, idx) => {
              const active = options.preset === p.id;
              const isLastOdd = presets.length % 2 === 1 && idx === presets.length - 1;
              return (
                <button
                  key={p.id}
                  type="button"
                  disabled={isDrawing}
                  onClick={() => updateOptions({ preset: p.id })}
                  className={`cursor-pointer rounded-lg border-2 px-2.5 py-1.5 text-[12px] font-extrabold transition-all disabled:opacity-45 ${isLastOdd ? "col-span-2 text-center" : "text-left"}`}
                  style={{
                    borderColor: active ? "#14131d" : "var(--border)",
                    backgroundColor: active ? "var(--ink-lime)" : "var(--bg-input)",
                    color: active ? "#14131d" : "var(--text-primary)",
                    boxShadow: active ? "2px 2px 0px var(--ink-purple)" : "none",
                  }}
                >
                  {p.label}
                </button>
              );
            })}
          </div>

          <p
            className="rounded-lg border px-2.5 py-1.5 text-[11.5px] leading-relaxed"
            style={{
              backgroundColor: "var(--bg-elevated)",
              borderColor: "var(--border)",
              color: "var(--text-secondary)",
            }}
          >
            {activePreset.desc}
          </p>

          <div className="space-y-2.5">
            {hasDetail && (
              <DualSlider
                label={t.detail}
                value={options.detail}
                min={0}
                max={100}
                disabled={isDrawing}
                onChange={(v) => updateOptions({ detail: v })}
              />
            )}

            {hasThreshold && (
              <div className="space-y-1">
                <DualSlider
                  label={t.threshold}
                  value={options.threshold}
                  min={0}
                  max={255}
                  disabled={isDrawing}
                  onChange={(v) => updateOptions({ threshold: v })}
                />
                {options.preset === "threshold" && (
                  <button
                    type="button"
                    disabled={isDrawing}
                    onClick={() => updateOptions({ threshold: otsuThreshold })}
                    className="ink-btn w-full py-1 text-[11.5px]"
                  >
                    <Wand2 className="h-3.5 w-3.5" style={{ color: "var(--ink-purple)" }} />
                    <span>
                      {t.autoOtsu} ({otsuThreshold})
                    </span>
                  </button>
                )}
              </div>
            )}

            {hasDenoise && (
              <DualSlider
                label={t.denoise}
                value={options.denoise}
                min={0}
                max={3}
                disabled={isDrawing}
                onChange={(v) => updateOptions({ denoise: v })}
              />
            )}

            {hasThickness && (
              <DualSlider
                label={t.thickness}
                value={options.thickness}
                min={1}
                max={3}
                disabled={isDrawing}
                onChange={(v) => updateOptions({ thickness: v })}
              />
            )}

            {hasHalftone && (
              <div className="flex items-center justify-between">
                <span className="text-[12px] font-bold" style={{ color: "var(--text-secondary)" }}>
                  {t.halftoneMatrix}
                </span>
                <div className="flex overflow-hidden rounded-lg border-2" style={{ borderColor: "var(--border)" }}>
                  {(["4", "8"] as const).map((sz) => (
                    <button
                      key={sz}
                      type="button"
                      disabled={isDrawing}
                      onClick={() => updateOptions({ halftoneSize: sz })}
                      className="cursor-pointer px-3 py-1 text-[11.5px] font-extrabold"
                      style={{
                        backgroundColor: options.halftoneSize === sz ? "var(--ink-purple)" : "var(--bg-input)",
                        color: options.halftoneSize === sz ? "#fff" : "var(--text-secondary)",
                      }}
                    >
                      {sz}×{sz}
                    </button>
                  ))}
                </div>
              </div>
            )}

            {/* Invert toggle */}
            <label className="flex cursor-pointer items-center justify-between rounded-lg border-2 px-2.5 py-1.5 text-[12px] font-bold" style={{ borderColor: "var(--border)", backgroundColor: "var(--bg-input)" }}>
              <span>{t.invert}</span>
              <input
                type="checkbox"
                disabled={isDrawing}
                checked={options.invert}
                onChange={(e) => updateOptions({ invert: e.target.checked })}
                className="h-4 w-4 accent-[var(--ink-purple)]"
              />
            </label>

            {/* Collapsible Tone Adjustments */}
            <div className="rounded-xl border-2" style={{ borderColor: "var(--border)", backgroundColor: "var(--bg-elevated)" }}>
              <button
                type="button"
                onClick={() => setToneOpen((o) => !o)}
                className="flex w-full cursor-pointer items-center justify-between px-2.5 py-2 text-[12px] font-extrabold"
              >
                <span>{t.toneAdjustments}</span>
                {toneOpen ? <ChevronUp className="h-3.5 w-3.5" /> : <ChevronDown className="h-3.5 w-3.5" />}
              </button>
              {toneOpen && (
                <div className="space-y-2.5 border-t px-2.5 pb-3 pt-2.5" style={{ borderColor: "var(--border)" }}>
                  <DualSlider
                    label={t.brightness}
                    value={options.brightness}
                    min={-100}
                    max={100}
                    disabled={isDrawing}
                    onChange={(v) => updateOptions({ brightness: v })}
                  />
                  <DualSlider
                    label={t.contrast}
                    value={options.contrast}
                    min={-100}
                    max={100}
                    disabled={isDrawing}
                    onChange={(v) => updateOptions({ contrast: v })}
                  />
                  <DualSlider
                    label={t.sharpen}
                    value={options.sharpen}
                    min={0}
                    max={100}
                    disabled={isDrawing}
                    onChange={(v) => updateOptions({ sharpen: v })}
                  />
                  <button
                    type="button"
                    disabled={isDrawing}
                    onClick={resetTone}
                    className="ink-btn w-full py-1 text-[11.5px]"
                  >
                    <RotateCcw className="h-3 w-3" />
                    {t.resetTone}
                  </button>
                </div>
              )}
            </div>
          </div>
        </section>

        <div className="border-t-2" style={{ borderColor: "var(--border)" }} />

        {/* ESP32 Device */}
        <section className="space-y-2.5">
          <div className="flex items-center gap-1.5 text-[11.5px] font-black uppercase tracking-wider" style={{ color: "var(--ink-cyan)" }}>
            <Cpu className="h-3.5 w-3.5" />
            <span>{t.sectionDevice}</span>
          </div>

          <div className="flex gap-1.5">
            <select
              value={selectedPort}
              disabled={serial.ready || serial.connecting || flashing}
              onChange={(e) => setSelectedPort(e.target.value)}
              className="min-w-0 flex-1 rounded-lg border-2 px-2 py-1.5 text-[12px] font-bold"
              style={{
                backgroundColor: "var(--bg-input)",
                borderColor: "var(--border)",
                color: "var(--text-primary)",
              }}
            >
              {ports.length === 0 ? (
                <option value="">{t.noPorts}</option>
              ) : (
                ports.map((p) => (
                  <option key={p.portName} value={p.portName}>
                    {p.portName} · {p.description}
                  </option>
                ))
              )}
            </select>
            <button
              type="button"
              disabled={isDrawing || serial.connecting || flashing}
              onClick={() => void refreshPorts()}
              className="ink-btn px-2 py-1.5"
              title={t.refreshPorts}
              aria-label={t.refreshPorts}
            >
              <RefreshCw className="h-3.5 w-3.5" />
            </button>
          </div>

          <button
            type="button"
            disabled={isDrawing || serial.connecting || flashing || (!serial.ready && !selectedPort)}
            onClick={() => (serial.ready ? void disconnectPort() : void connectPort())}
            title={t.connectTip}
            className={`ink-btn w-full py-1.5 text-[12.5px] ${serial.ready ? "" : "ink-btn-primary"}`}
          >
            <Usb className="h-4 w-4" />
            <span>
              {serial.connecting ? t.connecting : serial.ready ? t.disconnect : t.connect}
            </span>
          </button>

          <div className="grid grid-cols-2 gap-1.5">
            <button
              type="button"
              disabled={isDrawing || serial.connecting || !serial.ready || flashing}
              onClick={() => setManualModalOpen(true)}
              className="ink-btn py-1.5 text-[11.5px]"
            >
              <Gamepad2 className="h-3.5 w-3.5" />
              <span className="truncate">{t.manualControl.split(" / ")[0]}</span>
            </button>
            <button
              type="button"
              disabled={isDrawing || serial.connecting || flashing || !selectedPort}
              onClick={() => setFlashModalOpen(true)}
              className="ink-btn py-1.5 text-[11.5px]"
            >
              <Zap className="h-3.5 w-3.5" style={{ color: "var(--ink-amber)" }} />
              <span className="truncate">{t.flashFirmware}</span>
            </button>
          </div>

          <div className="rounded-lg border px-2.5 py-1.5 text-[11px]" style={{ borderColor: "var(--border)", backgroundColor: "var(--bg-elevated)" }}>
            <button
              type="button"
              onClick={() => setDriverOpen((o) => !o)}
              className="flex w-full cursor-pointer items-center justify-between font-bold"
              style={{ color: "var(--text-secondary)" }}
            >
              <span>{t.driverHelp}</span>
              {driverOpen ? <ChevronUp className="h-3 w-3" /> : <ChevronDown className="h-3 w-3" />}
            </button>
            {driverOpen && (
              <div className="mt-1.5 space-y-1.5 leading-relaxed" style={{ color: "var(--text-muted)" }}>
                <p>{t.driverBody}</p>
                <div className="flex flex-wrap gap-2">
                  <button
                    type="button"
                    onClick={() =>
                      void api.openExternalUrl(
                        "https://www.silabs.com/developer-tools/usb-to-uart-bridge-vcp-drivers",
                      )
                    }
                    className="cursor-pointer font-bold underline"
                    style={{ color: "var(--ink-purple)" }}
                  >
                    {t.driverCp210x}
                  </button>
                  <button
                    type="button"
                    onClick={() =>
                      void api.openExternalUrl("https://www.wch.cn/downloads/CH341SER_EXE.html")
                    }
                    className="cursor-pointer font-bold underline"
                    style={{ color: "var(--ink-purple)" }}
                  >
                    {t.driverCh340}
                  </button>
                </div>
              </div>
            )}
          </div>
        </section>

        <div className="border-t-2" style={{ borderColor: "var(--border)" }} />

        {/* Drawing Settings */}
        <section className="space-y-2.5 pb-2">
          <div className="flex items-center gap-1.5 text-[11.5px] font-black uppercase tracking-wider" style={{ color: "var(--ink-magenta)" }}>
            <Paintbrush className="h-3.5 w-3.5" />
            <span>{t.sectionDrawing}</span>
          </div>

          <DualSlider
            label={t.intervalMs}
            value={intervalMs}
            min={20}
            max={500}
            suffix="ms"
            disabled={isDrawing}
            onChange={(v) => setDrawingParams({ intervalMs: v })}
          />

          <div className="grid grid-cols-2 gap-2">
            <label className="space-y-1 text-[12px]">
              <span className="font-bold" style={{ color: "var(--text-secondary)" }}>
                {t.startRow}
              </span>
              <input
                type="number"
                min={0}
                max={119}
                disabled={isDrawing}
                value={startRow}
                onChange={(e) =>
                  setDrawingParams({
                    startRow: Math.max(0, Math.min(119, Number(e.target.value) || 0)),
                  })
                }
                className="tabular-nums w-full rounded-lg border-2 px-2 py-1 font-bold"
                style={{
                  backgroundColor: "var(--bg-input)",
                  borderColor: "var(--border)",
                  color: "var(--text-primary)",
                }}
              />
            </label>
            <label className="space-y-1 text-[12px]">
              <span className="font-bold" style={{ color: "var(--text-secondary)" }}>
                {t.startCol}
              </span>
              <input
                type="number"
                min={0}
                max={319}
                disabled={isDrawing}
                value={startCol}
                onChange={(e) =>
                  setDrawingParams({
                    startCol: Math.max(0, Math.min(319, Number(e.target.value) || 0)),
                  })
                }
                className="tabular-nums w-full rounded-lg border-2 px-2 py-1 font-bold"
                style={{
                  backgroundColor: "var(--bg-input)",
                  borderColor: "var(--border)",
                  color: "var(--text-primary)",
                }}
              />
            </label>
          </div>

          <label className="flex cursor-pointer items-center justify-between rounded-lg border-2 px-2.5 py-1.5 text-[12px] font-bold" style={{ borderColor: "var(--border)", backgroundColor: "var(--bg-input)" }}>
            <span>{t.saveWhenFinished}</span>
            <input
              type="checkbox"
              disabled={isDrawing}
              checked={saveWhenFinished}
              onChange={(e) => setDrawingParams({ saveWhenFinished: e.target.checked })}
              className="h-4 w-4 accent-[var(--ink-purple)]"
            />
          </label>

          <p className="text-[11px] leading-relaxed" style={{ color: "var(--text-muted)" }}>
            {t.cursorHint}
          </p>
        </section>
      </div>
    </aside>
  );
}
