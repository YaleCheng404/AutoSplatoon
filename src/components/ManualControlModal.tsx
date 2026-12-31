import { useCallback, useEffect, useRef, useState } from "react";
import { X } from "lucide-react";
import { useWorkbenchStore } from "../store/useWorkbenchStore";
import { api } from "../lib/tauri";
import { InputButtons } from "../lib/input";
import { getDict, resolveLanguage } from "../i18n";

export function ManualControlModal() {
  const { settings, manualModalOpen, setManualModalOpen, serial } = useWorkbenchStore();
  const lang = resolveLanguage(settings.language);
  const t = getDict(lang);
  const [pressedId, setPressedId] = useState<string | null>(null);
  const heldRef = useRef<string | null>(null);

  const releaseAll = useCallback(() => {
    if (!heldRef.current) return;
    heldRef.current = null;
    setPressedId(null);
    void api.sendManualAction(InputButtons.NO_INPUT);
  }, []);

  useEffect(() => {
    if (!manualModalOpen) return;
    const onBlur = () => releaseAll();
    const onVis = () => {
      if (document.hidden) releaseAll();
    };
    window.addEventListener("blur", onBlur);
    document.addEventListener("visibilitychange", onVis);
    return () => {
      window.removeEventListener("blur", onBlur);
      document.removeEventListener("visibilitychange", onVis);
      releaseAll();
      void api.sendManualAction(InputButtons.NO_INPUT);
    };
  }, [manualModalOpen, releaseAll]);

  useEffect(() => {
    if (manualModalOpen && !serial.ready) {
      releaseAll();
      setManualModalOpen(false);
    }
  }, [manualModalOpen, serial.ready, releaseAll, setManualModalOpen]);

  if (!manualModalOpen) return null;

  const press = (id: string, action: number) => (e: React.PointerEvent<HTMLButtonElement>) => {
    e.preventDefault();
    e.currentTarget.setPointerCapture(e.pointerId);
    heldRef.current = id;
    setPressedId(id);
    void api.sendManualAction(action);
  };

  const renderBtn = (
    id: string,
    label: string,
    action: number,
    options?: { icon?: string; primary?: boolean; className?: string; iconOnly?: boolean },
  ) => {
    const active = pressedId === id;
    return (
      <button
        key={id}
        type="button"
        onPointerDown={press(id, action)}
        onPointerUp={releaseAll}
        onPointerCancel={releaseAll}
        onLostPointerCapture={releaseAll}
        title={`${label} · ${t.holdHint}`}
        aria-label={label}
        className={`ink-btn select-none touch-none ${options?.primary ? "ink-btn-primary" : ""} ${options?.className ?? ""}`}
        style={
          active
            ? {
                backgroundColor: "var(--ink-lime)",
                color: "#14131d",
                borderColor: "#14131d",
                transform: "translate(1px, 1px)",
                boxShadow: "0px 0px 0px transparent",
              }
            : undefined
        }
      >
        {options?.icon && (
          <img
            src={`/art/${options.icon}.svg`}
            alt=""
            className={`${options.iconOnly ? "h-12 w-12" : "h-7 w-7"} object-contain`}
            style={{
              filter: active
                ? "brightness(0)"
                : options.primary
                  ? "brightness(0) invert(1)"
                  : "var(--pad-icon-filter, none)",
            }}
          />
        )}
        {!options?.iconOnly && <span className="text-[13px] font-black">{label}</span>}
      </button>
    );
  };

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/60 p-4 backdrop-blur-sm"
      role="dialog"
      aria-modal="true"
      aria-label={t.manualTitle}
    >
      <div className="ink-card ink-pop-in w-full max-w-[640px] overflow-hidden" style={{ boxShadow: "var(--shadow-panel)" }}>
        {/* Header banner */}
        <div
          className="relative flex items-center justify-between border-b-2 px-4 py-3"
          style={{ borderColor: "var(--border)", backgroundColor: "var(--bg-elevated)" }}
        >
          <div className="flex items-center gap-3">
            <div
              className="flex h-10 w-10 items-center justify-center rounded-xl border-2"
              style={{ backgroundColor: "var(--ink-purple)", borderColor: "#14131d" }}
            >
              <img src="/art/pad-guide.svg" alt="" className="h-6 w-6 brightness-0 invert" />
            </div>
            <div>
              <div className="text-[16px] font-black">{t.manualTitle}</div>
              <div className="text-[11.5px] font-semibold" style={{ color: "var(--text-muted)" }}>
                {t.manualSubtitle}
              </div>
            </div>
          </div>
          <button
            type="button"
            onClick={() => {
              releaseAll();
              setManualModalOpen(false);
            }}
            className="ink-btn p-1.5"
            aria-label={t.flashClose}
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="space-y-4 p-4">
          <p className="rounded-xl border-2 px-3 py-2 text-[12px] leading-relaxed" style={{ borderColor: "var(--border)", backgroundColor: "var(--bg-input)", color: "var(--text-secondary)" }}>
            {t.manualHint}
          </p>

          {/* Shoulders */}
          <div className="grid grid-cols-5 gap-2">
            {renderBtn("ZL", "ZL", InputButtons.BTN_ZL, { className: "h-12" })}
            {renderBtn("L", "L", InputButtons.BTN_L, { className: "h-12" })}
            {renderBtn("LR", t.btnPairLR, InputButtons.BTN_L | InputButtons.BTN_R, {
              primary: true,
              className: "h-12",
            })}
            {renderBtn("R", "R", InputButtons.BTN_R, { className: "h-12" })}
            {renderBtn("ZR", "ZR", InputButtons.BTN_ZR, { className: "h-12" })}
          </div>

          {/* D-pad & ABXY */}
          <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
            {/* Left D-pad */}
            <div className="grid grid-cols-3 gap-2">
              <div />
              {renderBtn("Up", t.btnUp, InputButtons.DPAD_U, { icon: "pad-up", iconOnly: true, className: "h-16" })}
              <div />
              {renderBtn("Left", t.btnLeft, InputButtons.DPAD_L, { icon: "pad-left", iconOnly: true, className: "h-16" })}
              {renderBtn("LClick", t.btnL3, InputButtons.BTN_LCLICK, { icon: "pad-l3", iconOnly: true, className: "h-16" })}
              {renderBtn("Right", t.btnRight, InputButtons.DPAD_R, { icon: "pad-right", iconOnly: true, className: "h-16" })}
              <div />
              {renderBtn("Down", t.btnDown, InputButtons.DPAD_D, { icon: "pad-down", iconOnly: true, className: "h-16" })}
              <div />
            </div>

            {/* Right ABXY */}
            <div className="grid grid-cols-3 gap-2">
              <div />
              {renderBtn("X", "X", InputButtons.BTN_X, { icon: "pad-x", iconOnly: true, className: "h-16" })}
              <div />
              {renderBtn("Y", "Y", InputButtons.BTN_Y, { icon: "pad-y", iconOnly: true, className: "h-16" })}
              <div />
              {renderBtn("A", "A", InputButtons.BTN_A, { icon: "pad-a", iconOnly: true, className: "h-16" })}
              <div />
              {renderBtn("B", "B", InputButtons.BTN_B, { icon: "pad-b", iconOnly: true, className: "h-16" })}
              <div />
            </div>
          </div>

          {/* System row */}
          <div className="grid grid-cols-4 gap-2">
            {renderBtn("Minus", "−", InputButtons.BTN_MINUS, { className: "h-12 text-xl" })}
            {renderBtn("Plus", "+", InputButtons.BTN_PLUS, { className: "h-12 text-xl" })}
            {renderBtn("Capture", t.btnCapture, InputButtons.BTN_CAPTURE, { className: "h-12" })}
            {renderBtn("Home", t.btnHome, InputButtons.BTN_HOME, { className: "h-12" })}
          </div>
        </div>
      </div>
    </div>
  );
}
