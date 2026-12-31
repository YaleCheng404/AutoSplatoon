import { useEffect, useRef } from "react";
import { Check, Terminal, X, Zap } from "lucide-react";
import { useWorkbenchStore } from "../store/useWorkbenchStore";
import { formatText, getDict, resolveLanguage } from "../i18n";

export function FlashFirmwareModal() {
  const {
    settings,
    selectedPort,
    flashModalOpen,
    flashLogs,
    flashPercent,
    flashing,
    flashDone,
    flashSuccess,
    flashCanceled,
    flashError,
    setFlashModalOpen,
    startFlash,
    cancelFlash,
  } = useWorkbenchStore();

  const lang = resolveLanguage(settings.language);
  const t = getDict(lang);
  const logRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (logRef.current) {
      logRef.current.scrollTop = logRef.current.scrollHeight;
    }
  }, [flashLogs]);

  useEffect(() => {
    if (!flashModalOpen) return;
    const onEsc = (e: KeyboardEvent) => {
      if (e.key === "Escape" && !flashing) setFlashModalOpen(false);
    };
    window.addEventListener("keydown", onEsc);
    return () => window.removeEventListener("keydown", onEsc);
  }, [flashModalOpen, flashing, setFlashModalOpen]);

  if (!flashModalOpen) return null;

  const activeStep = flashDone && flashSuccess ? 3 : flashing ? (flashPercent >= 15 ? 2 : 1) : 0;
  const steps = [
    { id: 1, label: t.flashStepDetect },
    { id: 2, label: t.flashStepWrite },
    { id: 3, label: t.flashStepDone },
  ];

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center p-4 backdrop-blur-sm"
      style={{ backgroundColor: "var(--scrim)" }}
      role="dialog"
      aria-modal="true"
      aria-label={t.flashTitle}
      onClick={() => !flashing && setFlashModalOpen(false)}
    >
      <div
        className="ceramic-card modal-enter w-full max-w-[640px] overflow-hidden"
        style={{ boxShadow: "var(--shadow-ceramic-lg)" }}
        onClick={(e) => e.stopPropagation()}
      >
        <div
          className="flex items-center justify-between border-b px-5 py-3.5"
          style={{ borderColor: "var(--border)", backgroundColor: "var(--bg-subtle)" }}
        >
          <div className="flex items-center gap-3">
            <div
              className="flex h-10 w-10 items-center justify-center rounded-2xl"
              style={{ backgroundColor: "var(--lime)", color: "var(--lime-ink)" }}
            >
              <Zap className="h-5 w-5" />
            </div>
            <div>
              <div className="text-[15.5px] font-semibold">{t.flashTitle}</div>
              <div className="text-[12px]" style={{ color: "var(--text-muted)" }}>
                {t.flashSubtitle}
              </div>
            </div>
          </div>
          <button
            type="button"
            disabled={flashing}
            onClick={() => setFlashModalOpen(false)}
            className="ceramic-btn h-8 w-8 p-0"
            aria-label={t.flashClose}
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="space-y-3.5 p-5">
          {/* 3-Step Status Strip */}
          <div className="grid grid-cols-3 gap-2">
            {steps.map((s) => {
              const completed = activeStep > s.id || (s.id === 3 && flashDone && flashSuccess);
              const current = activeStep === s.id && !completed;
              const nextReady = activeStep === 0 && s.id === 1 && Boolean(selectedPort);
              return (
                <div
                  key={s.id}
                  className="flex items-center gap-2 rounded-xl border px-3 py-2 text-[12px]"
                  style={{
                    backgroundColor: completed
                      ? "var(--lime)"
                      : current || nextReady
                        ? "var(--bg-hover)"
                        : "var(--bg-subtle)",
                    borderColor:
                      completed || current || nextReady ? "var(--lime-line)" : "var(--border)",
                    color: completed ? "var(--lime-ink)" : "var(--text-primary)",
                    fontWeight: completed || current || nextReady ? 600 : 500,
                  }}
                >
                  <span
                    className="flex h-5 w-5 shrink-0 items-center justify-center rounded-full font-mono-num text-[10.5px]"
                    style={{
                      backgroundColor: completed
                        ? "var(--lime-ink)"
                        : current || nextReady
                          ? "var(--lime)"
                          : "var(--bg-well)",
                      color: completed
                        ? "var(--lime)"
                        : current || nextReady
                          ? "var(--lime-ink)"
                          : "var(--text-secondary)",
                    }}
                  >
                    {completed ? <Check className="h-3 w-3" /> : s.id}
                  </span>
                  <span className="truncate">{s.label}</span>
                </div>
              );
            })}
          </div>

          <p
            className="m-0 rounded-xl border px-3.5 py-2.5 text-[12.5px] leading-relaxed"
            style={{
              borderColor: "var(--border)",
              backgroundColor: "var(--bg-subtle)",
              color: "var(--text-secondary)",
            }}
          >
            {selectedPort ? formatText(t.flashDesc, { port: selectedPort }) : t.flashNoPort}
          </p>

          {/* Terminal Log Window */}
          <div
            className="overflow-hidden rounded-2xl border"
            style={{ borderColor: "var(--border-strong)", backgroundColor: "var(--terminal-bg)" }}
          >
            <div
              className="flex items-center gap-1.5 border-b px-3.5 py-1.5 font-mono-num text-[11px]"
              style={{ borderColor: "rgba(255,255,255,0.08)", color: "rgba(255,255,255,0.52)" }}
            >
              <Terminal className="h-3.5 w-3.5" />
              <span>espflash · {selectedPort || "—"}</span>
            </div>
            <div
              ref={logRef}
              className="scroll-isolate h-48 overflow-y-auto p-3.5 font-mono-num text-[11.5px] leading-relaxed"
              style={{ color: "var(--terminal-ink)" }}
            >
              {flashLogs.length === 0 ? (
                <span style={{ color: "rgba(255,255,255,0.45)" }}>{t.flashLogIdle}</span>
              ) : (
                flashLogs.map((line, i) => (
                  <div key={i} className="whitespace-pre-wrap break-all">
                    {line}
                  </div>
                ))
              )}
            </div>
          </div>

          {/* Progress bar */}
          <div className="space-y-1.5">
            <div className="flex items-center justify-between gap-3 text-[12px] font-medium">
              <span
                className="min-w-0 truncate"
                style={
                  flashDone && !flashSuccess && !flashCanceled && flashError
                    ? { color: "var(--magenta-ink)" }
                    : flashDone && flashSuccess
                      ? { color: "var(--status-ok)" }
                      : { color: "var(--text-secondary)" }
                }
                title={
                  flashDone && !flashSuccess && !flashCanceled && flashError
                    ? formatText(t.flashFailed, { error: flashError })
                    : undefined
                }
              >
                {flashDone
                  ? flashSuccess
                    ? t.flashSuccess
                    : flashCanceled
                      ? t.flashCanceled
                      : flashError
                        ? formatText(t.flashFailed, { error: flashError })
                        : ""
                  : flashing
                    ? `${t.flashStepWrite}…`
                    : ""}
              </span>
              <span className="font-mono-num shrink-0 font-semibold">{flashPercent}%</span>
            </div>
            <div
              className="h-2 w-full overflow-hidden rounded-full border"
              style={{ borderColor: "var(--border)", backgroundColor: "var(--bg-well)" }}
            >
              <div
                className="h-full origin-left rounded-full transition-transform duration-150"
                style={{
                  width: "100%",
                  transform: `scaleX(${Math.max(0, Math.min(100, flashPercent)) / 100})`,
                  backgroundColor:
                    flashDone && !flashSuccess ? "var(--magenta)" : "var(--lime)",
                }}
              />
            </div>
          </div>

          <div className="flex justify-end gap-2 pt-1">
            <button
              type="button"
              disabled={flashing || !selectedPort}
              onClick={() => void startFlash()}
              className="ceramic-btn ceramic-btn-lime px-4 py-2 text-[12.5px]"
            >
              <Zap className="h-4 w-4" />
              <span>{t.flashStart}</span>
            </button>
            <button
              type="button"
              onClick={() => (flashing ? void cancelFlash() : setFlashModalOpen(false))}
              className={`ceramic-btn px-4 py-2 text-[12.5px] ${
                flashing ? "ceramic-btn-magenta" : ""
              }`}
            >
              {flashing ? t.flashCancel : t.flashClose}
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}
