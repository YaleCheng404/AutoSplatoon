import { useCallback, useEffect, useRef, useState } from "react";
import {
  Columns2,
  Eraser,
  Eye,
  Grid3x3,
  Hand,
  Move,
  Pencil,
  Redo2,
  RotateCcw,
  Trash2,
  Undo2,
} from "lucide-react";
import { useWorkbenchStore, type TouchupTool, type ViewMode } from "../store/useWorkbenchStore";
import { CANVAS_HEIGHT, CANVAS_WIDTH } from "../lib/types";
import { formatText, getDict, resolveLanguage } from "../i18n";

export function CanvasWorkbench() {
  const {
    settings,
    loadedImage,
    transform,
    finalBitmap,
    processing,
    processError,
    viewMode,
    pixelGrid,
    touchupTool,
    editMap,
    undoStack,
    redoStack,
    drawingState,
    drawingProgress,
    setViewMode,
    setPixelGrid,
    setTouchupTool,
    setTransform,
    resetComposition,
    commitStroke,
    undoEdit,
    redoEdit,
    clearAllEdits,
  } = useWorkbenchStore();

  const lang = resolveLanguage(settings.language);
  const t = getDict(lang);
  const isDrawing = drawingState === "running" || drawingState === "paused";
  const [zoomPreset, setZoomPreset] = useState<"fit" | 1 | 2 | 3 | 4>("fit");

  // Render final 320x120 bitmap onto canvas
  const previewCanvasRef = useRef<HTMLCanvasElement>(null);
  const previewWrapRef = useRef<HTMLDivElement>(null);
  const strokeRef = useRef<Map<number, { idx: number; prev: 0 | 255 | null; next: 0 | 255 | null }> | null>(null);
  const lastPixelRef = useRef<{ x: number; y: number } | null>(null);

  useEffect(() => {
    const canvas = previewCanvasRef.current;
    if (!canvas || !finalBitmap) return;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;
    const imgData = ctx.createImageData(CANVAS_WIDTH, CANVAS_HEIGHT);
    const data = imgData.data;
    for (let i = 0; i < finalBitmap.length; i++) {
      const v = finalBitmap[i];
      const o = i * 4;
      data[o] = v;
      data[o + 1] = v;
      data[o + 2] = v;
      data[o + 3] = 255;
    }
    ctx.putImageData(imgData, 0, 0);
  }, [finalBitmap, viewMode]);

  // Paint single pixel directly onto canvas preview during drag for instant 0-latency feedback
  const paintPixel = useCallback(
    (x: number, y: number, tool: TouchupTool) => {
      if (x < 0 || x >= CANVAS_WIDTH || y < 0 || y >= CANVAS_HEIGHT) return;
      if (tool === "hand" || !finalBitmap) return;
      const value: 0 | 255 = tool === "pen" ? 0 : 255;
      const idx = y * CANVAS_WIDTH + x;
      const stroke = strokeRef.current;
      if (!stroke) return;

      const prevOverride = editMap.has(idx) ? editMap.get(idx)! : null;
      const currentPixel = stroke.has(idx) ? stroke.get(idx)!.next : finalBitmap[idx];
      if (currentPixel === value) return;

      if (!stroke.has(idx)) {
        stroke.set(idx, { idx, prev: prevOverride, next: value });
      } else {
        stroke.get(idx)!.next = value;
      }

      const canvas = previewCanvasRef.current;
      if (canvas) {
        const ctx = canvas.getContext("2d");
        if (ctx) {
          ctx.fillStyle = value === 0 ? "#000000" : "#FFFFFF";
          ctx.fillRect(x, y, 1, 1);
        }
      }
    },
    [editMap, finalBitmap],
  );

  // Bresenham line so fast drags never leave gaps
  const paintLine = useCallback(
    (x0: number, y0: number, x1: number, y1: number, tool: TouchupTool) => {
      let cx = x0;
      let cy = y0;
      const dx = Math.abs(x1 - x0);
      const dy = Math.abs(y1 - y0);
      const sx = x0 < x1 ? 1 : -1;
      const sy = y0 < y1 ? 1 : -1;
      let err = dx - dy;
      for (;;) {
        paintPixel(cx, cy, tool);
        if (cx === x1 && cy === y1) break;
        const e2 = 2 * err;
        if (e2 > -dy) {
          err -= dy;
          cx += sx;
        }
        if (e2 < dx) {
          err += dx;
          cy += sy;
        }
      }
    },
    [paintPixel],
  );

  const clientToPixel = (e: React.PointerEvent<HTMLCanvasElement>) => {
    const rect = e.currentTarget.getBoundingClientRect();
    const x = Math.floor(((e.clientX - rect.left) / rect.width) * CANVAS_WIDTH);
    const y = Math.floor(((e.clientY - rect.top) / rect.height) * CANVAS_HEIGHT);
    return {
      x: Math.max(0, Math.min(CANVAS_WIDTH - 1, x)),
      y: Math.max(0, Math.min(CANVAS_HEIGHT - 1, y)),
    };
  };

  const handlePreviewDown = (e: React.PointerEvent<HTMLCanvasElement>) => {
    if (isDrawing || touchupTool === "hand" || !finalBitmap) return;
    e.currentTarget.setPointerCapture(e.pointerId);
    strokeRef.current = new Map();
    const pt = clientToPixel(e);
    lastPixelRef.current = pt;
    paintPixel(pt.x, pt.y, touchupTool);
  };

  const handlePreviewMove = (e: React.PointerEvent<HTMLCanvasElement>) => {
    if (!strokeRef.current || isDrawing || touchupTool === "hand") return;
    const pt = clientToPixel(e);
    const prev = lastPixelRef.current ?? pt;
    paintLine(prev.x, prev.y, pt.x, pt.y, touchupTool);
    lastPixelRef.current = pt;
  };

  const handlePreviewUp = () => {
    if (!strokeRef.current) return;
    const changes = Array.from(strokeRef.current.values());
    strokeRef.current = null;
    lastPixelRef.current = null;
    if (changes.length > 0) commitStroke(changes);
  };

  // Composition pan & cursor-anchored wheel zoom
  const compRef = useRef<HTMLDivElement>(null);
  const compDragRef = useRef<{
    startX: number;
    startY: number;
    origOffsetX: number;
    origOffsetY: number;
    displayScale: number;
  } | null>(null);

  const getCompDisplayScale = () => {
    const el = compRef.current;
    if (!el) return 1;
    return el.getBoundingClientRect().width / CANVAS_WIDTH;
  };

  const handleCompDown = (e: React.PointerEvent<HTMLDivElement>) => {
    if (isDrawing || !loadedImage) return;
    e.currentTarget.setPointerCapture(e.pointerId);
    compDragRef.current = {
      startX: e.clientX,
      startY: e.clientY,
      origOffsetX: transform.offsetX,
      origOffsetY: transform.offsetY,
      displayScale: getCompDisplayScale(),
    };
  };

  const handleCompMove = (e: React.PointerEvent<HTMLDivElement>) => {
    const drag = compDragRef.current;
    if (!drag) return;
    const dx = (e.clientX - drag.startX) / drag.displayScale;
    const dy = (e.clientY - drag.startY) / drag.displayScale;
    setTransform({
      ...transform,
      offsetX: drag.origOffsetX + dx,
      offsetY: drag.origOffsetY + dy,
    });
  };

  const handleCompUp = () => {
    compDragRef.current = null;
  };

  const handleCompWheel = (e: React.WheelEvent<HTMLDivElement>) => {
    if (isDrawing || !loadedImage || !compRef.current) return;
    e.preventDefault();
    const rect = compRef.current.getBoundingClientRect();
    const displayScale = rect.width / CANVAS_WIDTH;
    const cx = (e.clientX - rect.left) / displayScale;
    const cy = (e.clientY - rect.top) / displayScale;
    const factor = e.deltaY < 0 ? 1.12 : 1 / 1.12;
    const nextScale = Math.max(0.01, Math.min(50, transform.scale * factor));
    const ratio = nextScale / transform.scale;
    setTransform({
      scale: nextScale,
      offsetX: cx - (cx - transform.offsetX) * ratio,
      offsetY: cy - (cy - transform.offsetY) * ratio,
    });
  };

  const renderPreviewFrame = (compact = false) => {
    const canvasStyle: React.CSSProperties =
      zoomPreset === "fit" || compact
        ? { width: "100%", height: "auto", maxHeight: compact ? "100%" : "68vh" }
        : { width: `${CANVAS_WIDTH * zoomPreset}px`, height: `${CANVAS_HEIGHT * zoomPreset}px` };

    return (
      <div
        ref={previewWrapRef}
        className="flex h-full w-full items-center justify-center overflow-auto p-3"
      >
        <div
          className="relative shrink-0 overflow-hidden rounded-lg border-2 bg-white"
          style={{
            borderColor: processing ? "var(--ink-purple)" : "var(--border-strong)",
            boxShadow: processing ? "0 0 0 3px var(--ink-lime), var(--shadow-sticker)" : "var(--shadow-sticker)",
            ...canvasStyle,
            aspectRatio: "320 / 120",
          }}
        >
          <canvas
            ref={previewCanvasRef}
            width={CANVAS_WIDTH}
            height={CANVAS_HEIGHT}
            onPointerDown={handlePreviewDown}
            onPointerMove={handlePreviewMove}
            onPointerUp={handlePreviewUp}
            onPointerCancel={handlePreviewUp}
            className="pixelated block h-full w-full touch-none"
            style={{
              cursor: isDrawing
                ? "wait"
                : touchupTool === "pen" || touchupTool === "eraser"
                  ? "crosshair"
                  : "default",
            }}
          />

          {/* Crisp CSS pixel grid overlay */}
          {pixelGrid && (
            <div
              className="pointer-events-none absolute inset-0"
              style={{
                backgroundImage:
                  "linear-gradient(to right, rgba(142,92,255,0.22) 1px, transparent 1px), linear-gradient(to bottom, rgba(142,92,255,0.22) 1px, transparent 1px)",
                backgroundSize: `${100 / CANVAS_WIDTH}% ${100 / CANVAS_HEIGHT}%`,
              }}
            />
          )}

          {/* Live drawing cursor & scanned region highlight */}
          {isDrawing && drawingProgress && (
            <>
              <div
                className="pointer-events-none absolute inset-x-0 top-0"
                style={{
                  height: `${(drawingProgress.row / CANVAS_HEIGHT) * 100}%`,
                  backgroundColor: "rgba(0, 229, 212, 0.14)",
                  borderBottom: "1.5px solid var(--ink-cyan)",
                }}
              />
              <div
                className="cursor-pulse pointer-events-none absolute h-3.5 w-3.5 -translate-x-1/2 -translate-y-1/2 rounded-full border-2"
                style={{
                  left: `${((drawingProgress.column + 0.5) / CANVAS_WIDTH) * 100}%`,
                  top: `${((drawingProgress.row + 0.5) / CANVAS_HEIGHT) * 100}%`,
                  borderColor: "#ffffff",
                  backgroundColor: "var(--ink-magenta)",
                  boxShadow: "0 0 0 2px var(--ink-lime), 0 0 12px var(--ink-magenta)",
                }}
              />
            </>
          )}
        </div>
      </div>
    );
  };

  const renderCompositionFrame = (compact = false) => {
    if (!loadedImage) return null;
    const leftPct = (transform.offsetX / CANVAS_WIDTH) * 100;
    const topPct = (transform.offsetY / CANVAS_HEIGHT) * 100;
    const widthPct = ((loadedImage.width * transform.scale) / CANVAS_WIDTH) * 100;
    const heightPct = ((loadedImage.height * transform.scale) / CANVAS_HEIGHT) * 100;

    return (
      <div className="flex h-full w-full flex-col items-center justify-center gap-2 p-3">
        <div
          ref={compRef}
          onPointerDown={handleCompDown}
          onPointerMove={handleCompMove}
          onPointerUp={handleCompUp}
          onPointerCancel={handleCompUp}
          onWheel={handleCompWheel}
          className="relative w-full overflow-hidden rounded-lg border-2 bg-white select-none touch-none"
          style={{
            maxWidth: compact ? "100%" : "920px",
            aspectRatio: "320 / 120",
            borderColor: "var(--ink-purple)",
            boxShadow: "var(--shadow-sticker-purple)",
            cursor: isDrawing ? "not-allowed" : "grab",
          }}
        >
          <img
            src={loadedImage.previewDataUrl}
            alt=""
            draggable={false}
            style={{
              position: "absolute",
              left: `${leftPct}%`,
              top: `${topPct}%`,
              width: `${widthPct}%`,
              height: `${heightPct}%`,
              maxWidth: "none",
              maxHeight: "none",
              pointerEvents: "none",
            }}
          />
          {/* Subtle rule-of-thirds guide */}
          <div
            className="pointer-events-none absolute inset-0"
            style={{
              border: "1px dashed rgba(107, 44, 245, 0.3)",
              backgroundImage:
                "linear-gradient(to right, rgba(107,44,245,0.12) 1px, transparent 1px), linear-gradient(to bottom, rgba(107,44,245,0.12) 1px, transparent 1px)",
              backgroundSize: "33.333% 33.333%",
            }}
          />
        </div>
        <div className="flex flex-wrap items-center justify-center gap-2 text-[11.5px]" style={{ color: "var(--text-muted)" }}>
          <span>{t.compositionHint}</span>
          <button
            type="button"
            disabled={isDrawing}
            onClick={resetComposition}
            className="ink-btn px-2 py-0.5 text-[11.5px]"
          >
            <RotateCcw className="h-3 w-3" />
            {t.resetComposition}
          </button>
        </div>
      </div>
    );
  };

  return (
    <div className="flex h-full min-h-0 flex-col">
      {/* Workbench toolbar */}
      <div
        className="flex flex-wrap items-center justify-between gap-2 border-b-2 px-3 py-2"
        style={{ borderColor: "var(--border)", backgroundColor: "var(--bg-surface)" }}
      >
        {/* View mode switcher */}
        <div
          className="flex items-center gap-1 rounded-xl border-2 p-0.5"
          style={{ borderColor: "var(--border)", backgroundColor: "var(--bg-input)" }}
        >
          {(
            [
              ["preview", Eye, t.tabPreview],
              ["composition", Move, t.tabComposition],
              ["split", Columns2, t.tabSplit],
            ] as Array<[ViewMode, typeof Eye, string]>
          ).map(([mode, Icon, label]) => {
            const active = viewMode === mode;
            return (
              <button
                key={mode}
                type="button"
                onClick={() => setViewMode(mode)}
                className="flex cursor-pointer items-center gap-1.5 rounded-lg px-2.5 py-1 text-[12px] font-bold transition-colors"
                style={{
                  backgroundColor: active ? "var(--ink-lime)" : "transparent",
                  color: active ? "#14131d" : "var(--text-secondary)",
                }}
              >
                <Icon className="h-3.5 w-3.5" />
                <span>{label}</span>
              </button>
            );
          })}
        </div>

        {/* Zoom + Grid + 1px Touch-up tools */}
        <div className="flex flex-wrap items-center gap-1.5">
          {viewMode !== "composition" && (
            <>
              <div
                className="flex items-center rounded-lg border-2 p-0.5 text-[11px] font-bold"
                style={{ borderColor: "var(--border)", backgroundColor: "var(--bg-input)" }}
              >
                {(["fit", 1, 2, 3, 4] as const).map((z) => (
                  <button
                    key={String(z)}
                    type="button"
                    onClick={() => setZoomPreset(z)}
                    className="cursor-pointer rounded px-1.5 py-0.5"
                    style={{
                      backgroundColor: zoomPreset === z ? "var(--ink-purple)" : "transparent",
                      color: zoomPreset === z ? "#fff" : "var(--text-secondary)",
                    }}
                  >
                    {z === "fit" ? t.zoomFit : `${z}×`}
                  </button>
                ))}
              </div>

              <button
                type="button"
                onClick={() => setPixelGrid(!pixelGrid)}
                className="ink-btn px-2 py-1 text-[11.5px]"
                style={
                  pixelGrid
                    ? { backgroundColor: "var(--ink-purple)", color: "#fff", borderColor: "var(--ink-lime)" }
                    : undefined
                }
                title={t.pixelGrid}
              >
                <Grid3x3 className="h-3.5 w-3.5" />
                <span className="hidden md:inline">{t.pixelGrid}</span>
              </button>

              <div className="mx-0.5 h-5 w-px" style={{ backgroundColor: "var(--border)" }} />

              <div
                className="flex items-center gap-0.5 rounded-lg border-2 p-0.5"
                style={{ borderColor: "var(--border)", backgroundColor: "var(--bg-input)" }}
                title={isDrawing ? t.touchupLocked : undefined}
              >
                {(
                  [
                    ["hand", Hand, t.toolHand],
                    ["pen", Pencil, t.toolPen],
                    ["eraser", Eraser, t.toolEraser],
                  ] as Array<[TouchupTool, typeof Hand, string]>
                ).map(([tool, Icon, label]) => {
                  const active = touchupTool === tool;
                  return (
                    <button
                      key={tool}
                      type="button"
                      disabled={isDrawing}
                      onClick={() => setTouchupTool(tool)}
                      title={label}
                      aria-label={label}
                      className="flex cursor-pointer items-center gap-1 rounded px-2 py-1 text-[11.5px] font-bold disabled:opacity-40"
                      style={{
                        backgroundColor: active ? "var(--ink-lime)" : "transparent",
                        color: active ? "#14131d" : "var(--text-secondary)",
                      }}
                    >
                      <Icon className="h-3.5 w-3.5" />
                    </button>
                  );
                })}
              </div>

              <button
                type="button"
                disabled={isDrawing || undoStack.length === 0}
                onClick={undoEdit}
                className="ink-btn p-1"
                title={t.undo}
                aria-label={t.undo}
              >
                <Undo2 className="h-3.5 w-3.5" />
              </button>
              <button
                type="button"
                disabled={isDrawing || redoStack.length === 0}
                onClick={redoEdit}
                className="ink-btn p-1"
                title={t.redo}
                aria-label={t.redo}
              >
                <Redo2 className="h-3.5 w-3.5" />
              </button>

              {editMap.size > 0 && (
                <button
                  type="button"
                  disabled={isDrawing}
                  onClick={clearAllEdits}
                  className="ink-btn px-2 py-1 text-[11px]"
                  style={{ borderColor: "var(--ink-magenta)", color: "var(--ink-magenta)" }}
                  title={t.clearEdits}
                >
                  <Trash2 className="h-3 w-3" />
                  <span>{formatText(t.editsBadge, { count: editMap.size })}</span>
                </button>
              )}
            </>
          )}
        </div>
      </div>

      {/* Error notice */}
      {processError && (
        <div
          className="px-3 py-1.5 text-[12px] font-semibold"
          style={{ backgroundColor: "var(--ink-magenta)", color: "#fff" }}
        >
          {formatText(t.stateError, { message: processError })}
        </div>
      )}

      {/* Main canvas stage */}
      <div className="relative min-h-0 flex-1 overflow-hidden">
        {viewMode === "preview" && renderPreviewFrame(false)}
        {viewMode === "composition" && renderCompositionFrame(false)}
        {viewMode === "split" && (
          <div className="grid h-full grid-cols-1 gap-1 p-2 lg:grid-cols-2">
            <div className="flex min-h-0 flex-col rounded-xl border-2" style={{ borderColor: "var(--border)", backgroundColor: "rgba(0,0,0,0.08)" }}>
              <div className="px-3 pt-2 text-[11px] font-extrabold uppercase tracking-wider" style={{ color: "var(--ink-purple)" }}>
                01 · {t.tabComposition}
              </div>
              <div className="min-h-0 flex-1">{renderCompositionFrame(true)}</div>
            </div>
            <div className="flex min-h-0 flex-col rounded-xl border-2" style={{ borderColor: "var(--border)", backgroundColor: "rgba(0,0,0,0.08)" }}>
              <div className="px-3 pt-2 text-[11px] font-extrabold uppercase tracking-wider" style={{ color: "var(--ink-cyan)" }}>
                02 · {t.tabPreview} ({t.canvasSize})
              </div>
              <div className="min-h-0 flex-1">{renderPreviewFrame(true)}</div>
            </div>
          </div>
        )}
      </div>
    </div>
  );
}
