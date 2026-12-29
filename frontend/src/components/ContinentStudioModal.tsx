import React, { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import {
  ContinentRule,
  TERRAIN_ZONES,
  TerrainZoneId,
} from '../types';
import {
  Brush,
  Compass,
  Droplets,
  Eraser,
  Layers,
  Maximize2,
  Mountain,
  Minimize2,
  RotateCcw,
  Save,
  Sparkles,
  Trash2,
  Waves,
  X,
  ZoomIn,
  ZoomOut,
} from 'lucide-react';

const DESIGN_RES = 96;
const CANVAS_PX = 768;

interface ContinentStudioModalProps {
  continent: ContinentRule;
  busy: boolean;
  onClose: (updated: ContinentRule) => void;
  onSave: (updated: ContinentRule, dive3d: boolean) => Promise<void>;
}

type StudioTool = 'land' | 'ocean' | 'river' | 'zone';

function uint8ToBase64(arr: Uint8Array): string {
  let bin = '';
  for (let i = 0; i < arr.length; i++) {
    bin += String.fromCharCode(arr[i]);
  }
  return btoa(bin);
}

function base64ToUint8(b64: string | null | undefined, expectedLen: number): Uint8Array | null {
  if (!b64) return null;
  try {
    const bin = atob(b64);
    const out = new Uint8Array(expectedLen);
    const n = Math.min(bin.length, expectedLen);
    for (let i = 0; i < n; i++) {
      out[i] = bin.charCodeAt(i);
    }
    return out;
  } catch {
    return null;
  }
}

function hexToRgb(hex: string): [number, number, number] {
  const clean = hex.replace('#', '');
  if (clean.length === 6) {
    const r = parseInt(clean.slice(0, 2), 16);
    const g = parseInt(clean.slice(2, 4), 16);
    const b = parseInt(clean.slice(4, 6), 16);
    if (!Number.isNaN(r) && !Number.isNaN(g) && !Number.isNaN(b)) {
      return [r, g, b];
    }
  }
  return [90, 170, 110];
}

function makeOrganicSeed(seedStr: string): { mask: Uint8Array; zones: Uint8Array } {
  const len = DESIGN_RES * DESIGN_RES;
  const mask = new Uint8Array(len);
  const zones = new Uint8Array(len);

  let h = 2166136261;
  for (let i = 0; i < seedStr.length; i++) {
    h ^= seedStr.charCodeAt(i);
    h = Math.imul(h, 16777619);
  }
  const p1 = ((h >>> 0) % 628) / 100;
  const p2 = (((h >>> 8) & 255) / 255) * Math.PI * 2;

  for (let gy = 0; gy < DESIGN_RES; gy++) {
    const ny = ((gy + 0.5) / DESIGN_RES) * 2 - 1;
    for (let gx = 0; gx < DESIGN_RES; gx++) {
      const nx = ((gx + 0.5) / DESIGN_RES) * 2 - 1;
      const dist = Math.hypot(nx, ny);
      const ang = Math.atan2(ny, nx);
      const radiusLimit =
        0.72 +
        0.13 * Math.sin(ang * 3 + p1) +
        0.07 * Math.cos(ang * 5 - p2) +
        0.04 * Math.sin(ang * 7 + p1 * 1.7);

      const dNorm = dist / Math.max(0.25, radiusLimit);
      let val = 0;
      if (dNorm < 1.0) {
        const t = Math.max(0, Math.min(1, (1.0 - dNorm) / 0.28));
        const smooth = t * t * (3 - 2 * t);
        val = Math.round(smooth * 255);
      }
      mask[gy * DESIGN_RES + gx] = val;
    }
  }

  return { mask, zones };
}

function makeArchipelagoSeed(seedStr: string): { mask: Uint8Array; zones: Uint8Array } {
  const len = DESIGN_RES * DESIGN_RES;
  const mask = new Uint8Array(len);
  const zones = new Uint8Array(len);

  let h = 1315423911;
  for (let i = 0; i < seedStr.length; i++) {
    h ^= seedStr.charCodeAt(i);
    h = Math.imul(h, 16777619);
  }

  const islands = [
    { cx: -0.24, cy: -0.18, r: 0.36 },
    { cx: 0.26, cy: -0.1, r: 0.31 },
    { cx: 0.02, cy: 0.26, r: 0.34 },
    { cx: -0.38, cy: 0.28, r: 0.2 },
    { cx: 0.34, cy: 0.34, r: 0.22 },
  ];
  const phase = ((h >>> 0) % 628) / 100;

  for (let gy = 0; gy < DESIGN_RES; gy++) {
    const ny = ((gy + 0.5) / DESIGN_RES) * 2 - 1;
    for (let gx = 0; gx < DESIGN_RES; gx++) {
      const nx = ((gx + 0.5) / DESIGN_RES) * 2 - 1;
      let best = 0;
      for (let k = 0; k < islands.length; k++) {
        const isl = islands[k];
        const dx = nx - isl.cx;
        const dy = ny - isl.cy;
        const ang = Math.atan2(dy, dx);
        const modR = isl.r * (0.88 + 0.16 * Math.sin(ang * 4 + phase + k));
        const dist = Math.hypot(dx, dy);
        if (dist < modR) {
          const t = Math.max(0, Math.min(1, (modR - dist) / (modR * 0.35)));
          const v = t * t * (3 - 2 * t);
          if (v > best) best = v;
        }
      }
      mask[gy * DESIGN_RES + gx] = Math.round(best * 255);
    }
  }

  return { mask, zones };
}

export const ContinentStudioModal: React.FC<ContinentStudioModalProps> = ({
  continent,
  busy,
  onClose,
  onSave,
}) => {
  const initialBuffers = useMemo(() => {
    const len = DESIGN_RES * DESIGN_RES;
    if ((continent.design_res ?? 0) === DESIGN_RES && continent.mask_b64) {
      const m = base64ToUint8(continent.mask_b64, len);
      const z = base64ToUint8(continent.zones_b64, len) ?? new Uint8Array(len);
      const r = base64ToUint8(continent.rivers_b64, len) ?? new Uint8Array(len);
      if (m) return { mask: m, zones: z, rivers: r };
    }
    const seeded = makeOrganicSeed(continent.id + continent.name);
    return { ...seeded, rivers: new Uint8Array(len) };
  }, [continent]);

  const maskRef = useRef<Uint8Array>(new Uint8Array(initialBuffers.mask));
  const zonesRef = useRef<Uint8Array>(new Uint8Array(initialBuffers.zones));
  const riversRef = useRef<Uint8Array>(new Uint8Array(initialBuffers.rivers));
  const historyRef = useRef<{ mask: Uint8Array; zones: Uint8Array; rivers: Uint8Array }[]>([]);
  const [historyLen, setHistoryLen] = useState(0);

  const [name, setName] = useState(continent.name);
  const [tool, setTool] = useState<StudioTool>('land');
  const [activeZone, setActiveZone] = useState<TerrainZoneId>(4); // Lençóis Maranhenses highlighted by default for quick discovery
  const [brushRadius, setBrushRadius] = useState(7);
  const [softness, setSoftness] = useState(0.55);
  const [showZonesOverlay, setShowZonesOverlay] = useState(true);
  const [canvasZoom, setCanvasZoom] = useState(1);
  const [isFullscreen, setIsFullscreen] = useState(false);
  const [hoverInfo, setHoverInfo] = useState<{
    gx: number;
    gz: number;
    maskPct: number;
    zoneLabel: string;
  } | null>(null);
  const [cursorGrid, setCursorGrid] = useState<{ gx: number; gz: number } | null>(null);

  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const paintingRef = useRef(false);
  const lastGridRef = useRef<{ gx: number; gz: number } | null>(null);
  const [renderTick, setRenderTick] = useState(0);

  const zoneRgbMap = useMemo(() => {
    const map: Record<number, [number, number, number]> = {};
    for (const z of TERRAIN_ZONES) {
      map[z.id] = hexToRgb(z.color);
    }
    return map;
  }, []);

  const stats = useMemo(() => {
    const mask = maskRef.current;
    const zones = zonesRef.current;
    let landCells = 0;
    const zoneCounts: Record<number, number> = {};
    for (let i = 0; i < mask.length; i++) {
      if (mask[i] > 20) {
        landCells++;
        const z = zones[i];
        if (z > 0) zoneCounts[z] = (zoneCounts[z] ?? 0) + 1;
      }
    }
    const landPct = Math.round((landCells / mask.length) * 100);
    return { landCells, landPct, zoneCounts };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [renderTick]);

  const pushHistory = useCallback(() => {
    const snap = {
      mask: new Uint8Array(maskRef.current),
      zones: new Uint8Array(zonesRef.current),
      rivers: new Uint8Array(riversRef.current),
    };
    const arr = historyRef.current;
    arr.push(snap);
    if (arr.length > 25) arr.shift();
    setHistoryLen(arr.length);
  }, []);

  const handleUndo = useCallback(() => {
    const arr = historyRef.current;
    const prev = arr.pop();
    if (!prev) return;
    maskRef.current = prev.mask;
    zonesRef.current = prev.zones;
    riversRef.current = prev.rivers;
    setHistoryLen(arr.length);
    setRenderTick((t) => t + 1);
  }, []);

  const renderCanvas = useCallback(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext('2d');
    if (!ctx) return;

    const off = document.createElement('canvas');
    off.width = DESIGN_RES;
    off.height = DESIGN_RES;
    const offCtx = off.getContext('2d');
    if (!offCtx) return;

    const img = offCtx.createImageData(DESIGN_RES, DESIGN_RES);
    const data = img.data;
    const mask = maskRef.current;
    const zones = zonesRef.current;
    const rivers = riversRef.current;

    for (let gy = 0; gy < DESIGN_RES; gy++) {
      for (let gx = 0; gx < DESIGN_RES; gx++) {
        const idx = gy * DESIGN_RES + gx;
        const m = mask[idx];
        const z = zones[idx];
        const rv = rivers[idx];
        const p = idx * 4;

        if (m <= 8) {
          // Deep to coastal ocean tint based on distance from center
          const nx = ((gx + 0.5) / DESIGN_RES) * 2 - 1;
          const ny = ((gy + 0.5) / DESIGN_RES) * 2 - 1;
          const vig = Math.max(0, 1 - Math.hypot(nx, ny) * 0.45);
          data[p] = Math.round(12 + 12 * vig);
          data[p + 1] = Math.round(32 + 24 * vig);
          data[p + 2] = Math.round(62 + 34 * vig);
          data[p + 3] = 255;
        } else {
          const mNorm = m / 255;
          // Base coastline (sand) -> inland (emerald) -> highlands
          let r = 212 * (1 - mNorm) + 56 * mNorm;
          let g = 194 * (1 - mNorm) + 148 * mNorm;
          let b = 128 * (1 - mNorm) + 74 * mNorm;

          if (showZonesOverlay && z > 0 && zoneRgbMap[z]) {
            const [zr, zg, zb] = zoneRgbMap[z];
            const blend = 0.72;
            const shade = 0.72 + 0.28 * mNorm;
            r = r * (1 - blend) + zr * shade * blend;
            g = g * (1 - blend) + zg * shade * blend;
            b = b * (1 - blend) + zb * shade * blend;
          }

          if (rv > 24) {
            const rt = Math.min(1, rv / 210);
            const [rr, rg, rb] =
              z === 6 ? [251, 146, 60] : z === 7 ? [163, 230, 53] : [56, 189, 248];
            r = r * (1 - rt) + rr * rt;
            g = g * (1 - rt) + rg * rt;
            b = b * (1 - rt) + rb * rt;
          }

          // Subtle coastline rim highlight
          const left = gx > 0 ? mask[idx - 1] : 0;
          const right = gx + 1 < DESIGN_RES ? mask[idx + 1] : 0;
          const up = gy > 0 ? mask[idx - DESIGN_RES] : 0;
          const down = gy + 1 < DESIGN_RES ? mask[idx + DESIGN_RES] : 0;
          if (left <= 12 || right <= 12 || up <= 12 || down <= 12) {
            r = Math.min(255, r + 32);
            g = Math.min(255, g + 32);
            b = Math.min(255, b + 20);
          }

          data[p] = Math.round(r);
          data[p + 1] = Math.round(g);
          data[p + 2] = Math.round(b);
          data[p + 3] = 255;
        }
      }
    }

    offCtx.putImageData(img, 0, 0);

    ctx.clearRect(0, 0, CANVAS_PX, CANVAS_PX);
    ctx.imageSmoothingEnabled = true;
    ctx.imageSmoothingQuality = 'high';
    ctx.drawImage(off, 0, 0, CANVAS_PX, CANVAS_PX);

    // Subtle coordinate grid overlay
    ctx.strokeStyle = 'rgba(148, 163, 184, 0.12)';
    ctx.lineWidth = 1;
    const step = CANVAS_PX / 6;
    for (let i = 1; i < 6; i++) {
      const pos = Math.round(i * step) + 0.5;
      ctx.beginPath();
      ctx.moveTo(pos, 0);
      ctx.lineTo(pos, CANVAS_PX);
      ctx.stroke();
      ctx.beginPath();
      ctx.moveTo(0, pos);
      ctx.lineTo(CANVAS_PX, pos);
      ctx.stroke();
    }

    // Center crosshairs
    ctx.strokeStyle = 'rgba(255, 255, 255, 0.25)';
    ctx.setLineDash([4, 4]);
    ctx.beginPath();
    ctx.moveTo(CANVAS_PX / 2, 0);
    ctx.lineTo(CANVAS_PX / 2, CANVAS_PX);
    ctx.moveTo(0, CANVAS_PX / 2);
    ctx.lineTo(CANVAS_PX, CANVAS_PX / 2);
    ctx.stroke();
    ctx.setLineDash([]);

    // Brush preview ring
    if (cursorGrid) {
      const scale = CANVAS_PX / DESIGN_RES;
      const cx = (cursorGrid.gx + 0.5) * scale;
      const cy = (cursorGrid.gz + 0.5) * scale;
      const rPx = brushRadius * scale;
      ctx.strokeStyle =
        tool === 'ocean'
          ? 'rgba(56, 189, 248, 0.95)'
          : tool === 'river'
            ? 'rgba(14, 165, 233, 0.95)'
            : tool === 'land'
              ? 'rgba(52, 211, 153, 0.95)'
              : 'rgba(251, 191, 36, 0.95)';
      ctx.lineWidth = 1.75;
      ctx.beginPath();
      ctx.arc(cx, cy, rPx, 0, Math.PI * 2);
      ctx.stroke();
    }
  }, [brushRadius, cursorGrid, showZonesOverlay, tool, zoneRgbMap]);

  useEffect(() => {
    renderCanvas();
  }, [renderCanvas, renderTick]);

  const applyBrushAt = useCallback(
    (gx: number, gz: number) => {
      const mask = maskRef.current;
      const zones = zonesRef.current;
      const rivers = riversRef.current;
      const r = Math.max(1, brushRadius);
      const rSq = r * r;
      const minX = Math.max(0, Math.floor(gx - r));
      const maxX = Math.min(DESIGN_RES - 1, Math.ceil(gx + r));
      const minZ = Math.max(0, Math.floor(gz - r));
      const maxZ = Math.min(DESIGN_RES - 1, Math.ceil(gz + r));

      for (let z = minZ; z <= maxZ; z++) {
        const dz = z - gz;
        for (let x = minX; x <= maxX; x++) {
          const dx = x - gx;
          const dSq = dx * dx + dz * dz;
          if (dSq > rSq) continue;
          const dist = Math.sqrt(dSq);
          const norm = dist / r;
          const falloff =
            softness <= 0.02
              ? 1
              : Math.max(0, Math.min(1, (1 - norm) / Math.max(0.1, softness)));
          const smooth = falloff * falloff * (3 - 2 * falloff);
          const idx = z * DESIGN_RES + x;

          if (tool === 'land') {
            const target = Math.round(255 * Math.max(smooth, softness < 0.9 ? 0.55 : 0));
            const cur = mask[idx];
            const next = Math.max(cur, Math.round(cur + (target - cur) * (0.45 + 0.55 * smooth)));
            mask[idx] = Math.min(255, next);
          } else if (tool === 'ocean') {
            const cut = smooth * (softness < 0.2 ? 255 : 190);
            const next = Math.max(0, Math.round(mask[idx] - cut));
            mask[idx] = next;
            if (next <= 8) {
              zones[idx] = 0;
              rivers[idx] = 0;
            }
          } else if (tool === 'river') {
            if (mask[idx] > 10 && norm <= 1) {
              rivers[idx] = Math.round(255 * smooth);
            }
          } else if (tool === 'zone') {
            // Paint terrain zone only inside existing land silhouette
            if (mask[idx] > 10 && norm <= 0.92) {
              zones[idx] = activeZone;
            }
          }
        }
      }
    },
    [activeZone, brushRadius, softness, tool]
  );

  const paintSegment = useCallback(
    (x0: number, z0: number, x1: number, z1: number) => {
      const dist = Math.hypot(x1 - x0, z1 - z0);
      const steps = Math.max(1, Math.ceil(dist * 1.5));
      for (let i = 0; i <= steps; i++) {
        const t = i / steps;
        applyBrushAt(x0 + (x1 - x0) * t, z0 + (z1 - z0) * t);
      }
      setRenderTick((v) => v + 1);
    },
    [applyBrushAt]
  );

  const pointerToGrid = (e: React.PointerEvent<HTMLCanvasElement>): { gx: number; gz: number } => {
    const rect = e.currentTarget.getBoundingClientRect();
    const rx = (e.clientX - rect.left) / rect.width;
    const rz = (e.clientY - rect.top) / rect.height;
    return {
      gx: Math.max(0, Math.min(DESIGN_RES - 1, rx * DESIGN_RES)),
      gz: Math.max(0, Math.min(DESIGN_RES - 1, rz * DESIGN_RES)),
    };
  };

  const updateHoverInfo = (gx: number, gz: number) => {
    const ix = Math.max(0, Math.min(DESIGN_RES - 1, Math.floor(gx)));
    const iz = Math.max(0, Math.min(DESIGN_RES - 1, Math.floor(gz)));
    const idx = iz * DESIGN_RES + ix;
    const m = maskRef.current[idx];
    const z = zonesRef.current[idx];
    const zoneMeta = TERRAIN_ZONES.find((t) => t.id === z) ?? TERRAIN_ZONES[0];
    setHoverInfo({
      gx: ix,
      gz: iz,
      maskPct: Math.round((m / 255) * 100),
      zoneLabel: m <= 8 ? 'Oceano' : zoneMeta.label,
    });
  };

  const handleQuickShape = (shape: 'organic' | 'archipelago' | 'fill' | 'clear') => {
    pushHistory();
    const len = DESIGN_RES * DESIGN_RES;
    if (shape === 'organic') {
      const s = makeOrganicSeed(continent.id + Date.now());
      maskRef.current = s.mask;
      zonesRef.current = s.zones;
    } else if (shape === 'archipelago') {
      const s = makeArchipelagoSeed(continent.id + Date.now());
      maskRef.current = s.mask;
      zonesRef.current = s.zones;
    } else if (shape === 'fill') {
      const m = new Uint8Array(len);
      for (let gy = 0; gy < DESIGN_RES; gy++) {
        for (let gx = 0; gx < DESIGN_RES; gx++) {
          const edge = Math.min(gx, gy, DESIGN_RES - 1 - gx, DESIGN_RES - 1 - gy);
          const t = Math.max(0, Math.min(1, edge / 8));
          m[gy * DESIGN_RES + gx] = Math.round(t * 255);
        }
      }
      maskRef.current = m;
    } else if (shape === 'clear') {
      maskRef.current = new Uint8Array(len);
      zonesRef.current = new Uint8Array(len);
      riversRef.current = new Uint8Array(len);
    }
    setRenderTick((t) => t + 1);
  };

  const buildUpdatedRule = (clearDesign: boolean): ContinentRule => {
    if (clearDesign) {
      return {
        ...continent,
        name: name.trim() || continent.name,
        design_res: 0,
        mask_b64: null,
        zones_b64: null,
        rivers_b64: null,
      };
    }
    return {
      ...continent,
      name: name.trim() || continent.name,
      design_res: DESIGN_RES,
      mask_b64: uint8ToBase64(maskRef.current),
      zones_b64: uint8ToBase64(zonesRef.current),
      rivers_b64: uint8ToBase64(riversRef.current),
    };
  };

  const closeWithDraft = () => onClose(buildUpdatedRule(false));
  const blocksPerCell = Math.round(continent.size_blocks / DESIGN_RES);

  return (
    <div className={`fixed inset-0 z-50 flex items-center justify-center bg-slate-950/85 backdrop-blur-sm ${isFullscreen ? '' : 'p-4'}`}>
      <div className={`flex flex-col bg-slate-900 shadow-2xl overflow-hidden ${
        isFullscreen
          ? 'w-full h-full max-w-none max-h-none rounded-none border-0'
          : 'w-full max-w-5xl max-h-[94vh] rounded-xl border border-slate-700'
      }`}>
        {/* Header */}
        <div className="px-4 py-3 border-b border-slate-800 flex items-center justify-between gap-3 bg-slate-900/95">
          <div className="flex items-center gap-3">
            <div className="h-8 w-8 rounded-lg bg-amber-500/20 border border-amber-400/40 flex items-center justify-center text-amber-300">
              <Brush className="w-4 h-4" />
            </div>
            <div>
              <div className="flex items-center gap-2">
                <span className="text-sm font-bold text-white">Estúdio do Continente</span>
                <input
                  type="text"
                  value={name}
                  onChange={(e) => setName(e.target.value)}
                  className="rounded bg-slate-950 border border-slate-700 px-2 py-0.5 text-xs font-semibold text-amber-200 w-44"
                />
              </div>
              <p className="text-[11px] text-slate-400">
                Desenhe a silhueta e pinte regiões (Lençóis, Cânions, Montanhas, Planícies). Depois arraste-o no Mapa 50k.
              </p>
            </div>
          </div>

          <div className="flex items-center gap-2">
            <span className="hidden sm:inline-flex items-center gap-1 rounded bg-slate-950 border border-slate-800 px-2 py-1 text-[11px] text-slate-300 font-mono">
              <Compass className="w-3.5 h-3.5 text-cyan-400" />
              {Math.round(continent.size_blocks).toLocaleString('pt-BR')} ×{' '}
              {Math.round(continent.size_blocks).toLocaleString('pt-BR')} bl (~{blocksPerCell} bl/px)
            </span>
            <button
              onClick={closeWithDraft}
              className="p-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 text-slate-300"
              title="Salvar rascunho e fechar"
            >
              <X className="w-4 h-4" />
            </button>
            <button
              type="button"
              onClick={() => setIsFullscreen((value) => !value)}
              className="p-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 text-slate-300"
              title={isFullscreen ? 'Sair da tela cheia' : 'Desenhar em tela cheia'}
              aria-label={isFullscreen ? 'Sair da tela cheia' : 'Desenhar em tela cheia'}
            >
              {isFullscreen ? <Minimize2 className="w-4 h-4" /> : <Maximize2 className="w-4 h-4" />}
            </button>
          </div>
        </div>

        {/* Body */}
        <div className={`flex-1 min-h-0 overflow-y-auto p-4 grid grid-cols-1 lg:grid-cols-[270px_minmax(0,1fr)_250px] gap-4 ${
          isFullscreen
            ? 'overflow-y-auto lg:overflow-hidden lg:grid-cols-[250px_minmax(0,1fr)_250px] lg:gap-3 lg:p-3'
            : ''
        }`}>
          {/* Left Column: Silhouette + Brush + Quick Shapes */}
          <div className={`flex flex-col gap-3 ${isFullscreen ? 'lg:min-h-0 lg:overflow-y-auto lg:pr-1' : ''}`}>
            <div className="rounded-lg border border-slate-800 bg-slate-950/70 p-3 flex flex-col gap-2">
              <div className="text-xs font-semibold text-slate-200 flex items-center gap-1.5">
                <Waves className="w-3.5 h-3.5 text-cyan-400" /> 1. Desenhar Silhueta &amp; Rios
              </div>
              <div className="grid grid-cols-3 gap-1.5">
                <button
                  type="button"
                  onClick={() => setTool('land')}
                  className={`flex items-center justify-center gap-1 py-2 rounded-md border text-[11px] font-semibold transition ${
                    tool === 'land'
                      ? 'bg-emerald-500/20 border-emerald-400 text-emerald-200'
                      : 'bg-slate-900 border-slate-700 text-slate-300 hover:bg-slate-800'
                  }`}
                >
                  <Brush className="w-3.5 h-3.5" /> Terra +
                </button>
                <button
                  type="button"
                  onClick={() => setTool('ocean')}
                  className={`flex items-center justify-center gap-1 py-2 rounded-md border text-[11px] font-semibold transition ${
                    tool === 'ocean'
                      ? 'bg-sky-500/20 border-sky-400 text-sky-200'
                      : 'bg-slate-900 border-slate-700 text-slate-300 hover:bg-slate-800'
                  }`}
                >
                  <Eraser className="w-3.5 h-3.5" /> Oceano -
                </button>
                <button
                  type="button"
                  onClick={() => setTool('river')}
                  className={`flex items-center justify-center gap-1 py-2 rounded-md border text-[11px] font-semibold transition ${
                    tool === 'river'
                      ? 'bg-cyan-500/20 border-cyan-400 text-cyan-200'
                      : 'bg-slate-900 border-slate-700 text-slate-300 hover:bg-slate-800'
                  }`}
                >
                  <Droplets className="w-3.5 h-3.5" /> Rio
                </button>
              </div>
              <button
                type="button"
                onClick={() => {
                  pushHistory();
                  riversRef.current = new Uint8Array(DESIGN_RES * DESIGN_RES);
                  setRenderTick((t) => t + 1);
                }}
                className="py-1 px-2 rounded bg-slate-900 hover:bg-slate-800 border border-slate-800 text-[10px] text-sky-300"
              >
                Limpar Rios Pintados
              </button>
            </div>

            <div className="rounded-lg border border-slate-800 bg-slate-950/70 p-3 flex flex-col gap-2.5">
              <div className="text-xs font-semibold text-slate-200">Configuração do Pincel</div>
              <label className="flex flex-col gap-1 text-[11px] text-slate-300">
                <div className="flex justify-between">
                  <span>Raio do Pincel</span>
                  <span className="font-mono text-cyan-300">
                    {brushRadius} px (~{Math.round((brushRadius / DESIGN_RES) * continent.size_blocks)} bl)
                  </span>
                </div>
                <input
                  type="range"
                  min={2}
                  max={20}
                  step={1}
                  value={brushRadius}
                  onChange={(e) => setBrushRadius(Number(e.target.value))}
                  className="accent-cyan-400"
                />
              </label>

              <label className="flex flex-col gap-1 text-[11px] text-slate-300">
                <div className="flex justify-between">
                  <span>Suavidade da Borda</span>
                  <span className="font-mono text-cyan-300">{Math.round(softness * 100)}%</span>
                </div>
                <input
                  type="range"
                  min={0}
                  max={1}
                  step={0.05}
                  value={softness}
                  onChange={(e) => setSoftness(Number(e.target.value))}
                  className="accent-cyan-400"
                />
              </label>

              <div className="flex items-center justify-between pt-1">
                <button
                  type="button"
                  disabled={historyLen === 0}
                  onClick={handleUndo}
                  className="flex items-center gap-1 px-2.5 py-1 rounded bg-slate-800 hover:bg-slate-700 disabled:opacity-40 border border-slate-700 text-[11px] text-slate-200"
                >
                  <RotateCcw className="w-3 h-3" /> Desfazer ({historyLen})
                </button>
                <label className="flex items-center gap-1.5 text-[11px] text-slate-300 cursor-pointer">
                  <input
                    type="checkbox"
                    checked={showZonesOverlay}
                    onChange={(e) => setShowZonesOverlay(e.target.checked)}
                    className="accent-amber-400"
                  />
                  Ver Regiões
                </label>
              </div>
            </div>

            <div className="rounded-lg border border-slate-800 bg-slate-950/70 p-3 flex flex-col gap-2">
              <div className="text-xs font-semibold text-slate-200 flex items-center gap-1.5">
                <Sparkles className="w-3.5 h-3.5 text-amber-400" /> Moldes Rápidos
              </div>
              <div className="grid grid-cols-2 gap-1.5 text-[11px]">
                <button
                  type="button"
                  onClick={() => handleQuickShape('organic')}
                  className="py-1.5 px-2 rounded bg-slate-900 hover:bg-slate-800 border border-slate-700 text-slate-200"
                >
                  Ilha Orgânica
                </button>
                <button
                  type="button"
                  onClick={() => handleQuickShape('archipelago')}
                  className="py-1.5 px-2 rounded bg-slate-900 hover:bg-slate-800 border border-slate-700 text-slate-200"
                >
                  Arquipélago
                </button>
                <button
                  type="button"
                  onClick={() => handleQuickShape('fill')}
                  className="py-1.5 px-2 rounded bg-slate-900 hover:bg-slate-800 border border-slate-700 text-slate-200"
                >
                  Preencher
                </button>
                <button
                  type="button"
                  onClick={() => handleQuickShape('clear')}
                  className="py-1.5 px-2 rounded bg-slate-900 hover:bg-rose-950/50 border border-slate-700 text-rose-300 flex items-center justify-center gap-1"
                >
                  <Trash2 className="w-3 h-3" /> Limpar
                </button>
              </div>
            </div>
          </div>

          {/* Center Column: Interactive 96x96 Canvas */}
          <div className={`flex min-w-0 flex-col items-center justify-center gap-2 ${isFullscreen ? 'lg:min-h-0' : ''}`}>
            <div className="flex w-full items-center justify-center gap-2 rounded-lg border border-slate-800 bg-slate-950/70 px-2 py-1.5 text-[11px] text-slate-300">
              <button
                type="button"
                onClick={() => setCanvasZoom((zoom) => Math.max(0.5, Math.round((zoom - 0.1) * 10) / 10))}
                disabled={canvasZoom <= 0.5}
                className="rounded p-1 hover:bg-slate-800 disabled:opacity-40"
                title="Diminuir zoom"
                aria-label="Diminuir zoom"
              >
                <ZoomOut className="h-4 w-4" />
              </button>
              <input
                type="range"
                min={0.5}
                max={3}
                step={0.1}
                value={canvasZoom}
                onChange={(e) => setCanvasZoom(Number(e.target.value))}
                className="w-28 accent-cyan-400"
                aria-label="Zoom do mapa"
              />
              <span className="w-10 text-center font-mono">{Math.round(canvasZoom * 100)}%</span>
              <button
                type="button"
                onClick={() => setCanvasZoom((zoom) => Math.min(3, Math.round((zoom + 0.1) * 10) / 10))}
                disabled={canvasZoom >= 3}
                className="rounded p-1 hover:bg-slate-800 disabled:opacity-40"
                title="Aumentar zoom"
                aria-label="Aumentar zoom"
              >
                <ZoomIn className="h-4 w-4" />
              </button>
              <span className="hidden sm:inline text-slate-500">Use a roda do mouse para ajustar</span>
            </div>
            <div className={`relative w-full min-w-0 overflow-auto rounded-xl border-2 border-slate-700 bg-slate-950 p-1 shadow-inner ${
              isFullscreen ? 'lg:min-h-0 lg:flex-1' : ''
            }`}>
              <canvas
                ref={canvasRef}
                width={CANVAS_PX}
                height={CANVAS_PX}
                style={{
                  width: `${(isFullscreen ? 900 : 500) * canvasZoom}px`,
                  height: 'auto',
                  aspectRatio: '1 / 1',
                  maxWidth: isFullscreen ? 'none' : '100%',
                  maxHeight: isFullscreen ? 'calc(100vh - 180px)' : undefined,
                }}
                className="rounded-lg cursor-crosshair touch-none block"
                onWheel={(e) => {
                  e.preventDefault();
                  setCanvasZoom((zoom) =>
                    Math.max(0.5, Math.min(3, Math.round((zoom + (e.deltaY < 0 ? 0.1 : -0.1)) * 10) / 10))
                  );
                }}
                onPointerDown={(e) => {
                  e.currentTarget.setPointerCapture(e.pointerId);
                  pushHistory();
                  paintingRef.current = true;
                  const pt = pointerToGrid(e);
                  lastGridRef.current = pt;
                  setCursorGrid(pt);
                  paintSegment(pt.gx, pt.gz, pt.gx, pt.gz);
                  updateHoverInfo(pt.gx, pt.gz);
                }}
                onPointerMove={(e) => {
                  const pt = pointerToGrid(e);
                  setCursorGrid(pt);
                  updateHoverInfo(pt.gx, pt.gz);
                  if (!paintingRef.current) return;
                  const prev = lastGridRef.current ?? pt;
                  paintSegment(prev.gx, prev.gz, pt.gx, pt.gz);
                  lastGridRef.current = pt;
                }}
                onPointerUp={(e) => {
                  if (e.currentTarget.hasPointerCapture(e.pointerId)) {
                    e.currentTarget.releasePointerCapture(e.pointerId);
                  }
                  paintingRef.current = false;
                  lastGridRef.current = null;
                }}
                onPointerLeave={() => {
                  setCursorGrid(null);
                  setHoverInfo(null);
                }}
              />
            </div>

            <div className={`w-full ${isFullscreen ? 'max-w-none' : 'max-w-[508px]'} flex items-center justify-between text-[11px] text-slate-400 px-1`}>
              <span>
                Área de terra: <b className="text-emerald-300">{stats.landPct}%</b> do quadrado
              </span>
              {hoverInfo ? (
                <span className="font-mono text-slate-300">
                  ({hoverInfo.gx}, {hoverInfo.gz}) • Massa: {hoverInfo.maskPct}% •{' '}
                  <b className="text-amber-300">{hoverInfo.zoneLabel}</b>
                </span>
              ) : (
                <span>Centro do continente = ({Math.round(continent.center_x)}, {Math.round(continent.center_z)})</span>
              )}
            </div>
          </div>

          {/* Right Column: Terrain / Noise Regions */}
          <div className={`flex flex-col gap-3 ${isFullscreen ? 'lg:min-h-0 lg:overflow-y-auto lg:pr-1' : ''}`}>
            <div className="rounded-lg border border-slate-800 bg-slate-950/70 p-3 flex flex-col gap-2">
              <div className="text-xs font-semibold text-slate-200 flex items-center gap-1.5">
                <Layers className="w-3.5 h-3.5 text-amber-400" /> 2. Pintar Regiões & Biomas
              </div>
              <p className="text-[11px] text-slate-400 leading-snug">
                Escolha um estilo de relevo/ruído e pinte diretamente sobre a área de terra desenhada:
              </p>

              <div className="flex flex-col gap-1.5">
                {TERRAIN_ZONES.map((z) => {
                  const selected = tool === 'zone' && activeZone === z.id;
                  const count = stats.zoneCounts[z.id] ?? 0;
                  const pct = stats.landCells > 0 ? Math.round((count / stats.landCells) * 100) : 0;
                  return (
                    <button
                      key={z.id}
                      type="button"
                      onClick={() => {
                        setTool('zone');
                        setActiveZone(z.id);
                        setShowZonesOverlay(true);
                      }}
                      className={`text-left rounded-lg border p-2 transition flex flex-col gap-0.5 ${
                        selected
                          ? 'bg-amber-500/15 border-amber-400 shadow-sm'
                          : 'bg-slate-900/90 border-slate-800 hover:border-slate-600'
                      }`}
                    >
                      <div className="flex items-center justify-between gap-2">
                        <div className="flex items-center gap-2">
                          <span
                            className="w-3 h-3 rounded-sm border border-white/30 shrink-0"
                            style={{ backgroundColor: z.color }}
                          />
                          <span className="text-xs font-semibold text-slate-100">{z.label}</span>
                        </div>
                        {z.id > 0 && pct > 0 && (
                          <span className="text-[10px] font-mono text-amber-300">{pct}%</span>
                        )}
                      </div>
                      <span className="text-[10px] text-slate-400 leading-tight">{z.desc}</span>
                    </button>
                  );
                })}
              </div>
            </div>
          </div>
        </div>

        {/* Footer */}
        <div className="px-4 py-3 border-t border-slate-800 bg-slate-900/95 flex flex-wrap items-center justify-between gap-2">
          <div className="flex items-center gap-2">
            {(continent.design_res ?? 0) > 0 && (
              <button
                type="button"
                disabled={busy}
                onClick={() => onSave(buildUpdatedRule(true), false)}
                className="px-3 py-1.5 rounded-lg bg-slate-800 hover:bg-rose-950/60 border border-slate-700 text-xs text-rose-300"
              >
                Voltar p/ Silhueta Procedural
              </button>
            )}
          </div>

          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={closeWithDraft}
              className="px-3 py-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 border border-slate-700 text-xs text-slate-200"
            >
              Salvar rascunho e fechar
            </button>
            <button
              type="button"
              disabled={busy}
              onClick={() => onSave(buildUpdatedRule(false), false)}
              className="flex items-center gap-1.5 px-3.5 py-1.5 rounded-lg bg-emerald-600 hover:bg-emerald-500 disabled:opacity-50 text-xs font-semibold text-white"
            >
              <Save className="w-3.5 h-3.5" /> Salvar & Aplicar no Mapa 50k
            </button>
            <button
              type="button"
              disabled={busy}
              onClick={() => onSave(buildUpdatedRule(false), true)}
              className="flex items-center gap-1.5 px-3.5 py-1.5 rounded-lg bg-amber-500 hover:bg-amber-400 disabled:opacity-50 text-xs font-semibold text-slate-950"
            >
              <Mountain className="w-3.5 h-3.5" /> Salvar e Ver em 3D Local
            </button>
          </div>
        </div>
      </div>
    </div>
  );
};
