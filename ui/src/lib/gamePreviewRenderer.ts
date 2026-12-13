import { REF_H, REF_W } from "./hudMath";
import type {
  FontAtlas,
  FontFamilyAtlas,
  FontSlot,
  FontWeightKind,
  PreviewRegionBox,
  PreviewSceneId,
  PreviewTextSpan,
} from "./types";

const FALLBACK_FONT_FAMILY =
  '"IBM Plex Sans Thai", "Noto Sans Thai", "Sarabun", system-ui, sans-serif';

export type ZoomMode = "fit" | "custom";

export interface CameraTransform {
  scale: number;
  offsetX: number;
  offsetY: number;
  drawW: number;
  drawH: number;
}

export function computeCameraTransform(
  viewportW: number,
  viewportH: number,
  zoomMode: ZoomMode,
  zoomPercent: number,
  panX: number,
  panY: number,
): CameraTransform {
  const fitScale = Math.min(viewportW / REF_W, viewportH / REF_H);
  const scale = zoomMode === "fit" ? fitScale : Math.max(0.25, zoomPercent / 100);
  const drawW = REF_W * scale;
  const drawH = REF_H * scale;

  if (zoomMode === "fit") {
    return {
      scale,
      offsetX: (viewportW - drawW) / 2,
      offsetY: (viewportH - drawH) / 2,
      drawW,
      drawH,
    };
  }

  const maxPanX = Math.max(0, (drawW - viewportW) / 2);
  const maxPanY = Math.max(0, (drawH - viewportH) / 2);
  const clampedX = Math.max(-maxPanX, Math.min(maxPanX, panX));
  const clampedY = Math.max(-maxPanY, Math.min(maxPanY, panY));

  return {
    scale,
    offsetX: (viewportW - drawW) / 2 + clampedX,
    offsetY: (viewportH - drawH) / 2 + clampedY,
    drawW,
    drawH,
  };
}

export function resolveWeightAtlas(
  family: FontFamilyAtlas | null | undefined,
  weight: FontWeightKind,
): FontAtlas | null {
  if (!family) return null;
  if (weight === "bold") return family.bold ?? family.regular;
  if (weight === "italic") return family.italic ?? family.regular;
  return family.regular;
}

function measureAtlasWidth(
  ctx: CanvasRenderingContext2D,
  atlas: FontAtlas | null,
  text: string,
  px: number,
  weight: FontWeightKind,
): number {
  if (!atlas || Object.keys(atlas.glyphs).length === 0) {
    ctx.save();
    const stylePrefix = weight === "bold" ? "700" : weight === "italic" ? "italic 500" : "500";
    ctx.font = `${stylePrefix} ${px}px ${FALLBACK_FONT_FAMILY}`;
    const w = ctx.measureText(text).width;
    ctx.restore();
    return w;
  }
  const scale = px / atlas.em;
  let total = 0;
  for (const ch of text) {
    const code = ch.codePointAt(0) ?? 32;
    const g = atlas.glyphs[code] ?? atlas.glyphs[32];
    total += (g ? g.advance : atlas.em * 0.42) * scale;
  }
  return total;
}

type SegmenterLike = { segment(input: string): Iterable<{ segment: string }> };

let cachedThaiSegmenter: SegmenterLike | null | undefined;

function getThaiSegmenter(): SegmenterLike | null {
  if (cachedThaiSegmenter !== undefined) return cachedThaiSegmenter;
  try {
    const IntlAny = Intl as unknown as {
      Segmenter?: new (
        locale: string,
        opts: { granularity: string },
      ) => SegmenterLike;
    };
    cachedThaiSegmenter = IntlAny.Segmenter
      ? new IntlAny.Segmenter("th", { granularity: "word" })
      : null;
  } catch {
    cachedThaiSegmenter = null;
  }
  return cachedThaiSegmenter;
}

