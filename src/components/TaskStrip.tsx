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
  } = useWorkbenchStore();

  const lang = resolveLanguage(settings.language);
  const t = getDict(lang);

  const isRunning = drawingState === "running";
  const isPaused = drawingState === "paused" || drawingState === "overrun";
  const isActive = isRunning || isPaused;

  const lampColor = serial.error
    ? "var(--ink-magenta)"
    : serial.connecting
      ? "var(--ink-amber)"
      : serial.hidActive
        ? "var(--ink-cyan)"
        : serial.ready
          ? "var(--ink-purple)"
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
        percent: drawingProgress.percent,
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
      className="relative z-20 shrink-0 px-3 py-2 sm:px-4"
      style={{
        backgroundColor: "var(--bg-surface)",
        borderTop: "2px solid var(--border)",
      }}
    >
      {/* Top metrics row */}
      <div className="mb-1.5 flex flex-wrap items-center justify-between gap-2">
        <div className="flex items-center gap-2">
          <img
            src="/art/paint-roller.svg"
            alt=""
            className="h-5 w-5"
            style={{ filter: "var(--roller-icon-filter, none)" }}
          />
          <span className="text-[12.5px] font-black">{t.taskTitle}</span>
          {drawingState === "finished" && (
            <img
              src="/art/squid-purple.svg"
              alt=""
              className="ink-pop-in h-5 w-5"
            />
          )}
        </div>

        <div className="flex flex-wrap items-center gap-4 text-[11.5px]">
          <div className="flex items-baseline gap-1.5">
            <span style={{ color: "var(--text-muted)" }}>{t.blackPixels}</span>
            <span
              className="tabular-nums font-black"
              title={
                planSummary?.skippedPixels
                  ? formatText(t.skippedTip, { count: planSummary.skippedPixels })
                  : undefined
              }
            >
              {planSummary
                ? planSummary.skippedPixels > 0
                  ? formatText(t.pixelsSkipped, {
                      total: planSummary.blackPixels,
                      skipped: planSummary.skippedPixels,
                    })
                  : planSummary.blackPixels
                : "—"}
            </span>
          </div>
          <div className="flex items-baseline gap-1.5">
            <span style={{ color: "var(--text-muted)" }}>{t.estimatedTime}</span>
            <span className="tabular-nums font-black">
              {planSummary ? formatDuration(planSummary.durationMs) : "—"}
            </span>
          </div>
          <div className="hidden items-baseline gap-1.5 sm:flex">
            <span style={{ color: "var(--text-muted)" }}>{t.actionCount}</span>
            <span className="tabular-nums font-black">
              {planSummary ? planSummary.frameCount : "—"}
            </span>
          </div>
        </div>
      </div>

      {/* Vibrant ink progress bar */}
      <div
        className="mb-2 h-2 w-full overflow-hidden rounded-full border"
        style={{ backgroundColor: "var(--bg-input)", borderColor: "var(--border)" }}
        role="progressbar"
        aria-valuenow={progressPct}
        aria-valuemin={0}
        aria-valuemax={100}
      >
        <div
          className="h-full transition-[width] duration-150"
          style={{
            width: `${progressPct}%`,
            background:
              drawingState === "finished"
                ? "var(--ink-lime)"
                : "linear-gradient(90deg, var(--ink-purple), var(--ink-magenta), var(--ink-cyan))",
          }}
        />
      </div>

      {/* Controls & live status */}
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex min-w-0 flex-1 flex-wrap items-center gap-x-3 gap-y-0.5 text-[11.5px]">
          <div className="flex items-center gap-1.5 font-bold" style={{ color: "var(--text-secondary)" }}>
            <span
              className="inline-block h-2.5 w-2.5 shrink-0 rounded-full border border-[#14131d]"
              style={{ backgroundColor: lampColor }}
            />
            <span className="truncate">{serialMessage()}</span>
          </div>
          <span className="hidden sm:inline" style={{ color: "var(--border-strong)" }}>
            ·
          </span>
          <span
            className="truncate font-semibold"
            style={{
              color:
                drawingState === "overrun"
                  ? "var(--ink-magenta)"
                  : drawingState === "finished"
                    ? "var(--ink-cyan)"
                    : "var(--text-muted)",
            }}
          >
            {taskStateText()}
          </span>
        </div>

        <div className="flex items-center gap-2">
          <span
            className="tabular-nums hidden text-[11.5px] font-bold sm:inline"
            style={{ color: "var(--text-muted)" }}
          >
            {formatText(t.elapsed, { time: formatDuration(lastElapsedMs) })}
          </span>

          <button
            type="button"
            disabled={!canStart}
            onClick={() => void startDrawing()}
            title={serial.ready && !serial.hidActive ? t.pairFirstTip : undefined}
            className="ink-btn ink-btn-lime px-3.5 py-1.5 text-[12.5px]"
          >
            <Play className="h-3.5 w-3.5 fill-current" />
            <span>{t.startDrawing}</span>
          </button>

          <button
            type="button"
            disabled={!isActive}
            onClick={() => (isPaused ? void resumeDrawing() : void pauseDrawing())}
            className="ink-btn px-2.5 py-1.5 text-[12px]"
          >
            {isPaused ? <Play className="h-3.5 w-3.5" /> : <Pause className="h-3.5 w-3.5" />}
            <span>{isPaused ? t.resume : t.pause}</span>
          </button>

          <button
            type="button"
            disabled={!isActive}
            onClick={() => void stopDrawing()}
            className="ink-btn ink-btn-danger px-2.5 py-1.5 text-[12px]"
          >
            <Square className="h-3 w-3 fill-current" />
            <span>{t.stop}</span>
          </button>
        </div>
      </div>
    </footer>
  );
}
