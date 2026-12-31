import { Pause, Play, Square } from "lucide-react";
import { useWorkbenchStore } from "../store/useWorkbenchStore";
import { formatText, getDict, resolveLanguage } from "../i18n";

function formatDuration(ms: number): string {
  const s = Math.floor(ms / 1000);
  const hh = String(Math.floor(s / 3600)).padStart(2, "0");
  const mm = String(Math.floor((s % 3600) / 60)).padStart(2, "0");
  const ss = String(s % 60).padStart(2, "0");
  return `${hh}:${mm}:${ss}`;
}

export function TaskStrip() {
  const {
    settings,
    loadedImage,
    finalBitmap,
    processing,
    planSummary,
    serial,
    drawingState,
    drawingProgress,
    overrunMs,
    lastElapsedMs,
    startDrawing,
    pauseDrawing,
    resumeDrawing,
    stopDrawing,
    openHardwareInspector,
  } = useWorkbenchStore();

  const lang = resolveLanguage(settings.language);
  const t = getDict(lang);

  const isRunning = drawingState === "running";
  const isPaused = drawingState === "paused" || drawingState === "overrun";
  const isActive = isRunning || isPaused;

  // Hide idle strip on Welcome Stage when nothing is loaded or connected
  if (!loadedImage && !serial.ready && !serial.connecting && drawingState === "idle") {
    return null;
  }

  const lampColor = serial.error || drawingState === "overrun"
    ? "var(--magenta)"
    : serial.connecting
      ? "var(--status-warn)"
      : serial.hidActive
        ? "var(--status-ok)"
        : serial.ready
          ? "var(--status-warn)"
          : "var(--text-muted)";

  const serialMessage = () => {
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

  const taskStateText = () => {
    if (isRunning && drawingProgress) {
      return formatText(t.stateDrawing, {
        row: drawingProgress.row,
        col: drawingProgress.column,
      });
    }
    if (drawingState === "overrun" && overrunMs !== null) {
      return formatText(t.stateOverrun, { ms: overrunMs });
    }
    if (drawingState === "paused") return t.statePaused;
    if (drawingState === "finished") return t.stateFinished;
    if (drawingState === "stopped") return t.stateStopped;
    if (processing) return t.stateProcessing;
    if (finalBitmap) return t.stateReady;
    if (!loadedImage) return t.stateChooseSample;
    return t.stateProcessing;
  };

  const progressPct =
    drawingState === "finished"
      ? 100
      : isActive && drawingProgress
        ? drawingProgress.percent
        : 0;

  const canStart =
    !isActive && !processing && Boolean(finalBitmap) && serial.ready && serial.hidActive;

  return (
    <footer
      className="relative z-20 flex min-h-[54px] shrink-0 flex-wrap items-center justify-between gap-x-4 gap-y-2 px-3 py-2 sm:px-4"
      style={{
        backgroundColor: "var(--bg-surface)",
        borderTop: "1px solid var(--border)",
      }}
    >
      {/* Left: Progress Hero + Status */}
      <div className="flex min-w-0 flex-1 items-center gap-3">
        {isActive || drawingState === "finished" ? (
          <span
            className="font-mono-num shrink-0 text-[20px] font-bold leading-none"
            style={{ color: drawingState === "overrun" ? "var(--magenta)" : "var(--text-primary)" }}
          >
            {progressPct}%
          </span>
        ) : (
          <button
            type="button"
            onClick={openHardwareInspector}
            title={t.openHardwareHint}
            className="flex shrink-0 cursor-pointer items-center gap-2 rounded-full border px-2.5 py-1 text-[11.5px] font-medium transition-colors hover:bg-[var(--bg-hover)]"
            style={{ borderColor: "var(--border)", color: "var(--text-secondary)" }}
          >
            <span
              className={`h-2 w-2 rounded-full ${serial.connecting ? "led-breath" : ""}`}
              style={{ backgroundColor: lampColor }}
            />
            <span className="max-w-[180px] truncate">{serialMessage()}</span>
          </button>
        )}

        <div className="flex min-w-[110px] max-w-[260px] flex-1 flex-col gap-1">
          <div
            className="h-1.5 w-full overflow-hidden rounded-full"
            style={{ backgroundColor: "var(--bg-well)", border: "1px solid var(--border)" }}
            role="progressbar"
            aria-valuenow={progressPct}
            aria-valuemin={0}
            aria-valuemax={100}
            aria-label={t.taskTitle}
          >
            <div
              className="h-full origin-left rounded-full transition-transform duration-150"
              style={{
                width: "100%",
                transform: `scaleX(${Math.max(0, Math.min(100, progressPct)) / 100})`,
                backgroundColor:
                  drawingState === "overrun" || serial.error
                    ? "var(--magenta)"
                    : "var(--lime)",
              }}
            />
          </div>
          <div className="flex items-center justify-between gap-2 text-[11px]">
            <span
              className="truncate font-medium"
              style={{
                color:
                  drawingState === "overrun"
                    ? "var(--magenta-ink)"
                    : drawingState === "finished"
                      ? "var(--status-ok)"
                      : "var(--text-muted)",
              }}
            >
              {taskStateText()}
            </span>
            {(isActive || lastElapsedMs > 0) && (
              <span className="font-mono-num shrink-0" style={{ color: "var(--text-muted)" }}>
                {formatText(t.elapsed, { time: formatDuration(lastElapsedMs) })}
              </span>
            )}
          </div>
        </div>
      </div>

      {/* Center: Compact Tabular Metrics */}
      <div className="hidden items-center gap-4 text-[11.5px] md:flex">
        <div className="flex items-baseline gap-1.5">
          <span style={{ color: "var(--text-muted)" }}>{t.blackPixels}</span>
          <span
            className="font-mono-num font-semibold"
            title={
              planSummary?.skippedPixels
                ? formatText(t.skippedTip, { count: planSummary.skippedPixels })
                : undefined
            }
          >
            {planSummary
              ? planSummary.skippedPixels > 0
                ? formatText(t.pixelsSkipped, {
                    total: planSummary.blackPixels.toLocaleString(),
                    skipped: planSummary.skippedPixels.toLocaleString(),
                  })
                : planSummary.blackPixels.toLocaleString()
              : "—"}
          </span>
        </div>
        <div className="flex items-baseline gap-1.5">
          <span style={{ color: "var(--text-muted)" }}>{t.estimatedTime}</span>
          <span className="font-mono-num font-semibold">
            {planSummary ? formatDuration(planSummary.durationMs) : "—"}
          </span>
        </div>
        <div className="hidden items-baseline gap-1.5 xl:flex">
          <span style={{ color: "var(--text-muted)" }}>{t.actionCount}</span>
          <span className="font-mono-num font-semibold">
            {planSummary ? planSummary.frameCount.toLocaleString() : "—"}
          </span>
        </div>
      </div>

      {/* Right: Execution Controls */}
      <div className="flex shrink-0 items-center gap-1.5">
        <button
          type="button"
          disabled={!canStart}
          onClick={() => void startDrawing()}
          title={serial.ready && !serial.hidActive ? t.pairFirstTip : undefined}
          className="ceramic-btn ceramic-btn-lime px-3.5 py-1.5 text-[12.5px]"
        >
          <Play className="h-3.5 w-3.5 fill-current" />
          <span>{t.startDrawing}</span>
        </button>

        {isActive && (
          <>
            <button
              type="button"
              onClick={() => (isPaused ? void resumeDrawing() : void pauseDrawing())}
              className="ceramic-btn px-3 py-1.5 text-[12px]"
            >
              {isPaused ? <Play className="h-3.5 w-3.5" /> : <Pause className="h-3.5 w-3.5" />}
              <span>{isPaused ? t.resume : t.pause}</span>
            </button>

            <button
              type="button"
              onClick={() => void stopDrawing()}
              className="ceramic-btn ceramic-btn-magenta px-3 py-1.5 text-[12px]"
            >
              <Square className="h-3 w-3 fill-current" />
              <span>{t.stop}</span>
            </button>
          </>
        )}
      </div>
    </footer>
  );
}
