# AutoSplatoon — DESIGN.md

> **Build Brief**  
> Direction: **A · 掌机陶瓷（Nintendo Ceramic × Splatoon Turf Kinetic）**  
> Dials: `视觉冒险度 VARIANCE 10` · `动效强度 MOTION 5–6` · `信息密度 DENSITY 6`  
> Donors: `figma` · `wise` · `clickhouse`

---

## 1. Visual Theme & Atmosphere

AutoSplatoon pairs a calm, matte-ceramic hardware shell with unapologetic Splatoon turf-war energy. Rather than wrapping every control in heavy comic outlines and five competing neon hues, 90% of the chrome stays whisper-quiet ceramic white (light) or volcanic obsidian (dark) so the `320 × 120` 1-bit monochrome plaza post always stands as the hero proof. Adventurous character comes from **kinetic asymmetry**, **chamfered geometric badges**, **single Acid-Lime turf ink**, **surgical Turf-Magenta counter-accents**, and crisp, spring-tuned tactile physics.

- **Functional Contract**:
  - Within 3 seconds: recognize the `320 × 120` monochrome canvas (or the empty-state dropzone and samples) and the live ESP32/S3 connection state.
  - Offline flow: import or pick a sample → compose/crop → pick among 5 conversion presets and sliders → 1 px touch-up (pen, eraser, grid, zoom, undo/redo) → export PNG.
  - Hardware flow: select COM port → flash firmware → connect → pair via Switch Pro Controller manual modal → tune interval/start row/col → draw with live `(row, col)` progress, pause/resume/stop.
- **Anti-Goals**: No heavy `2px` black comic sticker borders, no 5-neon rainbow gradients, no crooked tilted cards, no purple-blue AI glows, no `font-style: italic`, no `border-left` accent stripes, no `transition: all`, and no pure `#000000` backgrounds.

---

## 2. Color Palette & Roles (90 / 8 / 2 Budget)

| Role | Light Mode | Dark Mode | Usage |
| --- | --- | --- | --- |
| **App Surface (90%)** | `#f5f6f3` | `#111318` | Frameless window background |
| **Elevated Ceramic** | `#ffffff` | `#191c24` | Header, inspector, cards, bezel, modals |
| **Subtle Surface** | `#eef1eb` | `#14171e` | Sub-headers, toolbars, modal headers |
| **Recessed Well** | `#e6eae2` | `#0d0f14` | Segmented tracks, inputs, slider tracks |
| **Primary Ink** | `#14181f` | `rgba(255, 255, 255, 0.90)` | Headings, primary copy (dark contrast ≥ 7:1 AAA) |
| **Secondary Ink** | `#4a5260` | `rgba(255, 255, 255, 0.66)` | Labels, descriptions, inactive toolbar items |
| **Muted Ink** | `#687180` | `rgba(255, 255, 255, 0.52)` | Coordinate captions, helper text |
| **Hairline Border** | `rgba(20, 24, 31, 0.10)` | `rgba(255, 255, 255, 0.10)` | Structural panel dividers & subtle rings |
| **Acid Lime (8%)** | `#bdf200` | `#ccff00` | Primary CTAs, active presets/tools, progress fill, selection |
| **Acid Lime Ink** | `#131a00` | `#131a00` | Text on Acid Lime (> 13:1 contrast) |
| **Turf Magenta (2%)** | `#ff286f` | `#ff3d7f` | Counter-ink badge, live scanner crosshair, Stop/Danger, errors |
| **Status OK** | `#16a34a` | `#4ade80` | HID-active hardware LED pip |
| **Status Warning** | `#d97706` | `#fbbf24` | Connecting / waiting-for-pairing LED pip |

---

## 3. Typography Rules

- **Primary UI Stack (Zero CDN)**: `"Source Han Sans CN", -apple-system, BlinkMacSystemFont, "PingFang SC", "Hiragino Sans GB", "Microsoft YaHei", sans-serif` (Chinese UI uses bundled local variable font fallback + OS stack).
- **Mono / Numeric Stack**: `ui-monospace, "SF Mono", "Cascadia Mono", "Consolas", monospace` with `font-variant-numeric: tabular-nums` on every coordinate, percentage, duration, slider value, port readout, and pixel count.
- **Weight Discipline**: Chinese copy uses `400` (body), `500` (controls/labels), `600` (headings/emphasis). Oversized numeric display readouts (`20px–22px` progress percentage) and short Latin wordmarks may use `700`.
- **Type Scale**:
  - Welcome Hero H1: `clamp(1.85rem, 3vw, 2.5rem)`, line-height `1.2`, `text-wrap: balance`.
  - Section / Modal Title: `16px–18px`, weight `600`, line-height `1.3`.
  - UI Control / Label: `12.5px–13.5px`, weight `500–600`.
  - Body / Guidance: `13px–14px`, line-height `1.55–1.65`.
  - Micro Ruler / Coordinate HUD: `11px–11.5px` monospace, `tabular-nums`.
- **Hard Rules**: Zero italics (`font-style: italic` forbidden); zero negative letter-spacing on CJK; Pangu spacing between Chinese and Latin/numbers; full-width Chinese punctuation.

---

## 4. Component Stylings

- **DNA Injected**:
  - `figma`: Colorless gallery-wall chrome, pill (`9999px`) & circular (`50%`) tool controls, `2px dashed` focus outlines echoing canvas handles.
  - `wise`: High-contrast Acid-Lime primary pill CTA with deep ink text (`#131a00`), tactile hover/active scale micro-physics, and crisp `0 0 0 1px` ring shadows.
  - `clickhouse`: Deep volcanic obsidian dark surfaces (`#111318` / `#191c24`) and oversized `20–22px` tabular monospace live progress readout.