function segmentWords(text: string): string[] {
  const seg = getThaiSegmenter();
  if (seg) {
    const out: string[] = [];
    for (const part of seg.segment(text)) {
      if (part.segment) out.push(part.segment);
    }
    return out;
  }
  return text.split(/(\s+)/).filter(Boolean);
}

interface PositionedSpan extends PreviewTextSpan {
  weight: FontWeightKind;
  fontSize: number;
  color: string;
}

function wrapParagraphSpans(
  ctx: CanvasRenderingContext2D,
  family: FontFamilyAtlas | null | undefined,
  spans: PreviewTextSpan[],
  maxWidth: number,
  defaultSize: number,
  defaultWeight: FontWeightKind,
  defaultColor: string,
  multiline: boolean,
): PositionedSpan[][] {
  const tokens: PositionedSpan[] = [];
  for (const sp of spans) {
    const weight = sp.weight ?? defaultWeight;
    const fontSize = sp.fontSize ?? defaultSize;
    const color = sp.color ?? defaultColor;
    if (!multiline) {
      tokens.push({ text: sp.text, weight, fontSize, color });
      continue;
    }
    for (const piece of segmentWords(sp.text)) {
      tokens.push({ text: piece, weight, fontSize, color });
    }
  }

  if (!multiline) {
    return [tokens];
  }

  const lines: PositionedSpan[][] = [];
  let curLine: PositionedSpan[] = [];
  let curWidth = 0;

  const pushToken = (tok: PositionedSpan) => {
    const last = curLine[curLine.length - 1];
    if (
      last &&
      last.color === tok.color &&
      last.weight === tok.weight &&
      last.fontSize === tok.fontSize
    ) {
      last.text += tok.text;
    } else {
      curLine.push({ ...tok });
    }
  };

  for (const tok of tokens) {
    const atlas = resolveWeightAtlas(family, tok.weight);
    const w = measureAtlasWidth(ctx, atlas, tok.text, tok.fontSize, tok.weight);
    if (curLine.length > 0 && curWidth + w > maxWidth && tok.text.trim() !== "") {
      lines.push(curLine);
      curLine = [];
      curWidth = 0;
      if (!tok.text.trim()) continue;
    }
    if (curLine.length === 0 && !tok.text.trim()) {
      continue;
    }
    pushToken(tok);
    curWidth += w;
  }

  if (curLine.length > 0) {
    lines.push(curLine);
  }
  return lines.length > 0 ? lines : [[]];
}

function drawSpanRun(
  ctx: CanvasRenderingContext2D,
  family: FontFamilyAtlas | null | undefined,
  line: PositionedSpan[],
  startX: number,
  baselineY: number,
  fitScale: number,
  stroke: boolean,
): void {
  let cursorX = startX;

  for (const seg of line) {
    const atlas = resolveWeightAtlas(family, seg.weight);
    const px = seg.fontSize;

    if (!atlas || Object.keys(atlas.glyphs).length === 0) {
      ctx.save();
      const stylePrefix =
        seg.weight === "bold" ? "700" : seg.weight === "italic" ? "italic 500" : "500";
      ctx.font = `${stylePrefix} ${px}px ${FALLBACK_FONT_FAMILY}`;
      ctx.textBaseline = "alphabetic";
      ctx.textAlign = "left";
      const segW = ctx.measureText(seg.text).width * fitScale;
      ctx.translate(cursorX, baselineY);
      ctx.scale(fitScale, 1);
      if (stroke) {
        ctx.lineWidth = Math.max(2, px * 0.1);
        ctx.strokeStyle = "rgba(0, 0, 0, 0.9)";
        ctx.lineJoin = "round";
        ctx.strokeText(seg.text, 0, 0);
      }
      ctx.fillStyle = seg.color;
      ctx.fillText(seg.text, 0, 0);
      ctx.restore();
      cursorX += segW;
      continue;
    }

    const scale = (px / atlas.em) * fitScale;
    for (const ch of seg.text) {
      const code = ch.codePointAt(0) ?? 32;
      const glyph = atlas.glyphs[code];
      if (!glyph) {
        cursorX += atlas.em * 0.42 * scale;
        continue;
      }
      if (glyph.contours.length > 0) {
        ctx.save();
        ctx.translate(cursorX, baselineY);
        ctx.scale(scale, scale);
        ctx.beginPath();
        for (const contour of glyph.contours) {
          if (contour.length < 2) continue;
          ctx.moveTo(contour[0][0], contour[0][1]);
          for (let i = 1; i < contour.length; i++) {
            ctx.lineTo(contour[i][0], contour[i][1]);
          }
          ctx.closePath();
        }
        if (stroke) {
          ctx.lineWidth = Math.max(130, atlas.em * 0.085);
          ctx.lineJoin = "round";
          ctx.strokeStyle = "rgba(0, 0, 0, 0.9)";
          ctx.stroke();
        }
        ctx.fillStyle = seg.color;
        ctx.fill("evenodd");
        ctx.restore();
      }
      cursorX += glyph.advance * scale;
    }
  }
}

