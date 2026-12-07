import React, { useEffect, useRef } from 'react';
import { BIOMES, OverviewResponse, ViewLayer } from '../types';

interface WorldMinimapProps {
  overview: OverviewResponse | null;
  viewLayer: ViewLayer;
  cameraCenterX: number;
  cameraCenterZ: number;
  viewportRadius: number;
  onTeleport: (wx: number, wz: number) => void;
}

export const WorldMinimap: React.FC<WorldMinimapProps> = ({
  overview,
  viewLayer,
  cameraCenterX,
  cameraCenterZ,
  viewportRadius,
  onTeleport,
}) => {
  const canvasRef = useRef<HTMLCanvasElement>(null);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas || !overview) return;
    const ctx = canvas.getContext('2d');
    if (!ctx) return;

    const n = overview.grid_size;
    canvas.width = n;
    canvas.height = n;
    const img = ctx.createImageData(n, n);
    const data = img.data;

    for (let i = 0; i < n * n; i++) {
      const h = overview.heights[i];
      let r = 80;
      let g = 140;
      let b = 80;

      if (viewLayer === 'biome') {
        const bm = BIOMES[overview.biomes[i]] ?? BIOMES[5];
        [r, g, b] = bm.rgb;
      } else if (viewLayer === 'elevation') {
        if (h < overview.sea_level) {
          r = 18;
          g = 58;
          b = 135;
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
      } else {
        const bm = BIOMES[overview.biomes[i]] ?? BIOMES[5];
        [r, g, b] = bm.rgb;
      }

      data[i * 4] = r;
      data[i * 4 + 1] = g;
      data[i * 4 + 2] = b;
      data[i * 4 + 3] = 255;
    }

    ctx.putImageData(img, 0, 0);

    // Highlight edited 512x512 tiles on the 50k x 50k map
    const half = overview.size_blocks / 2;
    const tileScreen = (512 / overview.size_blocks) * n;
    ctx.strokeStyle = 'rgba(250, 204, 21, 0.85)';
    ctx.lineWidth = 1;
    for (const [tx, tz] of overview.edited_tiles) {
      const px = ((tx * 512 + half) / overview.size_blocks) * n;
      const pz = ((tz * 512 + half) / overview.size_blocks) * n;
      ctx.strokeRect(px, pz, Math.max(2, tileScreen), Math.max(2, tileScreen));
    }

    // Current 3D Viewport Box
    const vx = ((cameraCenterX - viewportRadius + half) / overview.size_blocks) * n;
    const vz = ((cameraCenterZ - viewportRadius + half) / overview.size_blocks) * n;
    const vw = ((viewportRadius * 2) / overview.size_blocks) * n;
    ctx.strokeStyle = '#22d3ee';
    ctx.lineWidth = 2;
    ctx.strokeRect(vx, vz, Math.max(4, vw), Math.max(4, vw));
  }, [overview, viewLayer, cameraCenterX, cameraCenterZ, viewportRadius]);

  const handleClick = (e: React.MouseEvent<HTMLCanvasElement>) => {
    if (!overview || !canvasRef.current) return;
    const rect = canvasRef.current.getBoundingClientRect();
    const nx = (e.clientX - rect.left) / rect.width;
    const nz = (e.clientY - rect.top) / rect.height;
    const wx = Math.round((nx - 0.5) * overview.size_blocks);
    const wz = Math.round((nz - 0.5) * overview.size_blocks);
    onTeleport(wx, wz);
  };

  return (
    <div className="bg-slate-900/90 border border-slate-800 rounded-lg p-2.5 flex flex-col gap-2">
      <div className="flex items-center justify-between text-xs">
        <span className="font-semibold text-slate-200">
          Mapa Global {overview ? `${(overview.size_blocks / 1000).toFixed(0)}k × ${(overview.size_blocks / 1000).toFixed(0)}k` : ''}
        </span>
        <span className="text-[11px] text-cyan-400">Clique para teleportar</span>
      </div>
      <div className="relative aspect-square w-full overflow-hidden rounded border border-slate-700 bg-slate-950">
        <canvas
          ref={canvasRef}
          onClick={handleClick}
          className="w-full h-full cursor-crosshair block"
        />
      </div>
      <div className="flex items-center justify-between text-[11px] text-slate-400 font-mono">
        <span>Centro: ({cameraCenterX}, {cameraCenterZ})</span>
        <span>Tiles editados: {overview?.edited_tiles.length ?? 0}</span>
      </div>
    </div>
  );
};