- **Craft Density Checklist (≥ 7 Signature Details)**:
  1. Subtle `< 4%` ceramic micro-dot stage background + clipped Splatoon ink corner silhouette.
  2. Diagonal Splatoon turf accent motif on the welcome dropzone and featured sample tag.
  3. Custom `::selection` (Acid Lime background + `#131a00` ink).
  4. `2px dashed` Acid-Lime focus rings honoring `figma` editor handles.
  5. Chamfered geometric badge (`clip-path`) for key turf markers (zero tilted sticker gimmicks).
  6. Precision pixel ruler ticks (`0 · 80 · 160 · 240 · 320`) on the `320 × 120` ceramic bezel.
  7. Multi-layer ceramic elevation shadows tinted to surface luminance, plus slim custom scrollbars.
- **Controls**:
  - Primary CTA: Acid-Lime pill, `scale(0.97)` active press, crisp focus ring.
  - Secondary Pill: Ceramic surface with `1px` ring border, soft hover elevation.
  - Destructive / Stop: Turf-Magenta pill (`#ff286f` / `#ff3d7f`).
  - Range Slider & Toggle Switch: Tactile recessed track + Acid-Lime thumb/checked state.
  - Popovers: Anchored to trigger origin (`transform-origin: top right` / `top left`), `160ms ease-out` from `scale(0.95) opacity: 0`.
  - Modals: Center entrance (`200ms ease-out`), Esc to close, focus restoration, dimmed backdrop blur.

---

## 5. Layout Principles

- **Frameless Integrated Titlebar (`52px`)**: Unified window drag strip (`data-tauri-drag-region`) + brand + Import split pill + Export PNG + clickable ESP32 live status pill + Quick Guide + Preferences popover (Theme / Language / Reduce Motion) + Inspector toggle + frameless window controls (`Minimize`, `Maximize/Restore`, `Close`).
- **Empty State (Welcome Stage)**: Full-canvas asymmetric 12-column hero (7-col editorial copy + 5-col ceramic dropzone) over an asymmetric 12-column dense Bento sample grid (6-col featured `Squid Party` + 6-col stacked `Ink Party` & `Controller Lines`, zero voids). Right inspector and idle task strip stay collapsed so the stage breathes.
- **Loaded State (Workbench)**:
  - Central canvas stage with `44px` sub-toolbar (Preview / Compose / Split, zoom presets `Fit / 1× / 2× / 3× / 4× / 6× / 8×`, Pixel Grid, Hand / Pen / Eraser, Undo / Redo).
  - Default **vertical-stack Split View** tailored for the ultra-wide `8:3` (`320 × 120`) aspect ratio, with optional toggle to horizontal side-by-side.
  - Right Inspector (`324px` desktop, slide-over `< 1024px`) split into **2 clean tabs**: `图像调校` (Image) and `硬件绘图` (Hardware) with isolated scrolling (`min-h-0`, `overscroll-behavior: contain`).
  - Compact single-row **Task Strip (`54px`)** visible once an image is loaded or hardware is connected/active.

---

## 6. Depth & Elevation

- Light mode relies on crisp `1px` rings plus soft multi-layer ceramic shadows (`rgba(20, 24, 31, 0.04–0.12)`).
- Dark mode relies on stepped obsidian surface luminance (`#0d0f14 < #111318 < #14171e < #191c24`) plus `1px` inner-bright hairlines (`rgba(255, 255, 255, 0.09)`), with soft black ambient drop shadows only for floating popovers, bezels, and modals.

---

## 7. Do's and Don'ts

- **Do**: Keep `320 × 120` 1-bit pixel art unblurred (`image-rendering: pixelated`), expose real-time `(x, y)` coordinates, support right-click quick erase & Spacebar drag-pan, keep all numeric readouts `tabular-nums`, and honor `prefers-reduced-motion` plus the in-app Reduce Motion switch.
- **Don't**: Never add `transition: all`, UI `ease-in`, `scale(0)` entrances, `font-style: italic`, left-edge vertical color bars on cards/tabs, layout-property animations (`width/height/top/left/margin/padding`), multi-color rainbow progress bars, or hardcoded unspaced CJK+Latin copy.

---

## 8. Responsive Behavior

- `>= 1024px` (`lg`): Full desktop studio with docked `324px` dual-tab inspector, asymmetric 12-col Welcome Stage, and single-row Task Strip.
- `< 1024px`: Inspector collapses into a focus-safe slide-over drawer; Welcome Stage stacks cleanly into a single balanced column; toolbar and Task Strip wrap cleanly with zero horizontal scrollbar.
- Hover transforms are strictly gated behind `@media (hover: hover) and (pointer: fine)`.

---

## 9. Agent Prompt Guide

When extending AutoSplatoon UI:
1. Reuse CSS custom properties from `src/styles/index.css` — never hardcode unrelated hex colors.
2. Pair every new UI string in both `src/i18n/zh-CN.ts` (with Pangu spacing) and `src/i18n/en.ts`.
3. Keep all transitions GPU-friendly (`transform`, `opacity`, `background-color`, `border-color`, `color`, `box-shadow`), capped at `<= 280ms`, using `--ease-out` or `--ease-spring`.
4. Verify both light and dark themes plus `zh-CN` and `en` in real browser screenshots at `1200 × 780` and narrow viewports.
