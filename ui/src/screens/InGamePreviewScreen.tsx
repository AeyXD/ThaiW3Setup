import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  ArrowRight,
  Columns2,
  Copy,
  Crosshair,
  Maximize2,
  Minimize2,
  Minus,
  Plus,
  RotateCcw,
} from "lucide-react";
import {
  Banner,
  Button,
  Collapsible,
  ColorPicker,
  Panel,
  Select,
  Slider,
  Switch,
} from "../design/primitives";
import type { Tone } from "../design/primitives";
import { computeCameraTransform, renderInGamePreview, type ZoomMode } from "../lib/gamePreviewRenderer";
import {
  effectiveFontForSlot,
  FONT_SLOT_META,
  formatFontSummary,
  isFontMixActive,
  uniqueActiveFonts,
} from "../lib/fontMix";
import {
  applyCalibrationOverride,
  buildSceneRegions,
  PREVIEW_SCENE_LIST,
  serializeCalibrationJson,
  type NameModePreviewOverride,
} from "../lib/gamePreviewScenes";
import { REF_H, REF_W } from "../lib/hudMath";
import { isHudCustomized } from "../lib/optionsDiff";
import type {
  CalibrationBoxOverride,
  FontFamilyAtlas,
  FontSlot,
  FontsMeta,
  InstallOptions,
  NavTab,
  PreviewAssetsMeta,
  PreviewSceneId,
  SceneCalibrationOverrides,
} from "../lib/types";

interface Props {
  options: InstallOptions;
  fontsMeta: FontsMeta | null;
  fontFamilies: Record<string, FontFamilyAtlas>;
  previewAssets: PreviewAssetsMeta | null;
  busy?: boolean;
  ensureFontFamily: (fontKey: string) => Promise<FontFamilyAtlas | null>;
  onUpdateOptions: (patch: Partial<InstallOptions>) => void;
  onNavigateTab: (tab: NavTab) => void;
  onNotify: (message: string, tone?: Tone) => void;
}

interface PanDragState {
  startClientX: number;
  startClientY: number;
  origPanX: number;
  origPanY: number;
}

const ZOOM_STEPS = [50, 75, 100, 125, 150, 175, 200] as const;

