import React, { useCallback, useEffect, useRef, useState } from 'react';
import {
  BIOMES,
  ContinentRule,
  EditorMode,
  OverviewResponse,
  SelectionShape,
  ViewLayer,
} from '../types';
import { Maximize2, ZoomIn, ZoomOut } from 'lucide-react';

interface WorldMap2DProps {
  overview: OverviewResponse | null;
  viewLayer: ViewLayer;
  editorMode: EditorMode;
  spacePanning: boolean;
  cameraCenterX: number;
  cameraCenterZ: number;
  viewportRadius: number;
  selection: SelectionShape | null;
  continents: ContinentRule[];
  continentsEnabled: boolean;
  selectedContinentId: string | null;
  activeTab: 'area' | 'brush' | 'continents';
  onSelectionChange: (shape: SelectionShape) => void;
  onMoveContinent: (id: string, wx: number, wz: number) => void;
  onSelectContinent: (id: string) => void;
  onDiveToLocal: (wx: number, wz: number) => void;
  onCursorMove?: (wx: number, wy: number, wz: number, biomeId: number) => void;
}

export const WorldMap2D: React.FC<WorldMap2DProps> = ({
  overview,
  viewLayer,
  editorMode,
  spacePanning,
  cameraCenterX,
  cameraCenterZ,
  viewportRadius,
  selection,
  continents,
  continentsEnabled,
  selectedContinentId,
  activeTab,
  onSelectionChange,
  onMoveContinent,
  onSelectContinent,
  onDiveToLocal,
  onCursorMove,
}) => {
  const containerRef = useRef<HTMLDivElement>(null);
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const offscreenRef = useRef<HTMLCanvasElement | null>(null);

  // Pan/zoom state: (panX, panZ) is world coordinate at screen center, zoom=1 fits world cleanly
  const [view, setView] = useState({ panX: 0, panZ: 0, zoom: 1.0 });
  const viewRef = useRef(view);
  viewRef.current = view;

  const dragModeRef = useRef<'none' | 'pan' | 'continent' | 'select_rect' | 'select_circle'>('none');
  const dragStartScreenRef = useRef<{ x: number; y: number; panX: number; panZ: number } | null>(null);
  const dragStartWorldRef = useRef<[number, number] | null>(null);
  const dragContinentIdRef = useRef<string | null>(null);
  const [hoverCoord, setHoverCoord] = useState<{ x: number; y: number; z: number; biome: string } | null>(null);

  // Build cached hillshaded offscreen canvas whenever overview or viewLayer changes
  useEffect(() => {
    if (!overview) return;
    const n = overview.grid_size;
    if (!offscreenRef.current) {
      offscreenRef.current = document.createElement('canvas');
    }
    const off = offscreenRef.current;
    off.width = n;
    off.height = n;
    const ctx = off.getContext('2d');
    if (!ctx) return;

    const img = ctx.createImageData(n, n);
    const data = img.data;
    const cellBlocks = overview.blocks_per_cell;

    for (let gz = 0; gz < n; gz++) {
      for (let gx = 0; gx < n; gx++) {
        const i = gz * n + gx;
        const h = overview.heights[i];
        let r = 80;
        let g = 140;
        let b = 80;

        if (viewLayer === 'biome') {
          const bm = BIOMES[overview.biomes[i]] ?? BIOMES[5];
          [r, g, b] = bm.rgb;
        } else if (viewLayer === 'elevation') {
          if (h < overview.sea_level) {
            const d = Math.min(1, (overview.sea_level - h) / 40);
            r = Math.round(24 - d * 12);
            g = Math.round(78 - d * 36);
            b = Math.round(165 - d * 45);
          } else {
            const t = Math.min(1, Math.max(0, (h - overview.sea_level) / 180));
            r = Math.round(45 + t * 200);
            g = Math.round(135 + t * 110);
            b = Math.round(50 + t * 195);
          }
        } else if (viewLayer === 'temperature') {
          const t = Math.min(1, Math.max(0, (overview.temperatures[i] + 0.5) / 2.2));
          r = Math.round(40 + t * 215);
          g = Math.round(180 - Math.abs(t - 0.5) * 160);
          b = Math.round(240 - t * 210);
        } else if (viewLayer === 'moisture') {
          const m = overview.moistures[i];
          r = Math.round(210 - m * 175);
          g = Math.round(170 - m * 40);
          b = Math.round(70 + m * 175);
        } else if (viewLayer === 'vegetation') {
          const v = overview.vegetation[i] / 255;
          r = Math.round(40 + (1 - v) * 80);
          g = Math.round(55 + v * 185);
          b = Math.round(35);
        } else if (viewLayer === 'slope') {
          const hx0 = gx > 0 ? overview.heights[i - 1] : h;
          const hx1 = gx + 1 < n ? overview.heights[i + 1] : h;
          const hz0 = gz > 0 ? overview.heights[i - n] : h;
          const hz1 = gz + 1 < n ? overview.heights[i + n] : h;
          const sl = Math.min(1, Math.hypot((hx1 - hx0) / (2 * cellBlocks), (hz1 - hz0) / (2 * cellBlocks)) * 2.2);
          r = Math.round(38 + sl * 215);
          g = Math.round(190 - sl * 150);
          b = Math.round(64);
        }

        // Fast directional hillshade for relief clarity across 50k
        const hx0 = gx > 0 ? overview.heights[i - 1] : h;
        const hx1 = gx + 1 < n ? overview.heights[i + 1] : h;
        const hz0 = gz > 0 ? overview.heights[i - n] : h;
        const hz1 = gz + 1 < n ? overview.heights[i + n] : h;
        const dx = (hx1 - hx0) / Math.max(1, cellBlocks * 0.14);
        const dz = (hz1 - hz0) / Math.max(1, cellBlocks * 0.14);
        const shade = Math.max(0.62, Math.min(1.28, 0.96 - (dx * 0.6 + dz * 0.6) * 0.08));

        data[i * 4] = Math.min(255, Math.round(r * shade));
        data[i * 4 + 1] = Math.min(255, Math.round(g * shade));
        data[i * 4 + 2] = Math.min(255, Math.round(b * shade));
        data[i * 4 + 3] = 255;
      }
    }
    ctx.putImageData(img, 0, 0);
  }, [overview, viewLayer]);

  const screenToWorld = useCallback(
    (sx: number, sy: number): [number, number] => {
      const canvas = canvasRef.current;
      if (!canvas || !overview) return [0, 0];
      const baseScale = (Math.min(canvas.width, canvas.height) * 0.88) / overview.size_blocks;
      const scale = baseScale * viewRef.current.zoom;
      const wx = (sx - canvas.width * 0.5) / scale + viewRef.current.panX;
      const wz = (sy - canvas.height * 0.5) / scale + viewRef.current.panZ;
      return [wx, wz];
    },
    [overview]
  );

  // Main render loop (on state/prop changes + resize)
  const draw = useCallback(() => {
    const canvas = canvasRef.current;
    const container = containerRef.current;
    if (!canvas || !container) return;
    if (canvas.width !== container.clientWidth || canvas.height !== container.clientHeight) {
      canvas.width = container.clientWidth;
      canvas.height = container.clientHeight;
    }
    const ctx = canvas.getContext('2d');
    if (!ctx) return;

    ctx.fillStyle = '#040a17';
    ctx.fillRect(0, 0, canvas.width, canvas.height);

    if (!overview || !offscreenRef.current) return;

    const baseScale = (Math.min(canvas.width, canvas.height) * 0.88) / overview.size_blocks;
    const scale = baseScale * view.zoom;
    const half = overview.size_blocks * 0.5;

    const toScreenX = (wx: number) => canvas.width * 0.5 + (wx - view.panX) * scale;
    const toScreenY = (wz: number) => canvas.height * 0.5 + (wz - view.panZ) * scale;

    const mapX = toScreenX(-half);
    const mapY = toScreenY(-half);
    const mapSize = overview.size_blocks * scale;

    ctx.imageSmoothingEnabled = view.zoom < 3;
    ctx.drawImage(offscreenRef.current, mapX, mapY, mapSize, mapSize);

    // Map border & grid lines every 10k blocks
    ctx.strokeStyle = 'rgba(148, 163, 184, 0.35)';
    ctx.lineWidth = 1;
    ctx.strokeRect(mapX, mapY, mapSize, mapSize);

    ctx.strokeStyle = 'rgba(148, 163, 184, 0.14)';
    ctx.fillStyle = 'rgba(148, 163, 184, 0.6)';
    ctx.font = '10px monospace';
    ctx.textAlign = 'left';
    for (let b = -20000; b <= 20000; b += 10000) {
      if (Math.abs(b) > half) continue;
      const gx = toScreenX(b);
      const gz = toScreenY(b);
      ctx.beginPath();
      ctx.moveTo(gx, mapY);
      ctx.lineTo(gx, mapY + mapSize);
      ctx.moveTo(mapX, gz);
      ctx.lineTo(mapX + mapSize, gz);
      ctx.stroke();
      ctx.fillText(`${b / 1000}k`, gx + 3, mapY + 12);
    }

    // Edited 512x512 tiles
    const tilePx = 512 * scale;
    ctx.strokeStyle = 'rgba(250, 204, 21, 0.78)';
    ctx.lineWidth = 1;
    for (const [tx, tz] of overview.edited_tiles) {
      ctx.strokeRect(toScreenX(tx * 512), toScreenY(tz * 512), Math.max(2, tilePx), Math.max(2, tilePx));
    }

    // Continents overlay
    if (continentsEnabled && continents.length > 0) {
      continents.forEach((c, idx) => {
        const cx = toScreenX(c.center_x);
        const cz = toScreenY(c.center_z);
        const cr = (c.size_blocks * 0.5) * scale;
        const isSel = c.id === selectedContinentId;

        ctx.beginPath();
        ctx.arc(cx, cz, Math.max(6, cr), 0, Math.PI * 2);
        ctx.strokeStyle = isSel ? '#fbbf24' : 'rgba(255, 255, 255, 0.65)';
        ctx.lineWidth = isSel ? 2.5 : 1.3;
        ctx.setLineDash([5, 4]);
        ctx.stroke();
        ctx.setLineDash([]);

        ctx.fillStyle = isSel ? '#f59e0b' : 'rgba(15, 23, 42, 0.9)';
        ctx.beginPath();
        ctx.arc(cx, cz, 11, 0, Math.PI * 2);
        ctx.fill();
        ctx.strokeStyle = isSel ? '#fef3c7' : '#38bdf8';
        ctx.lineWidth = 1.5;
        ctx.stroke();

        ctx.fillStyle = isSel ? '#020617' : '#f1f5f9';
        ctx.font = 'bold 11px sans-serif';
        ctx.textAlign = 'center';
        ctx.textBaseline = 'middle';
        ctx.fillText(String(idx + 1), cx, cz);

        ctx.font = '11px sans-serif';
        ctx.fillStyle = '#e2e8f0';
        ctx.fillText(`${c.name} (${(c.size_blocks / 1000).toFixed(1)}k)`, cx, cz + 18);
      });
    }

    // Active Area Selection
    if (selection) {
      ctx.strokeStyle = '#22d3ee';
      ctx.fillStyle = 'rgba(34, 211, 238, 0.14)';
      ctx.lineWidth = 2;
      if (selection.type === 'rect') {
        const x0 = toScreenX(selection.min_x);
        const y0 = toScreenY(selection.min_z);
        const w = (selection.max_x - selection.min_x) * scale;
        const h = (selection.max_z - selection.min_z) * scale;
        ctx.fillRect(x0, y0, w, h);
        ctx.strokeRect(x0, y0, w, h);
      } else if (selection.type === 'circle') {
        ctx.beginPath();
        ctx.arc(toScreenX(selection.cx), toScreenY(selection.cz), selection.radius * scale, 0, Math.PI * 2);
        ctx.fill();
        ctx.stroke();
      } else if (selection.type === 'polygon' && selection.points.length >= 2) {
        ctx.beginPath();
        selection.points.forEach(([px, pz], i) => {
          if (i === 0) ctx.moveTo(toScreenX(px), toScreenY(pz));
          else ctx.lineTo(toScreenX(px), toScreenY(pz));
        });
        if (selection.points.length >= 3) ctx.closePath();
        ctx.fill();
        ctx.stroke();
      }
    }

    // Current Local 3D Viewport Box
    const vx = toScreenX(cameraCenterX - viewportRadius);
    const vy = toScreenY(cameraCenterZ - viewportRadius);
    const vs = viewportRadius * 2 * scale;
    ctx.strokeStyle = '#38bdf8';
    ctx.lineWidth = 2;
    ctx.strokeRect(vx, vy, Math.max(6, vs), Math.max(6, vs));
  }, [
    overview,
    view,
    cameraCenterX,
    cameraCenterZ,
    viewportRadius,
    selection,
    continents,
    continentsEnabled,
    selectedContinentId,
  ]);

  useEffect(() => {
    draw();
  }, [draw]);

  useEffect(() => {
    const onResize = () => draw();
    window.addEventListener('resize', onResize);
    return () => window.removeEventListener('resize', onResize);
  }, [draw]);

  const handleWheel = (e: React.WheelEvent<HTMLCanvasElement>) => {
    e.preventDefault();
    const rect = e.currentTarget.getBoundingClientRect();
    const sx = e.clientX - rect.left;
    const sy = e.clientY - rect.top;
    const [wxBefore, wzBefore] = screenToWorld(sx, sy);

    const factor = e.deltaY < 0 ? 1.22 : 1 / 1.22;
    const nextZoom = Math.max(0.5, Math.min(24, viewRef.current.zoom * factor));
    if (!overview || !canvasRef.current) return;
    const baseScale = (Math.min(canvasRef.current.width, canvasRef.current.height) * 0.88) / overview.size_blocks;
    const nextScale = baseScale * nextZoom;
    const nextPanX = wxBefore - (sx - canvasRef.current.width * 0.5) / nextScale;
    const nextPanZ = wzBefore - (sy - canvasRef.current.height * 0.5) / nextScale;
    setView({ panX: nextPanX, panZ: nextPanZ, zoom: nextZoom });
  };

  const handlePointerDown = (e: React.PointerEvent<HTMLCanvasElement>) => {
    const rect = e.currentTarget.getBoundingClientRect();
    const sx = e.clientX - rect.left;
    const sy = e.clientY - rect.top;
    const [wx, wz] = screenToWorld(sx, sy);

    // Space + drag, middle, right, or navigate mode => pan map
    if (spacePanning || e.button === 1 || e.button === 2) {
      dragModeRef.current = 'pan';
      dragStartScreenRef.current = { x: e.clientX, y: e.clientY, panX: view.panX, panZ: view.panZ };
      return;
    }

    if (e.button !== 0) return;

    // In Continents tab, allow dragging continent handle directly on the 50k map!
    if (activeTab === 'continents' && continentsEnabled && overview && canvasRef.current) {
      const baseScale = (Math.min(canvasRef.current.width, canvasRef.current.height) * 0.88) / overview.size_blocks;
      const scale = baseScale * view.zoom;
      for (const c of continents) {
        const distPx = Math.hypot((wx - c.center_x) * scale, (wz - c.center_z) * scale);
        if (distPx <= 22) {
          dragModeRef.current = 'continent';
          dragContinentIdRef.current = c.id;
          onSelectContinent(c.id);
          return;
        }
      }
    }

    if (editorMode === 'select_rect') {
      dragModeRef.current = 'select_rect';
      dragStartWorldRef.current = [wx, wz];
    } else if (editorMode === 'select_circle') {
      dragModeRef.current = 'select_circle';
      dragStartWorldRef.current = [wx, wz];
    } else if (editorMode === 'select_polygon') {
      const pts: [number, number][] =
        selection && selection.type === 'polygon' ? [...selection.points] : [];
      pts.push([Math.round(wx), Math.round(wz)]);
      onSelectionChange({ type: 'polygon', points: pts });
    } else {
      dragModeRef.current = 'pan';
      dragStartScreenRef.current = { x: e.clientX, y: e.clientY, panX: view.panX, panZ: view.panZ };
    }
  };

  const handlePointerMove = (e: React.PointerEvent<HTMLCanvasElement>) => {
    const rect = e.currentTarget.getBoundingClientRect();
    const sx = e.clientX - rect.left;
    const sy = e.clientY - rect.top;
    const [wx, wz] = screenToWorld(sx, sy);

    if (overview) {
      const half = overview.size_blocks * 0.5;
      const gx = Math.max(0, Math.min(overview.grid_size - 1, Math.floor(((wx + half) / overview.size_blocks) * overview.grid_size)));
      const gz = Math.max(0, Math.min(overview.grid_size - 1, Math.floor(((wz + half) / overview.size_blocks) * overview.grid_size)));
      const idx = gz * overview.grid_size + gx;
      const wy = Math.round(overview.heights[idx] ?? overview.sea_level);
      const bId = overview.biomes[idx] ?? 5;
      const bName = BIOMES[bId]?.label ?? 'Oceano';
      setHoverCoord({ x: Math.round(wx), y: wy, z: Math.round(wz), biome: bName });
      onCursorMove?.(wx, wy, wz, bId);
    }

    if (dragModeRef.current === 'pan' && dragStartScreenRef.current && overview && canvasRef.current) {
      const baseScale = (Math.min(canvasRef.current.width, canvasRef.current.height) * 0.88) / overview.size_blocks;
      const scale = baseScale * viewRef.current.zoom;
      const dx = (e.clientX - dragStartScreenRef.current.x) / scale;
      const dz = (e.clientY - dragStartScreenRef.current.y) / scale;
      setView({
        ...viewRef.current,
        panX: dragStartScreenRef.current.panX - dx,
        panZ: dragStartScreenRef.current.panZ - dz,
      });
    } else if (dragModeRef.current === 'continent' && dragContinentIdRef.current) {
      onMoveContinent(dragContinentIdRef.current, Math.round(wx), Math.round(wz));
    } else if (dragModeRef.current === 'select_rect' && dragStartWorldRef.current) {
      const [sx0, sz0] = dragStartWorldRef.current;
      onSelectionChange({
        type: 'rect',
        min_x: Math.round(Math.min(sx0, wx)),
        min_z: Math.round(Math.min(sz0, wz)),
        max_x: Math.round(Math.max(sx0, wx)),
        max_z: Math.round(Math.max(sz0, wz)),
      });
    } else if (dragModeRef.current === 'select_circle' && dragStartWorldRef.current) {
      const [sx0, sz0] = dragStartWorldRef.current;
      onSelectionChange({
        type: 'circle',
        cx: Math.round(sx0),
        cz: Math.round(sz0),
        radius: Math.max(50, Math.round(Math.hypot(wx - sx0, wz - sz0))),
      });
    }
  };

  const handlePointerUp = () => {
    dragModeRef.current = 'none';
    dragStartScreenRef.current = null;
    dragStartWorldRef.current = null;
    dragContinentIdRef.current = null;
  };

  const handleDoubleClick = (e: React.MouseEvent<HTMLCanvasElement>) => {
    const rect = e.currentTarget.getBoundingClientRect();
    const [wx, wz] = screenToWorld(e.clientX - rect.left, e.clientY - rect.top);
    onDiveToLocal(Math.round(wx), Math.round(wz));
  };

  return (
    <div ref={containerRef} className="relative w-full h-full bg-slate-950 overflow-hidden">
      <canvas
        ref={canvasRef}
        onContextMenu={(e) => e.preventDefault()}
        onWheel={handleWheel}
        onPointerDown={handlePointerDown}
        onPointerMove={handlePointerMove}
        onPointerUp={handlePointerUp}
        onPointerLeave={handlePointerUp}
        onDoubleClick={handleDoubleClick}
        className={`w-full h-full block ${spacePanning || editorMode === 'navigate' ? 'cursor-grab' : 'cursor-crosshair'}`}
      />

      {/* Top Left HUD */}
      <div className="pointer-events-none absolute top-3 left-3 flex flex-wrap items-center gap-2 text-xs">
        <span className="rounded bg-slate-900/90 border border-slate-700/80 px-2.5 py-1 text-slate-200 backdrop-blur">
          <b>Mapa Completo 2D (50k)</b> • Duplo-clique para abrir em 3D Local
        </span>
        {hoverCoord && (
          <span className="rounded bg-slate-900/90 border border-cyan-500/40 px-2.5 py-1 font-mono text-cyan-300 backdrop-blur">
            X: {hoverCoord.x} &nbsp; Y: {hoverCoord.y} &nbsp; Z: {hoverCoord.z} ({hoverCoord.biome})
          </span>
        )}
      </div>

      {/* Top Right Zoom Controls */}
      <div className="absolute top-3 right-3 flex items-center gap-1 rounded-lg bg-slate-900/90 border border-slate-700 p-1 text-xs backdrop-blur">
        <button
          onClick={() => setView((v) => ({ ...v, zoom: Math.min(24, v.zoom * 1.4) }))}
          title="Aproximar"
          className="p-1.5 rounded hover:bg-slate-800 text-slate-200"
        >
          <ZoomIn className="w-4 h-4" />
        </button>
        <button
          onClick={() => setView((v) => ({ ...v, zoom: Math.max(0.5, v.zoom / 1.4) }))}
          title="Afastar"
          className="p-1.5 rounded hover:bg-slate-800 text-slate-200"
        >
          <ZoomOut className="w-4 h-4" />
        </button>
        <button
          onClick={() => setView({ panX: 0, panZ: 0, zoom: 1 })}
          title="Centralizar mapa completo"
          className="p-1.5 rounded hover:bg-slate-800 text-cyan-300"
        >
          <Maximize2 className="w-4 h-4" />
        </button>
        <span className="px-1.5 font-mono text-[11px] text-slate-400">{view.zoom.toFixed(1)}×</span>
      </div>

      {/* Bottom Center Contextual Hint */}
      <div className="pointer-events-none absolute bottom-3 left-1/2 -translate-x-1/2 rounded-full bg-slate-900/90 border border-slate-700/80 px-3.5 py-1 text-[11px] text-slate-300 backdrop-blur">
        {activeTab === 'continents' && continentsEnabled
          ? 'Arraste os círculos numerados para mover continentes • Scroll: Zoom • Espaço+Arrastar: Mover mapa'
          : editorMode.startsWith('select_')
          ? 'Arraste para selecionar área no mapa • Espaço+Arrastar ou Dir.: Mover mapa • Duplo-clique: Abrir 3D Local'
          : 'Arraste para mover o mapa • Scroll: Zoom • Duplo-clique em qualquer lugar para editar em 3D Local'}
      </div>
    </div>
  );
};
