import { useState } from "react";
import {
  ChevronDown,
  ChevronUp,
  Cpu,
  Gamepad2,
  RefreshCw,
  RotateCcw,
  Sliders,
  Usb,
  Wand2,
  X,
  Zap,
} from "lucide-react";
import { useWorkbenchStore } from "../store/useWorkbenchStore";
import { api } from "../lib/tauri";
import type { Preset } from "../lib/types";
import { formatText, getDict, resolveLanguage } from "../i18n";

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

function DualSlider({
  label,
  value,
  min,
  max,
  step = 1,
  suffix = "",
  disabled,
  onChange,
}: DualSliderProps) {
  return (
    <div className="space-y-1.5">
      <div className="flex items-center justify-between gap-2 text-[12.5px]">
        <span className="font-medium" style={{ color: "var(--text-secondary)" }}>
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
            className="font-mono-num w-14 rounded-lg border px-1.5 py-0.5 text-right text-[12px] font-medium"
            style={{
              backgroundColor: "var(--bg-well)",
              borderColor: "var(--border)",
              color: "var(--text-primary)",
            }}
          />
          {suffix && (
            <span className="font-mono-num text-[11px]" style={{ color: "var(--text-muted)" }}>
              {suffix}
            </span>
          )}
        </div>
      </div>
      <input
        type="range"
        className="ceramic-slider w-full"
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

interface SwitchRowProps {
  label: string;
  checked: boolean;
  disabled?: boolean;
  onChange: (v: boolean) => void;
}

function SwitchRow({ label, checked, disabled, onChange }: SwitchRowProps) {
  return (
    <div
      className="flex items-center justify-between rounded-xl border px-3 py-2 text-[12.5px]"
      style={{ borderColor: "var(--border)", backgroundColor: "var(--bg-subtle)" }}
    >
      <span className="font-medium" style={{ color: "var(--text-primary)" }}>
        {label}
      </span>
      <button
        type="button"
        role="switch"
        aria-checked={checked}
        aria-label={label}
        data-checked={checked}
        disabled={disabled}
        onClick={() => onChange(!checked)}
        className="ceramic-switch"
      >
        <span className="ceramic-switch-thumb" />
      </button>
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
    inspectorTab,
    setInspectorTab,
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
  const hasDenoise =
    options.preset === "lineArt" || options.preset === "inkXDog" || options.preset === "threshold";
  const hasThickness = hasDenoise;
  const hasThreshold = options.preset === "threshold" || options.preset === "inkXDog";
  const hasHalftone = options.preset === "halftone";

  const statusDotColor = serial.error
    ? "var(--magenta)"
    : serial.connecting
      ? "var(--status-warn)"
      : serial.hidActive
        ? "var(--status-ok)"
        : serial.ready
          ? "var(--status-warn)"
          : "var(--text-muted)";

  const serialStatusText = () => {
    const detail = serial.statusDetail ?? serial.error ?? "";
    switch (serial.statusCode) {
      case "restarting":
        return t.serialRestarting;
      case "connecting":
        return t.serialConnecting;
      case "connecting_no_reset":
        return t.serialConnectingNoReset;
      case "ready":
        return t.serialReady;
      case "ready_no_reset":
        return t.serialReadyNoReset;
      case "hid_active":
        return t.serialHidActive;
      case "waiting_pair":
        return t.serialWaitingPair;
      case "hid_lost":
        return t.serialHidLost;
      case "timeout":
        return t.serialTimeout;
      case "timeout_no_reset":
        return t.serialTimeoutNoReset;
      case "packet_rejected":
        return t.serialPacketRejected;
      case "open_failed":
        return formatText(t.serialOpenFailed, { detail });
      case "reset_failed":
        return formatText(t.serialResetFailed, { detail });
      case "reset_release_failed":
        return formatText(t.serialResetReleaseFailed, { detail });
      case "write_failed":
        return formatText(t.serialWriteFailed, { detail });
      case "serial_error":
        return formatText(t.serialError, { detail });
      default:
        return t.serialDisconnected;
    }
  };

  return (
    <aside
      className="flex h-full min-h-0 w-full flex-col overflow-hidden border-l"
      style={{
        backgroundColor: "var(--bg-surface)",
        borderColor: "var(--border)",
      }}
      aria-label={t.inspector}
    >
      {/* Top 2-Tab Segmented Header */}
      <div
        className="flex shrink-0 items-center justify-between gap-2 border-b px-3 py-2.5"
        style={{ borderColor: "var(--border)", backgroundColor: "var(--bg-subtle)" }}
      >
        <div
          className="grid flex-1 grid-cols-2 gap-1 rounded-full border p-0.5"
          style={{ borderColor: "var(--border)", backgroundColor: "var(--bg-well)" }}
          role="tablist"
        >
          <button
            type="button"
            role="tab"
            aria-selected={inspectorTab === "image"}
            onClick={() => setInspectorTab("image")}
            className="flex cursor-pointer items-center justify-center gap-1.5 rounded-full py-1.5 text-[12px] font-medium transition-colors"
            style={{
              backgroundColor: inspectorTab === "image" ? "var(--bg-surface)" : "transparent",
              color: inspectorTab === "image" ? "var(--text-primary)" : "var(--text-secondary)",
              boxShadow: inspectorTab === "image" ? "var(--shadow-ceramic-sm)" : "none",
              fontWeight: inspectorTab === "image" ? 600 : 500,
            }}
          >
            <Sliders className="h-3.5 w-3.5" />
            <span>{t.tabImage}</span>
          </button>

          <button
            type="button"
            role="tab"
            aria-selected={inspectorTab === "hardware"}
            onClick={() => setInspectorTab("hardware")}
            className="flex cursor-pointer items-center justify-center gap-1.5 rounded-full py-1.5 text-[12px] font-medium transition-colors"
            style={{
              backgroundColor: inspectorTab === "hardware" ? "var(--bg-surface)" : "transparent",
              color: inspectorTab === "hardware" ? "var(--text-primary)" : "var(--text-secondary)",
              boxShadow: inspectorTab === "hardware" ? "var(--shadow-ceramic-sm)" : "none",
              fontWeight: inspectorTab === "hardware" ? 600 : 500,
            }}
          >
            <Cpu className="h-3.5 w-3.5" />
            <span>{t.tabHardware}</span>
            <span
              className="h-1.5 w-1.5 rounded-full"
              style={{ backgroundColor: statusDotColor }}
              aria-hidden
            />
          </button>
        </div>

        <button
          type="button"
          onClick={() => setInspectorOpen(false)}
          className="cursor-pointer rounded-full p-1.5 transition-colors hover:bg-[var(--bg-hover)] lg:hidden"
          aria-label={t.flashClose}
        >
          <X className="h-4 w-4" />
        </button>
      </div>

      {/* Scroll-isolated tab content */}
      <div className="scroll-isolate min-h-0 flex-1 overflow-y-auto p-4">
        {inspectorTab === "image" ? (
          <div className="space-y-4" role="tabpanel" aria-label={t.tabImage}>
            <div className="space-y-2.5">
              <div className="flex items-center justify-between text-[11.5px] font-medium" style={{ color: "var(--text-muted)" }}>
                <span>{t.sectionStyle}</span>
                <span className="font-mono-num">5</span>
              </div>

              <div className="grid grid-cols-2 gap-1.5">
                {presets.map((p, idx) => {
                  const active = options.preset === p.id;
                  const isWide = presets.length % 2 === 1 && idx === presets.length - 1;
                  return (
                    <button
                      key={p.id}
                      type="button"
                      disabled={isDrawing}
                      onClick={() => updateOptions({ preset: p.id })}
                      className={`cursor-pointer rounded-xl border px-3 py-2 text-[12px] transition-colors disabled:opacity-40 ${
                        isWide ? "col-span-2 text-center" : "text-left"
                      }`}
                      style={{
                        borderColor: active ? "var(--lime-line)" : "var(--border)",
                        backgroundColor: active ? "var(--lime)" : "var(--bg-subtle)",
                        color: active ? "var(--lime-ink)" : "var(--text-primary)",
                        fontWeight: active ? 600 : 500,
                        boxShadow: active ? "var(--shadow-lime)" : "none",
                      }}
                    >
                      {p.label}
                    </button>
                  );
                })}
              </div>

              <p
                className="rounded-xl border px-3 py-2 text-[12px] leading-relaxed"
                style={{
                  backgroundColor: "var(--bg-subtle)",
                  borderColor: "var(--border)",
                  color: "var(--text-secondary)",
                }}
              >
                {activePreset.desc}
              </p>
            </div>

            <div className="space-y-3.5">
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
                <div className="space-y-2">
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
                      className="ceramic-btn w-full py-1.5 text-[12px]"
                    >
                      <Wand2 className="h-3.5 w-3.5" />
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
                  suffix="px"
                  disabled={isDrawing}
                  onChange={(v) => updateOptions({ thickness: v })}
                />
              )}

              {hasHalftone && (
                <div className="flex items-center justify-between">
                  <span className="text-[12.5px] font-medium" style={{ color: "var(--text-secondary)" }}>
                    {t.halftoneMatrix}
                  </span>
                  <div
                    className="flex gap-0.5 rounded-full border p-0.5"
                    style={{ borderColor: "var(--border)", backgroundColor: "var(--bg-well)" }}
                  >
                    {(["4", "8"] as const).map((sz) => {
                      const active = options.halftoneSize === sz;
                      return (
                        <button
                          key={sz}
                          type="button"
                          disabled={isDrawing}
                          onClick={() => updateOptions({ halftoneSize: sz })}
                          className="cursor-pointer rounded-full px-3 py-1 font-mono-num text-[11.5px] font-medium transition-colors"
                          style={{
                            backgroundColor: active ? "var(--lime)" : "transparent",
                            color: active ? "var(--lime-ink)" : "var(--text-secondary)",
                          }}
                        >
                          {sz}×{sz}
                        </button>
                      );
                    })}
                  </div>
                </div>
              )}

              <SwitchRow
                label={t.invert}
                checked={options.invert}
                disabled={isDrawing}
                onChange={(v) => updateOptions({ invert: v })}
              />

              {/* Collapsible Tone Adjustments */}
              <div
                className="overflow-hidden rounded-xl border"
                style={{ borderColor: "var(--border)", backgroundColor: "var(--bg-subtle)" }}
              >
                <button
                  type="button"
                  onClick={() => setToneOpen((o) => !o)}
                  aria-expanded={toneOpen}
                  className="flex w-full cursor-pointer items-center justify-between px-3 py-2.5 text-[12.5px] font-medium transition-colors hover:bg-[var(--bg-hover)]"
                >
                  <span>{t.toneAdjustments}</span>
                  {toneOpen ? (
                    <ChevronUp className="h-4 w-4" style={{ color: "var(--text-muted)" }} />
                  ) : (
                    <ChevronDown className="h-4 w-4" style={{ color: "var(--text-muted)" }} />
                  )}
                </button>
                {toneOpen && (
                  <div
                    className="space-y-3 border-t px-3 pb-3 pt-3"
                    style={{ borderColor: "var(--border)" }}
                  >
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
                      className="ceramic-btn w-full py-1.5 text-[12px]"
                    >
                      <RotateCcw className="h-3.5 w-3.5" />
                      <span>{t.resetTone}</span>
                    </button>
                  </div>
                )}
              </div>
            </div>
          </div>
        ) : (
          <div className="space-y-4" role="tabpanel" aria-label={t.tabHardware}>
            {/* Live Status Summary Card */}
            <div
              className="flex items-start gap-2.5 rounded-xl border p-3"
              style={{
                backgroundColor: serial.error ? "var(--magenta-soft)" : "var(--bg-subtle)",
                borderColor: serial.error ? "var(--magenta)" : "var(--border)",
              }}
            >
              <span
                className={`mt-1.5 h-2 w-2 shrink-0 rounded-full ${
                  serial.connecting ? "led-breath" : ""
                }`}
                style={{ backgroundColor: statusDotColor }}
              />
              <div className="min-w-0">
                <div className="text-[12.5px] font-semibold" style={{ color: "var(--text-primary)" }}>
                  {serialStatusText()}
                </div>
                <div className="mt-0.5 text-[11.5px]" style={{ color: "var(--text-muted)" }}>
                  {t.sectionDevice}
                </div>
              </div>
            </div>

            {/* Serial Port Selector */}
            <div className="space-y-2.5">
              <div className="flex gap-1.5">
                <select
                  value={selectedPort}
                  disabled={serial.ready || serial.connecting || flashing}
                  onChange={(e) => setSelectedPort(e.target.value)}
                  aria-label={t.sectionDevice}
                  className="font-mono-num min-w-0 flex-1 rounded-xl border px-2.5 py-2 text-[12px] font-medium"
                  style={{
                    backgroundColor: "var(--bg-well)",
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
                  className="ceramic-btn h-9 w-9 shrink-0 p-0"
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
                className={`ceramic-btn w-full py-2 text-[12.5px] ${
                  serial.ready ? "" : "ceramic-btn-lime"
                }`}
              >
                <Usb className="h-4 w-4" />
                <span>
                  {serial.connecting ? t.connecting : serial.ready ? t.disconnect : t.connect}
                </span>
              </button>

              <div className="grid grid-cols-2 gap-2">
                <button
                  type="button"
                  disabled={isDrawing || serial.connecting || !serial.ready || flashing}
                  onClick={() => setManualModalOpen(true)}
                  className="ceramic-btn py-2 text-[12px]"
                >
                  <Gamepad2 className="h-3.5 w-3.5" />
                  <span className="truncate">{t.manualControl.split(" / ")[0]}</span>
                </button>
                <button
                  type="button"
                  disabled={isDrawing || serial.connecting || flashing || !selectedPort}
                  onClick={() => setFlashModalOpen(true)}
                  className="ceramic-btn py-2 text-[12px]"
                >
                  <Zap className="h-3.5 w-3.5" />
                  <span className="truncate">{t.flashFirmware}</span>
                </button>
              </div>
            </div>

            <div className="border-t" style={{ borderColor: "var(--border)" }} />

            {/* Drawing Parameters */}
            <div className="space-y-3">
              <div className="text-[11.5px] font-medium" style={{ color: "var(--text-muted)" }}>
                {t.sectionDrawing}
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
                  <span className="font-medium" style={{ color: "var(--text-secondary)" }}>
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
                    className="font-mono-num w-full rounded-xl border px-2.5 py-1.5 font-medium"
                    style={{
                      backgroundColor: "var(--bg-well)",
                      borderColor: "var(--border)",
                      color: "var(--text-primary)",
                    }}
                  />
                </label>
                <label className="space-y-1 text-[12px]">
                  <span className="font-medium" style={{ color: "var(--text-secondary)" }}>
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
                    className="font-mono-num w-full rounded-xl border px-2.5 py-1.5 font-medium"
                    style={{
                      backgroundColor: "var(--bg-well)",
                      borderColor: "var(--border)",
                      color: "var(--text-primary)",
                    }}
                  />
                </label>
              </div>

              <SwitchRow
                label={t.saveWhenFinished}
                checked={saveWhenFinished}
                disabled={isDrawing}
                onChange={(v) => setDrawingParams({ saveWhenFinished: v })}
              />

              <p className="text-[11.5px] leading-relaxed" style={{ color: "var(--text-muted)" }}>
                {t.cursorHint}
              </p>
            </div>

            {/* Driver Help */}
            <div
              className="overflow-hidden rounded-xl border"
              style={{ borderColor: "var(--border)", backgroundColor: "var(--bg-subtle)" }}
            >
              <button
                type="button"
                onClick={() => setDriverOpen((o) => !o)}
                aria-expanded={driverOpen}
                className="flex w-full cursor-pointer items-center justify-between px-3 py-2 text-[12px] font-medium"
                style={{ color: "var(--text-secondary)" }}
              >
                <span>{t.driverHelp}</span>
                {driverOpen ? <ChevronUp className="h-3.5 w-3.5" /> : <ChevronDown className="h-3.5 w-3.5" />}
              </button>
              {driverOpen && (
                <div
                  className="space-y-2 border-t px-3 pb-3 pt-2 text-[11.5px] leading-relaxed"
                  style={{ borderColor: "var(--border)", color: "var(--text-muted)" }}
                >
                  <p className="m-0">{t.driverBody}</p>
                  <div className="flex flex-wrap gap-3">
                    <button
                      type="button"
                      onClick={() =>
                        void api.openExternalUrl(
                          "https://www.silabs.com/developer-tools/usb-to-uart-bridge-vcp-drivers",
                        )
                      }
                      className="cursor-pointer font-medium underline"
                      style={{ color: "var(--text-primary)" }}
                    >
                      {t.driverCp210x}
                    </button>
                    <button
                      type="button"
                      onClick={() =>
                        void api.openExternalUrl("https://www.wch.cn/downloads/CH341SER_EXE.html")
                      }
                      className="cursor-pointer font-medium underline"
                      style={{ color: "var(--text-primary)" }}
                    >
                      {t.driverCh340}
                    </button>
                  </div>
                </div>
              )}
            </div>
          </div>
        )}
      </div>
    </aside>
  );
}