export function InGamePreviewScreen({
  options,
  fontsMeta,
  fontFamilies,
  previewAssets,
  busy = false,
  ensureFontFamily,
  onUpdateOptions,
  onNavigateTab,
  onNotify,
}: Props) {
  const workspaceRef = useRef<HTMLDivElement>(null);
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const cleanImgRef = useRef<Record<string, HTMLImageElement | null>>({});
  const refImgRef = useRef<Record<string, HTMLImageElement | null>>({});

  const [sceneId, setSceneId] = useState<PreviewSceneId>("dialog");
  const [zoomMode, setZoomMode] = useState<ZoomMode>("fit");
  const [zoomPercent, setZoomPercent] = useState<number>(100);
  const [pan, setPan] = useState<{ x: number; y: number }>({ x: 0, y: 0 });
  const [panning, setPanning] = useState<PanDragState | null>(null);
  const [fullscreen, setFullscreen] = useState(false);

  const [compareEnabled, setCompareEnabled] = useState(false);
  const [compareFontB, setCompareFontB] = useState<string>(() =>
    options.font === "Prompt" ? "CSPraKas" : "Prompt",
  );
  const [splitRatio, setSplitRatio] = useState(0.5);
  const [draggingSplit, setDraggingSplit] = useState(false);

  const [nameModeOverride, setNameModeOverride] = useState<NameModePreviewOverride>("inherit");
  const [imgRevision, setImgRevision] = useState(0);

  // Dev calibration state (only accessible when previewAssets?.isDev is true)
  const [calibrationMode, setCalibrationMode] = useState(false);
  const [calOpacity, setCalOpacity] = useState(45);
  const [calBlend, setCalBlend] = useState<"normal" | "difference">("normal");
  const [calByScene, setCalByScene] = useState<Record<string, SceneCalibrationOverrides>>({});
  const [selectedCalBoxId, setSelectedCalBoxId] = useState<string>("");

  const sceneMeta = useMemo(
    () => PREVIEW_SCENE_LIST.find((s) => s.id === sceneId) ?? PREVIEW_SCENE_LIST[0],
    [sceneId],
  );

  const fonts = useMemo(
    () => fontsMeta?.fonts ?? [{ key: options.font, label: options.font }],
    [fontsMeta, options.font],
  );

  const fontLabelFor = useCallback(
    (key: string) => fonts.find((f) => f.key === key)?.label ?? key,
    [fonts],
  );

  useEffect(() => {
    if (compareEnabled) {
      void ensureFontFamily(compareFontB);
    }
  }, [compareEnabled, compareFontB, ensureFontFamily]);

  // Keep compareFontB distinct if user changes primary font to match B
  useEffect(() => {
    if (compareFontB === options.font && fonts.length > 1) {
      const alt = fonts.find((f) => f.key !== options.font);
      if (alt) setCompareFontB(alt.key);
    }
  }, [options.font, compareFontB, fonts]);

  // Load clean & ref HTMLImageElements for active scene
  const activeAsset = previewAssets?.scenes?.[sceneId];
  useEffect(() => {
    const cleanUrl = activeAsset?.cleanDataUrl ?? null;
    if (cleanUrl && !cleanImgRef.current[cleanUrl]) {
      const img = new Image();
      img.onload = () => setImgRevision((v) => v + 1);
      img.src = cleanUrl;
      cleanImgRef.current[cleanUrl] = img;
    }
    const refUrl = activeAsset?.refDataUrl ?? null;
    if (refUrl && !refImgRef.current[refUrl]) {
      const img = new Image();
      img.onload = () => setImgRevision((v) => v + 1);
      img.src = refUrl;
      refImgRef.current[refUrl] = img;
    }
  }, [activeAsset]);

  const sceneCalibration = calByScene[sceneId] ?? {};
  const regions = useMemo(
    () =>
      buildSceneRegions(sceneId, options, {
        calibration: sceneCalibration,
        nameModeOverride,
      }),
    [sceneId, options, sceneCalibration, nameModeOverride],
  );

  useEffect(() => {
    if (regions.length > 0 && !regions.some((r) => r.id === selectedCalBoxId)) {
      setSelectedCalBoxId(regions[0].id);
    }
  }, [regions, selectedCalBoxId]);

  const activeFontsKey = uniqueActiveFonts(options).join("|");
  useEffect(() => {
    for (const k of activeFontsKey.split("|")) {
      if (k) void ensureFontFamily(k);
    }
  }, [activeFontsKey, ensureFontFamily]);

  const familyA = fontFamilies[options.font] ?? null;
  const familiesA = useMemo<Record<FontSlot, FontFamilyAtlas | null>>(
    () => ({
      base: fontFamilies[effectiveFontForSlot(options, "base")] ?? null,
      dialog: fontFamilies[effectiveFontForSlot(options, "dialog")] ?? null,
      title: fontFamilies[effectiveFontForSlot(options, "title")] ?? null,
      book: fontFamilies[effectiveFontForSlot(options, "book")] ?? null,
    }),
    [fontFamilies, options],
  );
  const familyB = compareEnabled ? (fontFamilies[compareFontB] ?? null) : null;

  const cleanImg = activeAsset?.cleanDataUrl
    ? (cleanImgRef.current[activeAsset.cleanDataUrl] ?? null)
    : null;
  const refImg = activeAsset?.refDataUrl
    ? (refImgRef.current[activeAsset.refDataUrl] ?? null)
    : null;

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const draw = () => {
      renderInGamePreview(canvas, {
        sceneId,
        regions,
        familyA,
        familiesA,
        familyB,
        labelA: isFontMixActive(options)
          ? formatFontSummary(options, fontLabelFor)
          : fontLabelFor(options.font),
        labelB: fontLabelFor(compareFontB),
        compareEnabled,
        splitRatio,
        cleanImage: cleanImg,
        refImage: refImg,
        zoomMode,
        zoomPercent,
        panX: pan.x,
        panY: pan.y,
        calibration:
          previewAssets?.isDev && calibrationMode
            ? {
                enabled: true,
                opacity: calOpacity / 100,
                blendMode: calBlend,
                selectedRegionId: selectedCalBoxId || null,
              }
            : undefined,
      });
    };

    let raf = requestAnimationFrame(draw);
    const observer = new ResizeObserver(() => {
      cancelAnimationFrame(raf);
      raf = requestAnimationFrame(draw);
    });
    observer.observe(canvas);
    return () => {
      cancelAnimationFrame(raf);
      observer.disconnect();
    };
  }, [
    sceneId,
    regions,
    familyA,
    familiesA,
    familyB,
    options,
    compareFontB,
    compareEnabled,
    splitRatio,
    cleanImg,
    refImg,
    imgRevision,
    zoomMode,
    zoomPercent,
    pan.x,
    pan.y,
    previewAssets?.isDev,
    calibrationMode,
    calOpacity,
    calBlend,
    selectedCalBoxId,
    fontLabelFor,
  ]);

  const panToSceneFocus = useCallback(
    (targetZoom: number, meta = sceneMeta) => {
      const scale = targetZoom / 100;
      setPan({
        x: (REF_W / 2 - meta.defaultFocus.x) * scale,
        y: (REF_H / 2 - meta.defaultFocus.y) * scale,
      });
    },
    [sceneMeta],
  );

  const handleSelectScene = useCallback(
    (nextId: PreviewSceneId) => {
      setSceneId(nextId);
      const nextMeta = PREVIEW_SCENE_LIST.find((s) => s.id === nextId);
      if (nextMeta && zoomMode === "custom") {
        panToSceneFocus(zoomPercent, nextMeta);
      }
    },
    [zoomMode, zoomPercent, panToSceneFocus],
  );

  const handleToggleOneToOne = useCallback(() => {
    if (zoomMode === "fit") {
      setZoomMode("custom");
      setZoomPercent(100);
      panToSceneFocus(100);
    } else {
      setZoomMode("fit");
      setPan({ x: 0, y: 0 });
    }
  }, [zoomMode, panToSceneFocus]);

  const handleStepZoom = useCallback(
    (dir: -1 | 1) => {
      const cur = zoomMode === "fit" ? 75 : zoomPercent;
      const idx = ZOOM_STEPS.findIndex((z) => z >= cur);
      const baseIdx = idx === -1 ? ZOOM_STEPS.length - 1 : idx;
      const nextIdx = Math.max(0, Math.min(ZOOM_STEPS.length - 1, baseIdx + dir));
      const next = ZOOM_STEPS[nextIdx];
      setZoomMode("custom");
      setZoomPercent(next);
      if (zoomMode === "fit") {
        panToSceneFocus(next);
      }
    },
    [zoomMode, zoomPercent, panToSceneFocus],
  );

  // Keyboard shortcuts: 1-6 switch scenes, Esc exits fullscreen
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (
        e.target instanceof HTMLInputElement ||
        e.target instanceof HTMLSelectElement ||
        e.target instanceof HTMLTextAreaElement
      ) {
        return;
      }
      if (e.key === "Escape" && fullscreen) {
        setFullscreen(false);
        return;
      }
      const num = Number(e.key);
      if (num >= 1 && num <= PREVIEW_SCENE_LIST.length && !e.ctrlKey && !e.altKey && !e.metaKey) {
        const target = PREVIEW_SCENE_LIST[num - 1];
        if (target) {
          e.preventDefault();
          handleSelectScene(target.id);
        }
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [fullscreen, handleSelectScene]);

  const handleCanvasPointerDown = (e: React.PointerEvent<HTMLCanvasElement>) => {
    if (zoomMode === "fit") return;
    e.currentTarget.setPointerCapture(e.pointerId);
    setPanning({
      startClientX: e.clientX,
      startClientY: e.clientY,
      origPanX: pan.x,
      origPanY: pan.y,
    });
  };

  const handleCanvasPointerMove = (e: React.PointerEvent<HTMLCanvasElement>) => {
    if (!panning || !canvasRef.current) return;
    const rect = canvasRef.current.getBoundingClientRect();
    const cam = computeCameraTransform(
      Math.max(320, rect.width),
      Math.max(240, rect.height),
      zoomMode,
      zoomPercent,
      panning.origPanX + (e.clientX - panning.startClientX),
      panning.origPanY + (e.clientY - panning.startClientY),
    );
    const maxPanX = Math.max(0, (cam.drawW - rect.width) / 2);
    const maxPanY = Math.max(0, (cam.drawH - rect.height) / 2);
    setPan({
      x: Math.max(-maxPanX, Math.min(maxPanX, panning.origPanX + (e.clientX - panning.startClientX))),
      y: Math.max(-maxPanY, Math.min(maxPanY, panning.origPanY + (e.clientY - panning.startClientY))),
    });
  };

  const handleCanvasPointerUp = (e: React.PointerEvent<HTMLCanvasElement>) => {
    if (panning) {
      e.currentTarget.releasePointerCapture(e.pointerId);
      setPanning(null);
    }
  };

  const handleCanvasWheel = (e: React.WheelEvent<HTMLCanvasElement>) => {
    if (!e.ctrlKey && zoomMode === "fit") return;
    e.preventDefault();
    const delta = e.deltaY < 0 ? 15 : -15;
    const base = zoomMode === "fit" ? 75 : zoomPercent;
    const next = Math.max(50, Math.min(200, base + delta));
    setZoomMode("custom");
    setZoomPercent(next);
  };

  const updateSplitFromClientX = useCallback((clientX: number) => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const rect = canvas.getBoundingClientRect();
    const ratio = (clientX - rect.left) / Math.max(1, rect.width);
    setSplitRatio(Math.max(0.05, Math.min(0.95, ratio)));
  }, []);

  const selectedCalBox = useMemo(
    () => regions.find((r) => r.id === selectedCalBoxId) ?? regions[0] ?? null,
    [regions, selectedCalBoxId],
  );

  const patchCalBox = (patch: Partial<CalibrationBoxOverride>) => {
    if (!selectedCalBox) return;
    setCalByScene((prev) => {
      const curScene = prev[sceneId] ?? {};
      const curBox = curScene[selectedCalBox.id] ?? {};
      const merged = applyCalibrationOverride(selectedCalBox, { ...curBox, ...patch });
      return {
        ...prev,
        [sceneId]: {
          ...curScene,
          [selectedCalBox.id]: {
            x: merged.x,
            y: merged.y,
            w: merged.w,
            h: merged.h,
            fontSize: merged.fontSize,
            leading: merged.leading,
          },
        },
      };
    });
  };

  const handleCopyCalibrationJson = async () => {
    const text = serializeCalibrationJson(sceneId, regions, sceneCalibration);
    try {
      await navigator.clipboard.writeText(text);
      onNotify("คัดลอกพิกัด Calibration JSON แล้ว", "ok");
    } catch {
      onNotify("ไม่สามารถเข้าถึงคลิปบอร์ดได้", "warn");
    }
  };

  const hudCustomized = isHudCustomized(options);
  const styleEnabled = options.subtitle_style;
  const activeSlotFamilies = Object.values(familiesA).filter(Boolean) as FontFamilyAtlas[];
  const hasRealGlyphs =
    Boolean(familyA && Object.keys(familyA.regular.glyphs).length > 0) ||
    activeSlotFamilies.some((f) => Object.keys(f.regular.glyphs).length > 0);
  const hasBoldItalic = Boolean(familyA?.bold && familyA?.italic);
  const baseFontLabel = fontLabelFor(options.font);

  return (
    <div
      ref={workspaceRef}
      className={
        fullscreen
          ? "fixed inset-0 z-50 flex flex-col gap-3 overflow-y-auto bg-[var(--surface-canvas)] p-5"
          : "w-full space-y-3.5"
      }
    >
      {/* Top 6-Scene Switcher */}
      <div className="flex flex-wrap items-center justify-between gap-2.5">
        <div
          role="tablist"
          aria-label="เลือกฉากตัวอย่างในเกม"
          className="inline-flex flex-wrap gap-1 rounded-[var(--radius-panel)] border border-[var(--border-subtle)] bg-[var(--surface-sunken)] p-1"
        >
          {PREVIEW_SCENE_LIST.map((scene, idx) => {
            const active = scene.id === sceneId;
            return (
              <button
                key={scene.id}
                type="button"
                role="tab"
                aria-selected={active}
                onClick={() => handleSelectScene(scene.id)}
                className={`inline-flex items-center gap-1.5 rounded-[var(--radius-control)] px-3 py-1.5 text-helper transition-colors duration-[var(--motion-fast)] cursor-pointer ${
                  active
                    ? "bg-[var(--surface-elevated)] font-medium text-[var(--accent-primary)] [box-shadow:var(--highlight-top)]"
                    : "text-[var(--ink-secondary)] hover:bg-[var(--surface-panel)] hover:text-[var(--ink-primary)]"
                }`}
              >
                <span className="font-mono text-xs text-[var(--ink-muted)]">{idx + 1}</span>
                <span>{scene.label}</span>
              </button>
            );
          })}
        </div>
      </div>

      <div className="flex flex-col gap-4 min-[960px]:flex-row min-[960px]:items-start">
        {/* Left: 1:1 Viewport Canvas */}
        <Panel className="min-w-0 flex-1">
          {/* Viewport Toolbar */}
          <div className="mb-3 flex flex-wrap items-center justify-between gap-2">
            <div className="flex flex-wrap items-center gap-2">
              <div
                role="group"
                aria-label="โหมดขนาดการแสดงผล"
                className="inline-flex rounded-[var(--radius-control)] border border-[var(--border-subtle)] bg-[var(--surface-sunken)] p-0.5 text-xs"
              >
                <button
                  type="button"
                  onClick={() => {
                    setZoomMode("fit");
                    setPan({ x: 0, y: 0 });
                  }}
                  className={`rounded-[var(--radius-tag)] px-2.5 py-1.5 transition-colors cursor-pointer ${
                    zoomMode === "fit"
                      ? "bg-[var(--surface-elevated)] font-medium text-[var(--accent-primary)] [box-shadow:var(--highlight-top)]"
                      : "text-[var(--ink-secondary)] hover:text-[var(--ink-primary)]"
                  }`}
                >
                  พอดีจอ (Fit)
                </button>
                <button
                  type="button"
                  onClick={handleToggleOneToOne}
                  className={`rounded-[var(--radius-tag)] px-2.5 py-1.5 transition-colors cursor-pointer ${
                    zoomMode === "custom" && zoomPercent === 100
                      ? "bg-[var(--surface-elevated)] font-medium text-[var(--accent-primary)] [box-shadow:var(--highlight-top)]"
                      : "text-[var(--ink-secondary)] hover:text-[var(--ink-primary)]"
                  }`}
                >
                  1:1 (100%)
                </button>
              </div>

              <div className="inline-flex items-center gap-1 rounded-[var(--radius-control)] border border-[var(--border-subtle)] bg-[var(--surface-sunken)] px-1 py-0.5">
                <button
                  type="button"
                  aria-label="ซูมออก"
                  onClick={() => handleStepZoom(-1)}
                  className="inline-flex h-6 w-6 items-center justify-center rounded-[var(--radius-tag)] text-[var(--ink-secondary)] hover:bg-[var(--surface-elevated)] hover:text-[var(--ink-primary)] cursor-pointer"
                >
                  <Minus className="h-3.5 w-3.5" strokeWidth={1.5} />
                </button>
                <span className="min-w-[48px] text-center font-mono text-xs text-[var(--ink-primary)] tabular-nums">
                  {zoomMode === "fit" ? "Fit" : `${zoomPercent}%`}
                </span>
                <button
                  type="button"
                  aria-label="ซูมเข้า"
                  onClick={() => handleStepZoom(1)}
                  className="inline-flex h-6 w-6 items-center justify-center rounded-[var(--radius-tag)] text-[var(--ink-secondary)] hover:bg-[var(--surface-elevated)] hover:text-[var(--ink-primary)] cursor-pointer"
                >
                  <Plus className="h-3.5 w-3.5" strokeWidth={1.5} />
                </button>
              </div>
            </div>

            <div className="flex flex-wrap items-center gap-2">
              <Button
                size="sm"
                variant={compareEnabled ? "primary" : "secondary"}
                onClick={() => setCompareEnabled((v) => !v)}
              >
                <Columns2 className="h-4 w-4" strokeWidth={1.5} />
                เทียบฟอนต์ A/B
              </Button>

              {compareEnabled && (
                <div className="w-36">
                  <Select
                    aria-label="เลือกฟอนต์ B สำหรับเปรียบเทียบ"
                    value={compareFontB}
                    onChange={(e) => setCompareFontB(e.target.value)}
                  >
                    {fonts.map((f) => (
                      <option key={f.key} value={f.key}>
                        B: {f.label}
                      </option>
                    ))}
                  </Select>
                </div>
              )}

              {previewAssets?.isDev && (
                <Button
                  size="sm"
                  variant={calibrationMode ? "primary" : "secondary"}
                  onClick={() => setCalibrationMode((v) => !v)}
                  title="โหมดนักพัฒนาสำหรับเทียบพิกัดกับภาพอ้างอิงที่มี text จริง"
                >
                  <Crosshair className="h-4 w-4" strokeWidth={1.5} />
                  Calibration
                </Button>
              )}

              <Button
                size="sm"
                variant="secondary"
                onClick={() => setFullscreen((f) => !f)}
                aria-label={fullscreen ? "ย่อหน้าต่าง" : "ขยายเต็มจอ"}
                title={fullscreen ? "ย่อหน้าต่าง (Esc)" : "ขยายเต็มจอ"}
              >
                {fullscreen ? (
                  <Minimize2 className="h-4 w-4" strokeWidth={1.5} />
                ) : (
                  <Maximize2 className="h-4 w-4" strokeWidth={1.5} />
                )}
              </Button>
            </div>
          </div>

          {/* 16:9 Interactive Canvas Surface */}
          <div
            className="relative mx-auto w-full overflow-hidden rounded-[var(--radius-control)] border border-[var(--border-strong)] bg-[var(--surface-sunken)]"
            style={{
              maxWidth: fullscreen
                ? "calc((100vh - 170px) * 16 / 9)"
                : "calc((100vh - 240px) * 16 / 9)",
            }}
          >
            <canvas
              ref={canvasRef}
              tabIndex={0}
              aria-label={`ตัวอย่างฉาก ${sceneMeta.label} ความละเอียดอ้างอิง 1920x1080`}
              onPointerDown={handleCanvasPointerDown}
              onPointerMove={handleCanvasPointerMove}
              onPointerUp={handleCanvasPointerUp}
              onWheel={handleCanvasWheel}
              style={{
                cursor: zoomMode === "fit" ? "default" : panning ? "grabbing" : "grab",
              }}
              className="block w-full aspect-video touch-none select-none focus-visible:outline-2 focus-visible:outline-[var(--accent-primary)] focus-visible:outline-offset-[-2px]"
            />

            {compareEnabled && (
              <div
                role="slider"
                tabIndex={0}
                aria-label="แบ่งซ้ายขวาเทียบฟอนต์ A และ B"
                aria-valuemin={5}
                aria-valuemax={95}
                aria-valuenow={Math.round(splitRatio * 100)}
                style={{ left: `${splitRatio * 100}%` }}
                onPointerDown={(e) => {
                  e.stopPropagation();
                  e.currentTarget.setPointerCapture(e.pointerId);
                  setDraggingSplit(true);
                  updateSplitFromClientX(e.clientX);
                }}
                onPointerMove={(e) => {
                  if (!draggingSplit) return;
                  e.stopPropagation();
                  updateSplitFromClientX(e.clientX);
                }}
                onPointerUp={(e) => {
                  if (draggingSplit) {
                    e.stopPropagation();
                    e.currentTarget.releasePointerCapture(e.pointerId);
                    setDraggingSplit(false);
                  }
                }}
                onKeyDown={(e) => {
                  if (e.key === "ArrowLeft") {
                    e.preventDefault();
                    setSplitRatio((r) => Math.max(0.05, r - 0.03));
                  } else if (e.key === "ArrowRight") {
                    e.preventDefault();
                    setSplitRatio((r) => Math.min(0.95, r + 0.03));
                  }
                }}
                className="group absolute top-0 bottom-0 z-10 -translate-x-1/2 w-6 cursor-ew-resize flex items-center justify-center focus-visible:outline-none"
              >
                <span className="flex h-8 w-6 items-center justify-center rounded-full border border-[var(--accent-primary)] bg-[var(--surface-sunken)] text-xs font-semibold text-[var(--accent-primary)] [box-shadow:var(--highlight-top)] group-focus-visible:outline-2 group-focus-visible:outline-[var(--accent-primary)]">
                  ↔
                </span>
              </div>
            )}
          </div>

          {/* Caption & Hints */}
          <div className="mt-3 flex flex-wrap items-center justify-between gap-2 text-xs text-[var(--ink-secondary)]">
            <div className="min-w-0">
              <span className="font-medium text-[var(--ink-primary)]">{sceneMeta.label}</span>
              <span className="mx-1.5 text-[var(--ink-muted)]">·</span>
              <span>{sceneMeta.description}</span>
            </div>
            <div className="flex flex-wrap items-center gap-3 text-[var(--ink-muted)]">
              <span>
                {hasRealGlyphs
                  ? `เส้นฟอนต์จริงจากเกม (${hasBoldItalic ? "Regular / Bold / Italic" : "Regular"})`
                  : "ฟอนต์ระบบ (รันแอปจริงเพื่อใช้เส้นฟอนต์ SWF 1:1)"}
              </span>
              <span>·</span>
              <span>
                {cleanImg ? "ภาพพื้นหลังจริงจากเกม 1920×1080" : "พื้นหลังจำลอง (1920×1080)"}
              </span>
            </div>
          </div>
        </Panel>

        {/* Right: Live Customization Controls (hidden in fullscreen) */}
        {!fullscreen && (
          <div className="w-full shrink-0 space-y-3.5 min-[960px]:w-[296px] xl:w-[320px]">
            <Panel title="ปรับค่าจำลองสด ๆ" subtitle="ทุกค่าเชื่อมกับหน้าซับและฟอนต์ทันที">
              <div className="space-y-3.5">
                <Select
                  label={options.mix_fonts ? "ฟอนต์หลัก (UI ทั่วไป)" : "ฟอนต์ภาษาไทย"}
                  value={options.font}
                  disabled={busy}
                  onChange={(e) => onUpdateOptions({ font: e.target.value })}
                >
                  {fonts.map((f) => (
                    <option key={f.key} value={f.key}>
                      {f.label}
                    </option>
                  ))}
                </Select>

                <Switch
                  checked={options.mix_fonts}
                  disabled={busy}
                  onChange={(v) => onUpdateOptions({ mix_fonts: v })}
                  label="ผสมฟอนต์แยกส่วน"
                />

                <Collapsible open={options.mix_fonts}>
                  <div className="space-y-2.5 rounded-[var(--radius-control)] border border-[var(--border-subtle)] bg-[var(--surface-sunken)] p-2.5">
                    {FONT_SLOT_META.map((slot) => (
                      <Select
                        key={slot.slot}
                        label={slot.label}
                        value={options[slot.optionKey] ?? ""}
                        disabled={busy}
                        onChange={(e) => onUpdateOptions({ [slot.optionKey]: e.target.value })}
                      >
                        <option value="">ตามฟอนต์หลัก ({baseFontLabel})</option>
                        {fonts.map((f) => (
                          <option key={f.key} value={f.key}>
                            {f.label}
                          </option>
                        ))}
                      </Select>
                    ))}
                  </div>
                </Collapsible>

                <div className="border-t border-[var(--border-subtle)] pt-3">
                  <div className="mb-1.5 text-helper font-medium text-[var(--ink-secondary)]">
                    รูปแบบซับไตเติล
                  </div>
                  <div className="inline-flex w-full rounded-[var(--radius-control)] border border-[var(--border-subtle)] bg-[var(--surface-sunken)] p-1">
                    {(
                      [
                        ["double", "สองภาษา"],
                        ["thai", "ไทยอย่างเดียว"],
                      ] as const
                    ).map(([val, label]) => {
                      const active = options.mode === val;
                      return (
                        <button
                          key={val}
                          type="button"
                          disabled={busy}
                          onClick={() => onUpdateOptions({ mode: val })}
                          className={`flex-1 rounded-[var(--radius-tag)] px-2.5 py-1.5 text-helper transition-colors cursor-pointer disabled:opacity-50 ${
                            active
                              ? "bg-[var(--surface-elevated)] font-medium text-[var(--ink-primary)] [box-shadow:var(--highlight-top)]"
                              : "text-[var(--ink-secondary)] hover:text-[var(--ink-primary)]"
                          }`}
                        >
                          {label}
                        </button>
                      );
                    })}
                  </div>
                  <Collapsible open={options.mode === "double"}>
                    <div className="pt-2">
                      <Switch
                        checked={options.thai_first}
                        disabled={busy}
                        onChange={(v) => onUpdateOptions({ thai_first: v })}
                        label="ให้ภาษาไทยอยู่บรรทัดแรก"
                      />
                    </div>
                  </Collapsible>
                </div>

                <div className="border-t border-[var(--border-subtle)] pt-2.5">
                  <Switch
                    checked={options.subtitle_style}
                    disabled={busy}
                    onChange={(v) => onUpdateOptions({ subtitle_style: v })}
                    label="ปรับสี ขนาด และตำแหน่งซับ"
                  />
                </div>

                {styleEnabled ? (
                  <div className="space-y-3 border-t border-[var(--border-subtle)] pt-3">
                    <ColorPicker
                      label={options.mode === "double" ? "สีบรรทัดที่ 1" : "สีข้อความซับ"}
                      value={options.color1}
                      disabled={busy}
                      onChange={(c) => onUpdateOptions({ color1: c })}
                    />
                    <Slider
                      label={options.mode === "double" ? "ขนาดบรรทัดที่ 1" : "ขนาดข้อความซับ"}
                      min={16}
                      max={48}
                      unit=" px"
                      value={options.size1}
                      disabled={busy}
                      onChange={(v) => onUpdateOptions({ size1: v })}
                    />
                    {options.mode === "double" && (
                      <>
                        <ColorPicker
                          label="สีบรรทัดที่ 2"
                          value={options.color2}
                          disabled={busy}
                          onChange={(c) => onUpdateOptions({ color2: c })}
                        />
                        <Slider
                          label="ขนาดบรรทัดที่ 2"
                          min={16}
                          max={48}
                          unit=" px"
                          value={options.size2}
                          disabled={busy}
                          onChange={(v) => onUpdateOptions({ size2: v })}
                        />
                      </>
                    )}
                  </div>
                ) : (
                  <Banner tone="neutral" title="ขนาดและสีมาตรฐานของเกม">
                    กำลังแสดงขนาดและสีดั้งเดิมของเกมเมื่อปิดสวิตช์ปรับแต่ง script
                  </Banner>
                )}

                {sceneMeta.supportsSpeaker && styleEnabled && (
                  <div className="space-y-2 border-t border-[var(--border-subtle)] pt-3">
                    {sceneId === "dialog" || sceneId === "inline_names" ? (
                      <Switch
                        checked={options.show_speaker_dialog}
                        disabled={busy}
                        onChange={(v) => onUpdateOptions({ show_speaker_dialog: v })}
                        label="แสดงชื่อผู้พูดในฉากสนทนา"
                      />
                    ) : (
                      <Switch
                        checked={options.show_speaker_sub}
                        disabled={busy}
                        onChange={(v) => onUpdateOptions({ show_speaker_sub: v })}
                        label="แสดงชื่อผู้พูดระหว่างเล่น"
                      />
                    )}
                    <Switch
                      checked={options.speaker_colors}
                      disabled={busy}
                      onChange={(v) => onUpdateOptions({ speaker_colors: v })}
                      label="แยกสีชื่อผู้พูดตามตัวละคร"
                    />
                    <Collapsible open={options.speaker_colors}>
                      <div className="space-y-2 pt-1">
                        <ColorPicker
                          label="เกรอลท์"
                          value={options.speaker_color_geralt}
                          disabled={busy}
                          onChange={(c) => onUpdateOptions({ speaker_color_geralt: c })}
                        />
                        <ColorPicker
                          label="ซิริ"
                          value={options.speaker_color_ciri}
                          disabled={busy}
                          onChange={(c) => onUpdateOptions({ speaker_color_ciri: c })}
                        />
                      </div>
                    </Collapsible>
                  </div>
                )}

                {sceneMeta.supportsNames && (
                  <div className="space-y-2.5 border-t border-[var(--border-subtle)] pt-3">
                    <Switch
                      checked={options.inline_names}
                      disabled={busy}
                      onChange={(v) => onUpdateOptions({ inline_names: v })}
                      label="แปลชื่อในประโยคด้วย"
                    />
                    <Select
                      label="ตัวอย่างรูปแบบชื่อเฉพาะ"
                      value={nameModeOverride}
                      onChange={(e) =>
                        setNameModeOverride(e.target.value as NameModePreviewOverride)
                      }
                    >
                      <option value="inherit">ตามค่าที่ตั้งในชีต</option>
                      <option value="double">อังกฤษ (ไทย)</option>
                      <option value="thai">ไทยล้วน</option>
                      <option value="english">อังกฤษล้วน</option>
                    </Select>
                  </div>
                )}

                <div className="border-t border-[var(--border-subtle)] pt-3 flex items-center justify-between gap-2">
                  <div className="text-xs text-[var(--ink-secondary)]">
                    ตำแหน่ง HUD:{" "}
                    <span className="font-medium text-[var(--ink-primary)]">
                      {hudCustomized ? "ปรับแต่งแล้ว" : "ค่าเริ่มต้น"}
                    </span>
                  </div>
                  <Button
                    size="sm"
                    variant="secondary"
                    onClick={() => onNavigateTab("hud")}
                  >
                    ปรับตำแหน่ง HUD
                    <ArrowRight className="h-3.5 w-3.5" strokeWidth={1.5} />
                  </Button>
                </div>
              </div>
            </Panel>

            {/* Dev Calibration Panel */}
            {previewAssets?.isDev && calibrationMode && (
              <Panel
                title="Dev Calibration (1:1)"
                subtitle={
                  refImg
                    ? "กำลังซ้อนภาพอ้างอิงจาก devtools/preview_refs/"
                    : `ยังไม่มีภาพอ้างอิง ${sceneId}.png (ใช้ --ref เพื่อนำเข้า)`
                }
              >
                <div className="space-y-3">
                  <Slider
                    label="ความโปร่งแสงภาพอ้างอิง"
                    min={0}
                    max={100}
                    step={5}
                    unit="%"
                    value={calOpacity}
                    onChange={setCalOpacity}
                  />

                  <div className="inline-flex w-full rounded-[var(--radius-control)] border border-[var(--border-subtle)] bg-[var(--surface-sunken)] p-1 text-xs">
                    {(
                      [
                        ["normal", "ซ้อนโปร่งแสง"],
                        ["difference", "Difference"],
                      ] as const
                    ).map(([mode, label]) => (
                      <button
                        key={mode}
                        type="button"
                        onClick={() => setCalBlend(mode)}
                        className={`flex-1 rounded-[var(--radius-tag)] px-2 py-1.5 cursor-pointer ${
                          calBlend === mode
                            ? "bg-[var(--surface-elevated)] font-medium text-[var(--ink-primary)]"
                            : "text-[var(--ink-secondary)]"
                        }`}
                      >
                        {label}
                      </button>
                    ))}
                  </div>

                  {selectedCalBox && (
                    <>
                      <Select
                        label="กล่องข้อความ (Region)"
                        value={selectedCalBox.id}
                        onChange={(e) => setSelectedCalBoxId(e.target.value)}
                      >
                        {regions.map((r) => (
                          <option key={r.id} value={r.id}>
                            {r.label} ({r.id})
                          </option>
                        ))}
                      </Select>

                      <div className="grid grid-cols-2 gap-2 text-xs">
                        {(
                          [
                            ["x", "X", selectedCalBox.x],
                            ["y", "Y", selectedCalBox.y],
                            ["w", "กว้าง", selectedCalBox.w],
                            ["h", "สูง", selectedCalBox.h],
                            ["fontSize", "ขนาดฟอนต์", selectedCalBox.fontSize],
                            ["leading", "ระยะบรรทัด", selectedCalBox.leading],
                          ] as const
                        ).map(([field, label, val]) => (
                          <label key={field} className="block">
                            <span className="mb-1 block text-[var(--ink-secondary)]">{label}</span>
                            <input
                              type="number"
                              value={Math.round(val)}
                              onChange={(e) =>
                                patchCalBox({ [field]: Number(e.target.value) || 0 })
                              }
                              className="h-8 w-full rounded-[var(--radius-tag)] border border-[var(--border-subtle)] bg-[var(--surface-elevated)] px-2 font-mono text-xs text-[var(--ink-primary)]"
                            />
                          </label>
                        ))}
                      </div>

                      <div className="flex items-center gap-2 pt-1">
                        <Button
                          size="sm"
                          variant="ghost"
                          onClick={() =>
                            setCalByScene((prev) => {
                              const next = { ...prev };
                              delete next[sceneId];
                              return next;
                            })
                          }
                        >
                          <RotateCcw className="h-3.5 w-3.5" strokeWidth={1.5} />
                          รีเซ็ตฉากนี้
                        </Button>
                        <Button
                          size="sm"
                          variant="secondary"
                          className="flex-1"
                          onClick={() => void handleCopyCalibrationJson()}
                        >
                          <Copy className="h-3.5 w-3.5" strokeWidth={1.5} />
                          คัดลอกพิกัด JSON
                        </Button>
                      </div>
                    </>
                  )}
                </div>
              </Panel>
            )}
          </div>
        )}
      </div>
    </div>
  );
}
