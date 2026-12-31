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
    const onEsc = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        releaseAll();
        setManualModalOpen(false);
      }
    };
    window.addEventListener("blur", onBlur);
    document.addEventListener("visibilitychange", onVis);
    window.addEventListener("keydown", onEsc);
    return () => {
      window.removeEventListener("blur", onBlur);
      document.removeEventListener("visibilitychange", onVis);
      window.removeEventListener("keydown", onEsc);
      releaseAll();
      void api.sendManualAction(InputButtons.NO_INPUT);
    };
  }, [manualModalOpen, releaseAll, setManualModalOpen]);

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

  const renderKey = (
    id: string,
    label: string,
    action: number,
    options?: {
      icon?: string;
      round?: boolean;
      pair?: boolean;
      className?: string;
      iconOnly?: boolean;
    },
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
        className={`pad-key ${options?.round ? "rounded-full" : "rounded-xl"} ${
          options?.pair ? "is-pair" : ""
        } ${active ? "is-pressed" : ""} ${options?.className ?? ""}`}
      >
        {options?.icon && (
          <img
            src={`/art/${options.icon}.svg`}
            alt=""
            className={`${options.iconOnly ? "h-10 w-10" : "h-6 w-6"} pointer-events-none object-contain`}
            style={{
              filter: active
                ? options.pair
                  ? "brightness(0) invert(1)"
                  : "brightness(0)"
                : "var(--pad-icon-filter, none)",
            }}
          />
        )}
        {!options?.iconOnly && <span className="text-[12.5px] font-semibold">{label}</span>}
      </button>
    );
  };

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center p-4 backdrop-blur-sm"
      style={{ backgroundColor: "var(--scrim)" }}
      role="dialog"
      aria-modal="true"
      aria-label={t.manualTitle}
      onClick={() => {
        releaseAll();
        setManualModalOpen(false);
      }}
    >
      <div
        className="ceramic-card modal-enter w-full max-w-[700px] overflow-hidden"
        style={{ boxShadow: "var(--shadow-ceramic-lg)" }}
        onClick={(e) => e.stopPropagation()}
      >
        {/* Header */}
        <div
          className="flex items-center justify-between border-b px-5 py-3.5"
          style={{ borderColor: "var(--border)", backgroundColor: "var(--bg-subtle)" }}
        >
          <div className="flex items-center gap-3">
            <div
              className="flex h-10 w-10 items-center justify-center rounded-2xl"
              style={{ backgroundColor: "var(--lime)", color: "var(--lime-ink)" }}
            >
              <img src="/art/pad-guide.svg" alt="" className="h-5 w-5 brightness-0" />
            </div>
            <div>
              <div className="text-[15.5px] font-semibold">{t.manualTitle}</div>
              <div className="text-[12px]" style={{ color: "var(--text-muted)" }}>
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
            className="ceramic-btn h-8 w-8 p-0"
            aria-label={t.flashClose}
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="space-y-4 p-5">
          <p
            className="m-0 rounded-xl border px-3.5 py-2.5 text-[12.5px] leading-relaxed"
            style={{
              borderColor: "var(--border)",
              backgroundColor: "var(--bg-subtle)",
              color: "var(--text-secondary)",
            }}
          >
            {t.manualHint}
          </p>

          {/* Shoulder bumpers + Hero L+R Pair bar */}
          <div className="grid grid-cols-5 items-center gap-2.5">
            {renderKey("ZL", "ZL", InputButtons.BTN_ZL, { className: "h-11 font-mono-num" })}
            {renderKey("L", "L", InputButtons.BTN_L, { className: "h-11 font-mono-num" })}
            {renderKey("LR", t.btnPairLR, InputButtons.BTN_L | InputButtons.BTN_R, {
              pair: true,
              round: true,
              className: "h-11",
            })}
            {renderKey("R", "R", InputButtons.BTN_R, { className: "h-11 font-mono-num" })}
            {renderKey("ZR", "ZR", InputButtons.BTN_ZR, { className: "h-11 font-mono-num" })}
          </div>

          {/* Tactile Simplified Switch Pro Controller Chassis */}
          <div
            className="grid grid-cols-1 items-center gap-5 rounded-[28px] px-6 py-6 sm:grid-cols-[1fr_144px_1fr]"
            style={{
              backgroundColor: "var(--pad-chassis)",
              boxShadow: "var(--pad-chassis-shadow)",
            }}
          >
            {/* Left Cross D-pad Cluster */}
            <div className="mx-auto grid grid-cols-3 grid-rows-3 gap-1.5">
              <div />
              {renderKey("Up", t.btnUp, InputButtons.DPAD_U, {
                icon: "pad-up",
                iconOnly: true,
                className: "h-14 w-14",
              })}
              <div />
              {renderKey("Left", t.btnLeft, InputButtons.DPAD_L, {
                icon: "pad-left",
                iconOnly: true,
                className: "h-14 w-14",
              })}
              {renderKey("LClick", t.btnL3, InputButtons.BTN_LCLICK, {
                icon: "pad-l3",
                iconOnly: true,
                round: true,
                className: "h-14 w-14",
              })}
              {renderKey("Right", t.btnRight, InputButtons.DPAD_R, {
                icon: "pad-right",
                iconOnly: true,
                className: "h-14 w-14",
              })}
              <div />
              {renderKey("Down", t.btnDown, InputButtons.DPAD_D, {
                icon: "pad-down",
                iconOnly: true,
                className: "h-14 w-14",
              })}
              <div />
            </div>

            {/* Center System Cluster */}
            <div className="flex flex-col items-center gap-3">
              <div className="flex items-center gap-3">
                {renderKey("Minus", "−", InputButtons.BTN_MINUS, {
                  round: true,
                  className: "h-10 w-10 text-lg",
                })}
                {renderKey("Plus", "+", InputButtons.BTN_PLUS, {
                  round: true,
                  className: "h-10 w-10 text-lg",
                })}
              </div>
              <span
                className="chamfer-badge px-2.5 py-0.5 font-mono-num text-[10px] font-semibold"
                style={{ backgroundColor: "var(--bg-surface)", color: "var(--text-muted)" }}
              >
                PRO · HID
              </span>
              <div className="grid w-full grid-cols-2 gap-2">
                {renderKey("Capture", t.btnCapture, InputButtons.BTN_CAPTURE, {
                  className: "h-9 text-[11px]",
                })}
                {renderKey("Home", t.btnHome, InputButtons.BTN_HOME, {
                  round: true,
                  className: "h-9 text-[11px]",
                })}
              </div>
            </div>

            {/* Right Diamond ABXY Cluster */}
            <div className="mx-auto grid grid-cols-3 grid-rows-3 gap-1.5">
              <div />
              {renderKey("X", "X", InputButtons.BTN_X, {
                icon: "pad-x",
                iconOnly: true,
                round: true,
                className: "h-14 w-14",
              })}
              <div />
              {renderKey("Y", "Y", InputButtons.BTN_Y, {
                icon: "pad-y",
                iconOnly: true,
                round: true,
                className: "h-14 w-14",
              })}
              <div />
              {renderKey("A", "A", InputButtons.BTN_A, {
                icon: "pad-a",
                iconOnly: true,
                round: true,
                className: "h-14 w-14",
              })}
              <div />
              {renderKey("B", "B", InputButtons.BTN_B, {
                icon: "pad-b",
                iconOnly: true,
                round: true,
                className: "h-14 w-14",
              })}
              <div />
            </div>
          </div>

          <p className="m-0 text-center text-[11.5px]" style={{ color: "var(--text-muted)" }}>
            {t.padResetHint}
          </p>
        </div>
      </div>
    </div>
  );
}
