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
  Rows2,
  Trash2,
  Undo2,
} from "lucide-react";
import { useWorkbenchStore, type TouchupTool, type ViewMode } from "../store/useWorkbenchStore";
import { CANVAS_HEIGHT, CANVAS_WIDTH } from "../lib/types";
import { formatText, getDict, resolveLanguage } from "../i18n";

const ZOOM_PRESETS = ["fit", 1, 2, 3, 4, 6, 8] as const;
type ZoomPreset = (typeof ZOOM_PRESETS)[number];

export function CanvasWorkbench() {
  const {
    settings,
    loadedImage,
    transform,
    options,
    finalBitmap,
    planSummary,
    processing,
    processError,
    viewMode,
    splitOrientation,
    pixelGrid,
    touchupTool,
    editMap,
    undoStack,
    redoStack,
    drawingState,
    drawingProgress,
    setViewMode,
    setSplitOrientation,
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
  const [zoomPreset, setZoomPreset] = useState<ZoomPreset>("fit");
  const [hoverPx, setHoverPx] = useState<{ x: number; y: number; value: number } | null>(null);
  const [spaceDown, setSpaceDown] = useState(false);
  const [isPanning, setIsPanning] = useState(false);

  const previewCanvasRef = useRef<HTMLCanvasElement>(null);
  const previewScrollRef = useRef<HTMLDivElement>(null);
  const strokeRef = useRef<Map<number, { idx: number; prev: 0 | 255 | null; next: 0 | 255 | null }> | null>(null);
  const strokeToolRef = useRef<TouchupTool>("pen");
  const lastPixelRef = useRef<{ x: number; y: number } | null>(null);
  const panRef = useRef<{ startX: number; startY: number; scrollLeft: number; scrollTop: number } | null>(null);

  // Track temporary Spacebar pan mode
  useEffect(() => {
    const isTypingTarget = (el: EventTarget | null) => {
      const node = el as HTMLElement | null;
      return Boolean(
        node &&
          (node.tagName === "INPUT" ||
            node.tagName === "TEXTAREA" ||
            node.tagName === "SELECT" ||
            node.isContentEditable),
      );
    };
    const onDown = (e: KeyboardEvent) => {
      if (e.code === "Space" && !e.repeat && !isTypingTarget(e.target)) {
        e.preventDefault();
        setSpaceDown(true);
      }
    };
    const onUp = (e: KeyboardEvent) => {
      if (e.code === "Space") setSpaceDown(false);
    };
    const onBlur = () => setSpaceDown(false);
    window.addEventListener("keydown", onDown);
    window.addEventListener("keyup", onUp);
    window.addEventListener("blur", onBlur);
    return () => {
      window.removeEventListener("keydown", onDown);
      window.removeEventListener("keyup", onUp);
      window.removeEventListener("blur", onBlur);
    };
  }, []);

  // Render final 320x120 bitmap onto canvas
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
  }, [finalBitmap, viewMode, splitOrientation]);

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
      setHoverPx({ x, y, value });
    },
    [editMap, finalBitmap],
  );

  // Bresenham continuous stroke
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

  const activeModeTool: TouchupTool = spaceDown ? "hand" : touchupTool;

  const handlePreviewDown = (e: React.PointerEvent<HTMLCanvasElement>) => {
    if (!finalBitmap) return;
    const isRightErase = e.button === 2 && !isDrawing;
    const isMiddlePan = e.button === 1;

    if (isMiddlePan || (!isRightErase && (activeModeTool === "hand" || isDrawing))) {
      const scroller = previewScrollRef.current;
      if (!scroller) return;
      e.preventDefault();
      e.currentTarget.setPointerCapture(e.pointerId);
      setIsPanning(true);
      panRef.current = {
        startX: e.clientX,
        startY: e.clientY,
        scrollLeft: scroller.scrollLeft,
        scrollTop: scroller.scrollTop,
      };
      return;
    }

    if (isDrawing) return;
    const tool: TouchupTool = isRightErase ? "eraser" : activeModeTool;
    if (tool === "hand") return;

    e.preventDefault();
    e.currentTarget.setPointerCapture(e.pointerId);
    strokeToolRef.current = tool;
    strokeRef.current = new Map();
    const pt = clientToPixel(e);
    lastPixelRef.current = pt;
    paintPixel(pt.x, pt.y, tool);
  };

  const handlePreviewMove = (e: React.PointerEvent<HTMLCanvasElement>) => {
    if (panRef.current && previewScrollRef.current) {
      previewScrollRef.current.scrollLeft = panRef.current.scrollLeft - (e.clientX - panRef.current.startX);
      previewScrollRef.current.scrollTop = panRef.current.scrollTop - (e.clientY - panRef.current.startY);
      return;
    }

    const pt = clientToPixel(e);
    if (finalBitmap && !strokeRef.current) {
      setHoverPx({ x: pt.x, y: pt.y, value: finalBitmap[pt.y * CANVAS_WIDTH + pt.x] });
    }

    if (!strokeRef.current || isDrawing) return;
    const prev = lastPixelRef.current ?? pt;
    paintLine(prev.x, prev.y, pt.x, pt.y, strokeToolRef.current);
    lastPixelRef.current = pt;
  };

  const handlePreviewUp = () => {
    if (panRef.current) {
      panRef.current = null;
      setIsPanning(false);
    }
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

  const presetLabel = () => {
    switch (options.preset) {
      case "inkXDog":
        return t.presetInkXDog;
      case "threshold":
        return t.presetThreshold;
      case "atkinson":
        return t.presetAtkinson;
      case "halftone":
        return t.presetHalftone;
      default:
        return t.presetLineArt;
    }
  };

  const renderPreviewFrame = (compact = false) => {
    const isFixedZoom = zoomPreset !== "fit" && !compact;
    const canvasSizing: React.CSSProperties = isFixedZoom
      ? { width: `${CANVAS_WIDTH * zoomPreset}px`, height: `${CANVAS_HEIGHT * zoomPreset}px` }
      : { width: "100%", maxWidth: compact ? (splitOrientation === "vertical" ? "590px" : "100%") : "820px" };

    const canvasCursor = isPanning
      ? "grabbing"
      : activeModeTool === "hand" || isDrawing
        ? "grab"
        : "crosshair";

    return (
      <div
        ref={previewScrollRef}
        className={`scroll-isolate flex h-full w-full flex-col items-center justify-center overflow-auto ${
          compact ? "px-2 py-1" : "px-4 py-3 sm:px-6"
        }`}
      >
        <div
          className={`shrink-0 ${compact ? "w-full" : "ceramic-bezel p-3.5 sm:p-4"}`}
          style={compact ? { maxWidth: splitOrientation === "vertical" ? "590px" : "100%" } : canvasSizing}
        >
          {!compact && (
            <div className="mb-2.5 flex flex-wrap items-center justify-between gap-2 font-mono-num text-[11px]" style={{ color: "var(--text-muted)" }}>
              <div className="flex items-center gap-2">
                <span
                  className="chamfer-badge px-2 py-0.5 font-sans text-[10.5px] font-semibold"
                  style={{ backgroundColor: "var(--bg-well)", color: "var(--text-primary)" }}
                >
                  {presetLabel()}
                </span>
                <span>{t.canvasSize}</span>
              </div>
              <div className="flex items-center gap-3">
                <span>{planSummary ? `${t.blackPixels} ${planSummary.blackPixels.toLocaleString()}` : "—"}</span>
                <span className="hidden sm:inline" style={{ opacity: 0.6 }}>
                  0 · 80 · 160 · 240 · 320
                </span>
              </div>
            </div>
          )}

          <div
            className="relative overflow-hidden rounded-xl bg-white"
            style={{
              aspectRatio: "320 / 120",
              border: processing ? "1.5px solid var(--lime-line)" : "1px solid var(--border-strong)",
              boxShadow: processing ? "0 0 0 3px var(--turf-stripe)" : "none",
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
              onPointerLeave={() => {
                if (!strokeRef.current) setHoverPx(null);
              }}
              onContextMenu={(e) => e.preventDefault()}
              className="pixelated block h-full w-full touch-none"
              style={{ cursor: canvasCursor }}
            />

            {/* Crisp CSS pixel grid overlay */}
            {pixelGrid && (
              <div
                className="pointer-events-none absolute inset-0"
                style={{
                  backgroundImage:
                    "linear-gradient(to right, var(--grid-line) 1px, transparent 1px), linear-gradient(to bottom, var(--grid-line) 1px, transparent 1px)",
                  backgroundSize: `${100 / CANVAS_WIDTH}% ${100 / CANVAS_HEIGHT}%`,
                }}
              />
            )}

            {/* Live drawing scan progress + Turf-Magenta crosshair */}
            {isDrawing && drawingProgress && (
              <>
                <div
                  className="pointer-events-none absolute inset-x-0 top-0"
                  style={{
                    height: `${(drawingProgress.row / CANVAS_HEIGHT) * 100}%`,
                    backgroundColor: "var(--turf-stripe)",
                    borderBottom: "1.5px solid var(--lime-line)",
                  }}
                />
                <div
                  className="scanner-pulse pointer-events-none absolute h-4 w-4 rounded-full border-2"
                  style={{
                    left: `${((drawingProgress.column + 0.5) / CANVAS_WIDTH) * 100}%`,
                    top: `${((drawingProgress.row + 0.5) / CANVAS_HEIGHT) * 100}%`,
                    borderColor: "#ffffff",
                    backgroundColor: "var(--magenta)",
                    boxShadow: "0 0 0 2px var(--lime), 0 0 12px var(--magenta)",
                  }}
                />
              </>
            )}
          </div>
        </div>

        {/* Live Pixel Coordinate HUD */}
        {!compact && (
          <div className="mt-3 flex w-full max-w-[820px] flex-wrap items-center justify-between gap-2 font-mono-num text-[11px]" style={{ color: "var(--text-muted)" }}>
            <div
              className="inline-flex items-center gap-2 rounded-full border px-3 py-1"
              style={{
                backgroundColor: "var(--bg-surface)",
                borderColor: "var(--border)",
                color: "var(--text-primary)",
              }}
            >
              {hoverPx ? (
                <>
                  <span
                    className="h-2.5 w-2.5 rounded-sm border"
                    style={{
                      backgroundColor: hoverPx.value === 0 ? "#14181f" : "#ffffff",
                      borderColor: "var(--border-strong)",
                    }}
                  />
                  <span>
                    ({String(hoverPx.x).padStart(3, " ")}, {String(hoverPx.y).padStart(3, " ")}) ·{" "}
                    {hoverPx.value === 0 ? t.pixelBlack : t.pixelWhite}
                  </span>
                </>
              ) : (
                <span style={{ color: "var(--text-muted)" }}>
                  (  —,   —) · {t.canvasSize}
                </span>
              )}
            </div>
            <span className="font-sans text-[11.5px]">{t.canvasShortcutsHint}</span>
          </div>
        )}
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
      <div
        className={`flex h-full w-full flex-col items-center justify-center gap-2.5 ${
          compact ? "px-2 py-1" : "px-4 py-3 sm:px-6"
        }`}
      >
        <div
          className={compact ? "w-full" : "ceramic-bezel w-full max-w-[820px] p-3.5 sm:p-4"}
          style={compact ? { maxWidth: splitOrientation === "vertical" ? "590px" : "100%" } : undefined}
        >
          <div
            ref={compRef}
            onPointerDown={handleCompDown}
            onPointerMove={handleCompMove}
            onPointerUp={handleCompUp}
            onPointerCancel={handleCompUp}
            onWheel={handleCompWheel}
            className="relative w-full select-none overflow-hidden rounded-xl bg-white touch-none"
            style={{
              aspectRatio: "320 / 120",
              border: "1px solid var(--border-strong)",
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
            <div
              className="pointer-events-none absolute inset-0"
              style={{
                backgroundImage:
                  "linear-gradient(to right, rgba(126,163,0,0.22) 1px, transparent 1px), linear-gradient(to bottom, rgba(126,163,0,0.22) 1px, transparent 1px)",
                backgroundSize: "33.333% 33.333%",
              }}
            />
          </div>
        </div>

        {!compact && (
          <div className="flex flex-wrap items-center justify-center gap-3 text-[12px]" style={{ color: "var(--text-muted)" }}>
            <span>{t.compositionHint}</span>
            <span className="font-mono-num">
              {formatText(t.zoomReadout, { scale: transform.scale.toFixed(2) })}
            </span>
            <button
              type="button"
              disabled={isDrawing}
              onClick={resetComposition}
              className="ceramic-btn px-3 py-1 text-[11.5px]"
            >
              <RotateCcw className="h-3 w-3" />
              <span>{t.resetComposition}</span>
            </button>
          </div>
        )}
      </div>
    );
  };

  return (
    <div className="flex h-full min-h-0 flex-col">
      {/* Sub-toolbar */}
      <div
        className="flex min-h-[44px] shrink-0 flex-wrap items-center justify-between gap-2 border-b px-3 py-1.5 sm:px-4"
        style={{ borderColor: "var(--border)", backgroundColor: "var(--bg-subtle)" }}
      >
        <div className="flex items-center gap-2">
          {/* View mode segmented ceramic pill */}
          <div
            className="flex items-center gap-0.5 rounded-full border p-0.5"
            style={{ borderColor: "var(--border)", backgroundColor: "var(--bg-well)" }}
          >
            {(
              [
                ["preview", Eye, t.tabPreview],
                ["composition", Move, t.tabComposition],
                ["split", Rows2, t.tabSplit],
              ] as Array<[ViewMode, typeof Eye, string]>
            ).map(([mode, Icon, label]) => {
              const active = viewMode === mode;
              return (
                <button
                  key={mode}
                  type="button"
                  onClick={() => setViewMode(mode)}
                  className="flex cursor-pointer items-center gap-1.5 rounded-full px-3 py-1 text-[12px] font-medium transition-colors"
                  style={{
                    backgroundColor: active ? "var(--bg-surface)" : "transparent",
                    color: active ? "var(--text-primary)" : "var(--text-secondary)",
                    boxShadow: active ? "var(--shadow-ceramic-sm)" : "none",
                    fontWeight: active ? 600 : 500,
                  }}
                >
                  <Icon className="h-3.5 w-3.5" />
                  <span>{label}</span>
                </button>
              );
            })}
          </div>

          {viewMode === "split" && (
            <button
              type="button"
              onClick={() =>
                setSplitOrientation(splitOrientation === "vertical" ? "horizontal" : "vertical")
              }
              className="ceramic-btn px-2.5 py-1 text-[11.5px]"
              title={splitOrientation === "vertical" ? t.splitHorizontal : t.splitVertical}
            >
              {splitOrientation === "vertical" ? (
                <Rows2 className="h-3.5 w-3.5" />
              ) : (
                <Columns2 className="h-3.5 w-3.5" />
              )}
              <span className="hidden sm:inline">
                {splitOrientation === "vertical" ? t.splitVertical : t.splitHorizontal}
              </span>
            </button>
          )}
        </div>

        {/* Zoom + Grid + Touch-up tools */}
        <div className="flex flex-wrap items-center gap-1.5">
          {viewMode === "preview" && (
            <div
              className="hidden items-center rounded-full border p-0.5 font-mono-num text-[11px] sm:flex"
              style={{ borderColor: "var(--border)", backgroundColor: "var(--bg-well)" }}
            >
              {ZOOM_PRESETS.map((z) => {
                const active = zoomPreset === z;
                return (
                  <button
                    key={String(z)}
                    type="button"
                    onClick={() => setZoomPreset(z)}
                    className="cursor-pointer rounded-full px-2 py-0.5 font-medium transition-colors"
                    style={{
                      backgroundColor: active ? "var(--bg-surface)" : "transparent",
                      color: active ? "var(--text-primary)" : "var(--text-secondary)",
                      boxShadow: active ? "var(--shadow-ceramic-sm)" : "none",
                    }}
                  >
                    {z === "fit" ? t.zoomFit : `${z}×`}
                  </button>
                );
              })}
            </div>
          )}

          {viewMode !== "composition" && (
            <>
              <button
                type="button"
                onClick={() => setPixelGrid(!pixelGrid)}
                className="ceramic-btn px-2.5 py-1 text-[11.5px]"
                style={
                  pixelGrid
                    ? {
                        backgroundColor: "var(--text-primary)",
                        color: "var(--bg-surface)",
                        borderColor: "var(--text-primary)",
                      }
                    : undefined
                }
                title={`${t.pixelGrid} (G)`}
                aria-pressed={pixelGrid}
              >
                <Grid3x3 className="h-3.5 w-3.5" />
                <span className="hidden md:inline">{t.pixelGrid}</span>
              </button>

              <div
                className="flex items-center gap-0.5 rounded-full border p-0.5"
                style={{ borderColor: "var(--border)", backgroundColor: "var(--bg-well)" }}
                title={isDrawing ? t.touchupLocked : undefined}
              >
                {(
                  [
                    ["hand", Hand, t.toolHand],
                    ["pen", Pencil, t.toolPen],
                    ["eraser", Eraser, t.toolEraser],
                  ] as Array<[TouchupTool, typeof Hand, string]>
                ).map(([tool, Icon, label]) => {
                  const active = activeModeTool === tool;
                  return (
                    <button
                      key={tool}
                      type="button"
                      disabled={isDrawing}
                      onClick={() => setTouchupTool(tool)}
                      title={label}
                      aria-label={label}
                      aria-pressed={active}
                      className="flex h-6 w-7 cursor-pointer items-center justify-center rounded-full transition-colors disabled:opacity-40"
                      style={{
                        backgroundColor: active ? "var(--lime)" : "transparent",
                        color: active ? "var(--lime-ink)" : "var(--text-secondary)",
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
                className="ceramic-btn h-7 w-7 p-0"
                title={t.undo}
                aria-label={t.undo}
              >
                <Undo2 className="h-3.5 w-3.5" />
              </button>
              <button
                type="button"
                disabled={isDrawing || redoStack.length === 0}
                onClick={redoEdit}
                className="ceramic-btn h-7 w-7 p-0"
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
                  className="ceramic-btn px-2.5 py-1 text-[11.5px]"
                  style={{
                    backgroundColor: "var(--magenta-soft)",
                    borderColor: "var(--magenta)",
                    color: "var(--magenta-ink)",
                  }}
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

      {/* Error banner */}
      {processError && (
        <div
          className="px-4 py-1.5 text-[12px] font-medium"
          style={{ backgroundColor: "var(--magenta)", color: "#ffffff" }}
        >
          {formatText(t.stateError, { message: processError })}
        </div>
      )}

      {/* Stage Area */}
      <div className="relative min-h-0 flex-1 overflow-hidden">
        {viewMode === "preview" && renderPreviewFrame(false)}
        {viewMode === "composition" && renderCompositionFrame(false)}
        {viewMode === "split" && (
          <div
            className={`scroll-isolate mx-auto grid h-full w-full max-w-[960px] gap-2.5 overflow-y-auto p-3 sm:p-4 ${
              splitOrientation === "vertical"
                ? "grid-cols-1 content-center"
                : "grid-cols-1 items-center lg:grid-cols-2"
            }`}
          >
            <div className="ceramic-card flex min-h-0 flex-col p-2.5">
              <div className="mb-1 flex items-center justify-between gap-2 px-1">
                <div className="flex items-center gap-2 text-[11.5px] font-semibold" style={{ color: "var(--text-primary)" }}>
                  <span
                    className="font-mono-num rounded px-1.5 py-0.5 text-[10.5px]"
                    style={{ backgroundColor: "var(--bg-well)", color: "var(--text-secondary)" }}
                  >
                    01
                  </span>
                  <span>{t.tabComposition}</span>
                  <span className="hidden font-normal sm:inline" style={{ color: "var(--text-muted)" }}>
                    {t.compositionHint}
                  </span>
                </div>
                <button
                  type="button"
                  disabled={isDrawing}
                  onClick={resetComposition}
                  className="ceramic-btn px-2.5 py-0.5 text-[11px]"
                >
                  <RotateCcw className="h-3 w-3" />
                  <span>{t.resetComposition}</span>
                </button>
              </div>
              <div className="min-h-0 flex-1">{renderCompositionFrame(true)}</div>
            </div>

            <div className="ceramic-card flex min-h-0 flex-col p-2.5">
              <div className="mb-1 flex items-center justify-between gap-2 px-1">
                <div className="flex items-center gap-2 text-[11.5px] font-semibold" style={{ color: "var(--text-primary)" }}>
                  <span
                    className="font-mono-num rounded px-1.5 py-0.5 text-[10.5px]"
                    style={{ backgroundColor: "var(--lime)", color: "var(--lime-ink)" }}
                  >
                    02
                  </span>
                  <span>{t.tabPreview}</span>
                  <span className="font-mono-num font-normal" style={{ color: "var(--text-muted)" }}>
                    {t.canvasSize}
                  </span>
                </div>
                <span className="font-mono-num text-[11px]" style={{ color: "var(--text-muted)" }}>
                  {presetLabel()}
                  {planSummary ? ` · ${planSummary.blackPixels.toLocaleString()}` : ""}
                </span>
              </div>
              <div className="min-h-0 flex-1">{renderPreviewFrame(true)}</div>
            </div>
          </div>
        )}
      </div>
    </div>
  );
}