export function drawProceduralSceneBackground(
  ctx: CanvasRenderingContext2D,
  sceneId: PreviewSceneId,
): void {
  if (sceneId === "book") {
    const outer = ctx.createLinearGradient(0, 0, 0, REF_H);
    outer.addColorStop(0, "#100f11");
    outer.addColorStop(1, "#08080a");
    ctx.fillStyle = outer;
    ctx.fillRect(0, 0, REF_W, REF_H);

    // Dark translucent book/letter modal frame
    ctx.fillStyle = "rgba(17, 16, 14, 0.96)";
    ctx.strokeStyle = "rgba(168, 131, 63, 0.42)";
    ctx.lineWidth = 2;
    ctx.fillRect(596, 135, 712, 740);
    ctx.strokeRect(596, 135, 712, 740);

    ctx.strokeStyle = "rgba(242, 239, 233, 0.14)";
    ctx.lineWidth = 1;
    ctx.beginPath();
    ctx.moveTo(630, 294);
    ctx.lineTo(1272, 294);
    ctx.stroke();
    return;
  }

  const grad = ctx.createLinearGradient(0, 0, REF_W, REF_H);
  grad.addColorStop(0, "#19181d");
  grad.addColorStop(0.55, "#111114");
  grad.addColorStop(1, "#0a0a0c");
  ctx.fillStyle = grad;
  ctx.fillRect(0, 0, REF_W, REF_H);

  if (sceneId === "dialog" || sceneId === "gameplay" || sceneId === "inline_names") {
    const glow = ctx.createRadialGradient(780, 380, 40, 780, 380, 780);
    glow.addColorStop(0, "rgba(182, 132, 62, 0.16)");
    glow.addColorStop(1, "rgba(10, 10, 12, 0)");
    ctx.fillStyle = glow;
    ctx.fillRect(0, 0, REF_W, REF_H);

    if (sceneId === "dialog" || sceneId === "inline_names") {
      ctx.fillStyle = "rgba(10, 10, 12, 0.72)";
      ctx.fillRect(0, 820, REF_W, 260);
      if (sceneId === "dialog") {
        ctx.fillStyle = "rgba(18, 16, 14, 0.78)";
        ctx.strokeStyle = "rgba(168, 131, 63, 0.35)";
        ctx.lineWidth = 1.5;
        ctx.beginPath();
        ctx.roundRect(1160, 625, 585, 195, 6);
        ctx.fill();
        ctx.stroke();
      }
    } else {
      // Minimap circle + Quest backdrop
      ctx.strokeStyle = "rgba(182, 144, 78, 0.45)";
      ctx.lineWidth = 2;
      ctx.beginPath();
      ctx.arc(1772, 135, 92, 0, Math.PI * 2);
      ctx.fillStyle = "rgba(14, 15, 18, 0.85)";
      ctx.fill();
      ctx.stroke();

      // Top-left health bar frame
      ctx.fillStyle = "rgba(18, 18, 22, 0.85)";
      ctx.strokeStyle = "rgba(182, 144, 78, 0.35)";
      ctx.fillRect(72, 54, 320, 42);
      ctx.strokeRect(72, 54, 320, 42);
      ctx.fillStyle = "rgba(166, 46, 42, 0.88)";
      ctx.fillRect(126, 68, 240, 12);
    }
    return;
  }

  if (sceneId === "bestiary") {
    ctx.fillStyle = "rgba(22, 20, 22, 0.92)";
    ctx.strokeStyle = "rgba(168, 131, 63, 0.28)";
    ctx.lineWidth = 1.5;
    ctx.fillRect(78, 218, 578, 232);
    ctx.strokeRect(78, 218, 578, 232);

    ctx.fillStyle = "rgba(26, 24, 24, 0.94)";
    ctx.fillRect(1260, 218, 588, 725);
    ctx.strokeRect(1260, 218, 588, 725);
    return;
  }

  if (sceneId === "inventory") {
    ctx.fillStyle = "rgba(20, 19, 22, 0.92)";
    ctx.strokeStyle = "rgba(168, 131, 63, 0.25)";
    ctx.lineWidth = 1.5;
    ctx.fillRect(108, 210, 610, 670);
    ctx.strokeRect(108, 210, 610, 670);

    // Left-side Tooltip box matching 1920x1080 capture
    ctx.fillStyle = "rgba(12, 12, 14, 0.96)";
    ctx.strokeStyle = "rgba(74, 144, 217, 0.55)";
    ctx.fillRect(440, 326, 464, 280);
    ctx.strokeRect(440, 326, 464, 280);
    return;
  }

  if (sceneId === "menu") {
    ctx.fillStyle = "rgba(14, 14, 16, 0.94)";
    ctx.strokeStyle = "rgba(168, 131, 63, 0.25)";
    ctx.lineWidth = 1.5;
    ctx.fillRect(160, 120, 346, 820);
    ctx.strokeRect(160, 120, 346, 820);

    ctx.fillRect(560, 160, 1180, 660);
    ctx.strokeRect(560, 160, 1180, 660);
  }
}

