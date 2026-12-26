import { useEffect, useRef } from "react";
import { X, Zap } from "lucide-react";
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

  if (!flashModalOpen) return null;

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/60 p-4 backdrop-blur-sm"
      role="dialog"
      aria-modal="true"
      aria-label={t.flashTitle}
    >
      <div className="ink-card ink-pop-in w-full max-w-[620px] overflow-hidden" style={{ boxShadow: "var(--shadow-panel)" }}>
        <div
          className="flex items-center justify-between border-b-2 px-4 py-3"
          style={{ borderColor: "var(--border)", backgroundColor: "var(--bg-elevated)" }}
        >
          <div className="flex items-center gap-3">
            <div
              className="flex h-10 w-10 items-center justify-center rounded-xl border-2"
              style={{ backgroundColor: "var(--ink-lime)", borderColor: "#14131d" }}
            >
              <img src="/art/squid-purple.svg" alt="" className="h-7 w-7 object-contain" />
            </div>
            <div>
              <div className="text-[16px] font-black">{t.flashTitle}</div>
              <div className="text-[11.5px] font-semibold" style={{ color: "var(--text-muted)" }}>
                {t.flashSubtitle}
              </div>
            </div>
          </div>
          <button
            type="button"
            disabled={flashing}
            onClick={() => setFlashModalOpen(false)}
            className="ink-btn p-1.5"
            aria-label={t.flashClose}
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="space-y-3 p-4">
          <p
            className="rounded-xl border-2 px-3 py-2 text-[12.5px] leading-relaxed"
            style={{
              borderColor: "var(--border)",
              backgroundColor: "var(--bg-input)",
              color: "var(--text-secondary)",
            }}
          >
            {selectedPort ? formatText(t.flashDesc, { port: selectedPort }) : t.flashNoPort}
          </p>

          <div
            ref={logRef}
            className="h-52 overflow-y-auto rounded-xl border-2 p-3 font-mono text-[11.5px] leading-relaxed"
            style={{
              borderColor: "var(--border)",
              backgroundColor: "#0c0c13",
              color: "#e2e2f0",
            }}
          >
            {flashLogs.length === 0 ? (
              <span className="opacity-50">—</span>
            ) : (
              flashLogs.map((line, i) => (
                <div key={i} className="whitespace-pre-wrap break-all">
                  {line}
                </div>
              ))
            )}
          </div>

          <div className="space-y-1">
            <div className="flex justify-between gap-3 text-[11.5px] font-bold">
              <span
                className="min-w-0 truncate"
                style={
                  flashDone && !flashSuccess && !flashCanceled && flashError
                    ? { color: "var(--ink-magenta)" }
                    : undefined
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
                    ? `${flashPercent}%`
                    : ""}
              </span>
              <span className="shrink-0 tabular-nums">{flashPercent}%</span>
            </div>
            <div
              className="h-2.5 w-full overflow-hidden rounded-full border"
              style={{ borderColor: "var(--border)", backgroundColor: "var(--bg-input)" }}
            >
              <div
                className="h-full transition-[width] duration-150"
                style={{
                  width: `${flashPercent}%`,
                  background: flashDone && !flashSuccess
                    ? "var(--ink-magenta)"
                    : "linear-gradient(90deg, var(--ink-purple), var(--ink-lime))",
                }}
              />
            </div>
          </div>

          <div className="flex justify-end gap-2 pt-1">
            <button
              type="button"
              disabled={flashing || !selectedPort}
              onClick={() => void startFlash()}
              className="ink-btn ink-btn-primary px-4 py-1.5 text-[12.5px]"
            >
              <Zap className="h-4 w-4" />
              <span>{t.flashStart}</span>
            </button>
            <button
              type="button"
              onClick={() => (flashing ? void cancelFlash() : setFlashModalOpen(false))}
              className={`ink-btn px-4 py-1.5 text-[12.5px] ${flashing ? "ink-btn-danger" : ""}`}
            >
              {flashing ? t.flashCancel : t.flashClose}
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}