function renderSceneLayer(
  ctx: CanvasRenderingContext2D,
  sceneId: PreviewSceneId,
  regions: PreviewRegionBox[],
  family: FontFamilyAtlas | null | undefined,
  cleanImage: HTMLImageElement | null,
  families?: Partial<Record<FontSlot, FontFamilyAtlas | null>>,
): void {
  if (cleanImage && cleanImage.complete && cleanImage.naturalWidth > 0) {
    ctx.drawImage(cleanImage, 0, 0, REF_W, REF_H);
  } else {
    drawProceduralSceneBackground(ctx, sceneId);
  }

  for (const box of regions) {
    const boxFamily = families?.[box.fontSlot ?? "base"] ?? families?.base ?? family;
    if (box.backgroundPill) {
      ctx.save();
      ctx.fillStyle = "rgba(10, 10, 12, 0.52)";
      ctx.beginPath();
      ctx.roundRect(box.x, box.y, box.w, box.h, 8);
      ctx.fill();
      ctx.restore();
    }

    const wrappedLines: PositionedSpan[][] = [];
    for (const para of box.lines) {
      const subLines = wrapParagraphSpans(
        ctx,
        boxFamily,
        para,
        box.w - 8,
        box.fontSize,
        box.weight,
        box.color,
        box.multiline,
      );
      wrappedLines.push(...subLines);
    }

    let baselineY = box.y + box.fontSize * 0.96;
    for (const line of wrappedLines) {
      if (baselineY > box.y + box.h + box.fontSize) break;
      const lineFontSize = line[0]?.fontSize ?? box.fontSize;
      let lineWidth = 0;
      for (const seg of line) {
        const atlas = resolveWeightAtlas(boxFamily, seg.weight);
        lineWidth += measureAtlasWidth(ctx, atlas, seg.text, seg.fontSize, seg.weight);
      }

      const maxW = Math.max(40, box.w - 4);
      const fitScale = !box.multiline && lineWidth > maxW && lineWidth > 0 ? maxW / lineWidth : 1;
      const drawW = lineWidth * fitScale;

      let startX = box.x + 2;
      if (box.align === "center") {
        startX = box.x + (box.w - drawW) / 2;
      } else if (box.align === "right") {
        startX = box.x + box.w - drawW - 2;
      }

      drawSpanRun(ctx, boxFamily, line, startX, baselineY, fitScale, box.stroke);
      baselineY += lineFontSize + box.leading;
    }
  }
}

export interface PreviewRenderParams {
  sceneId: PreviewSceneId;
  regions: PreviewRegionBox[];
  familyA: FontFamilyAtlas | null | undefined;
  familiesA?: Partial<Record<FontSlot, FontFamilyAtlas | null>>;
  familyB?: FontFamilyAtlas | null;
  labelA?: string;
  labelB?: string;
  compareEnabled?: boolean;
  splitRatio?: number;
  cleanImage: HTMLImageElement | null;
  refImage?: HTMLImageElement | null;
  zoomMode: ZoomMode;
  zoomPercent: number;
  panX: number;
  panY: number;
  calibration?: {
    enabled: boolean;
    opacity: number;
    blendMode: "normal" | "difference";
    selectedRegionId: string | null;
  };
}

export function renderInGamePreview(
  canvas: HTMLCanvasElement,
  params: PreviewRenderParams,
): CameraTransform {
  const dpr = window.devicePixelRatio || 1;
  const rect = canvas.getBoundingClientRect();
  const vw = Math.max(320, Math.round(rect.width || canvas.clientWidth || 960));
  const vh = Math.max(240, Math.round(rect.height || canvas.clientHeight || 540));

  if (canvas.width !== Math.round(vw * dpr) || canvas.height !== Math.round(vh * dpr)) {
    canvas.width = Math.round(vw * dpr);
    canvas.height = Math.round(vh * dpr);
  }

  const ctx = canvas.getContext("2d");
  const cam = computeCameraTransform(
    vw,
    vh,
    params.zoomMode,
    params.zoomPercent,
    params.panX,
    params.panY,
  );
  if (!ctx) return cam;

  ctx.save();
  ctx.scale(dpr, dpr);
  ctx.fillStyle = "#09090b";
  ctx.fillRect(0, 0, vw, vh);

  const drawWorld = (
    fam: FontFamilyAtlas | null | undefined,
    fams?: Partial<Record<FontSlot, FontFamilyAtlas | null>>,
  ) => {
    ctx.save();
    ctx.translate(cam.offsetX, cam.offsetY);
    ctx.scale(cam.scale, cam.scale);
    renderSceneLayer(ctx, params.sceneId, params.regions, fam, params.cleanImage, fams);
    ctx.restore();
  };

  if (params.compareEnabled && params.familyB) {
    const splitX = Math.round(vw * Math.max(0.05, Math.min(0.95, params.splitRatio ?? 0.5)));

    ctx.save();
    ctx.beginPath();
    ctx.rect(0, 0, splitX, vh);
    ctx.clip();
    drawWorld(params.familyA, params.familiesA);
    ctx.restore();

    ctx.save();
    ctx.beginPath();
    ctx.rect(splitX, 0, vw - splitX, vh);
    ctx.clip();
    drawWorld(params.familyB);
    ctx.restore();

    // Split divider line & badges
    ctx.save();
    ctx.strokeStyle = "#d4a238";
    ctx.lineWidth = 2;
    ctx.beginPath();
    ctx.moveTo(splitX, 0);
    ctx.lineTo(splitX, vh);
    ctx.stroke();

    const drawSideBadge = (txt: string, x: number, alignRight: boolean) => {
      ctx.font = `600 12px ${FALLBACK_FONT_FAMILY}`;
      const bw = ctx.measureText(txt).width + 18;
      const bx = alignRight ? x - bw - 10 : x + 10;
      const by = 12;
      ctx.fillStyle = "rgba(18, 18, 20, 0.9)";
      ctx.strokeStyle = "rgba(212, 162, 56, 0.7)";
      ctx.lineWidth = 1;
      ctx.beginPath();
      ctx.roundRect(bx, by, bw, 24, 6);
      ctx.fill();
      ctx.stroke();
      ctx.fillStyle = "#f2efe9";
      ctx.textBaseline = "middle";
      ctx.textAlign = "left";
      ctx.fillText(txt, bx + 9, by + 12);
    };

    if (params.labelA) drawSideBadge(`A: ${params.labelA}`, splitX, true);
    if (params.labelB) drawSideBadge(`B: ${params.labelB}`, splitX, false);
    ctx.restore();
  } else {
    drawWorld(params.familyA, params.familiesA);
  }

  // Dev Calibration overlay (onion-skin ref image + region boxes)
  if (params.calibration?.enabled) {
    ctx.save();
    ctx.translate(cam.offsetX, cam.offsetY);
    ctx.scale(cam.scale, cam.scale);

    const ref = params.refImage;
    if (ref && ref.complete && ref.naturalWidth > 0 && params.calibration.opacity > 0) {
      ctx.save();
      ctx.globalAlpha = Math.max(0, Math.min(1, params.calibration.opacity));
      ctx.globalCompositeOperation =
        params.calibration.blendMode === "difference" ? "difference" : "source-over";
      ctx.drawImage(ref, 0, 0, REF_W, REF_H);
      ctx.restore();
    }

    for (const box of params.regions) {
      const sel = params.calibration.selectedRegionId === box.id;
      ctx.save();
      ctx.strokeStyle = sel ? "#d4a238" : "rgba(212, 162, 56, 0.45)";
      ctx.lineWidth = sel ? 2 / cam.scale : 1 / cam.scale;
      if (!sel) ctx.setLineDash([6 / cam.scale, 4 / cam.scale]);
      ctx.strokeRect(box.x, box.y, box.w, box.h);

      ctx.font = `600 ${Math.round(13 / Math.max(0.5, cam.scale))}px ${FALLBACK_FONT_FAMILY}`;
      const tag = `${box.id} (${Math.round(box.x)},${Math.round(box.y)} ${Math.round(box.w)}x${Math.round(box.h)})`;
      const tw = ctx.measureText(tag).width + 12 / cam.scale;
      const th = 20 / cam.scale;
      const ty = Math.max(2, box.y - th - 2);
      ctx.fillStyle = sel ? "rgba(212, 162, 56, 0.92)" : "rgba(18, 18, 20, 0.85)";
      ctx.fillRect(box.x, ty, tw, th);
      ctx.fillStyle = sel ? "#14110a" : "#f2efe9";
      ctx.textBaseline = "middle";
      ctx.fillText(tag, box.x + 6 / cam.scale, ty + th / 2);
      ctx.restore();
    }

    ctx.restore();
  }

  // Subtle watermark if procedural fallback background is active
  if (!params.cleanImage) {
    ctx.save();
    ctx.font = `500 12px ${FALLBACK_FONT_FAMILY}`;
    const note = "พื้นหลังจำลอง — รอภาพแคป 1920×1080 จากเกม";
    const nw = ctx.measureText(note).width + 16;
    ctx.fillStyle = "rgba(18, 18, 20, 0.78)";
    ctx.strokeStyle = "rgba(242, 239, 233, 0.14)";
    ctx.lineWidth = 1;
    ctx.beginPath();
    ctx.roundRect(12, 12, nw, 24, 6);
    ctx.fill();
    ctx.stroke();
    ctx.fillStyle = "#b5b0a6";
    ctx.textBaseline = "middle";
    ctx.fillText(note, 20, 24);
    ctx.restore();
  }

  ctx.restore();
  return cam;
}
