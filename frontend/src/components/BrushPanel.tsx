import React from 'react';
import { BIOMES, BrushTool, FalloffCurve, MATERIALS, NoiseType } from '../types';
import { Paintbrush } from 'lucide-react';

interface BrushPanelProps {
  tool: BrushTool;
  setTool: (t: BrushTool) => void;
  radius: number;
  setRadius: (r: number) => void;
  strength: number;
  setStrength: (s: number) => void;
  falloff: FalloffCurve;
  setFalloff: (f: FalloffCurve) => void;
  enableMaxLimit: boolean;
  setEnableMaxLimit: (v: boolean) => void;
  maxLimit: number;
  setMaxLimit: (v: number) => void;
  paintValue: number;
  setPaintValue: (v: number) => void;
  paintBiome: string;
  setPaintBiome: (b: string) => void;
  paintMaterial: string;
  setPaintMaterial: (m: string) => void;
  noiseType: NoiseType;
  setNoiseType: (n: NoiseType) => void;
}

const BRUSH_TOOLS: { id: BrushTool; label: string; group: string }[] = [
  { id: 'raise', label: 'Elevar', group: 'Relevo' },
  { id: 'lower', label: 'Rebaixar', group: 'Relevo' },
  { id: 'flatten', label: 'Nivelar', group: 'Relevo' },
  { id: 'smooth', label: 'Suavizar', group: 'Relevo' },
  { id: 'erode', label: 'Erosão', group: 'Relevo' },
  { id: 'noise', label: 'Ruído 3D', group: 'Relevo' },
  { id: 'paint_temp', label: 'Temperatura', group: 'Clima' },
  { id: 'paint_moisture', label: 'Umidade', group: 'Clima' },
  { id: 'paint_vegetation', label: 'Vegetação', group: 'Clima' },
  { id: 'paint_biome', label: 'Bioma', group: 'Pintura' },
  { id: 'paint_material', label: 'Bloco/Solo', group: 'Pintura' },
  { id: 'water', label: 'Água/Lago', group: 'Pintura' },
];

export const BrushPanel: React.FC<BrushPanelProps> = ({
  tool,
  setTool,
  radius,
  setRadius,
  strength,
  setStrength,
  falloff,
  setFalloff,
  enableMaxLimit,
  setEnableMaxLimit,
  maxLimit,
  setMaxLimit,
  paintValue,
  setPaintValue,
  paintBiome,
  setPaintBiome,
  paintMaterial,
  setPaintMaterial,
  noiseType,
  setNoiseType,
}) => {
  return (
    <div className="flex flex-col gap-3 text-xs">
      <div className="rounded-lg border border-slate-800 bg-slate-900/90 p-3 flex flex-col gap-2.5">
        <span className="font-semibold text-sky-300 flex items-center gap-1.5">
          <Paintbrush className="w-3.5 h-3.5" /> Pincéis 3D (Axiom / WorldPainter)
        </span>
        <div className="grid grid-cols-3 gap-1.5">
          {BRUSH_TOOLS.map((t) => (
            <button
              key={t.id}
              onClick={() => setTool(t.id)}
              className={`px-2 py-1.5 rounded border text-[11px] font-medium transition ${
                tool === t.id
                  ? 'bg-sky-500/20 border-sky-400 text-sky-200'
                  : 'bg-slate-800 border-slate-700 text-slate-300 hover:bg-slate-700'
              }`}
            >
              {t.label}
            </button>
          ))}
        </div>
      </div>

      <div className="rounded-lg border border-slate-800 bg-slate-900/90 p-3 flex flex-col gap-2.5">
        <label className="flex items-center justify-between gap-2">
          <span className="text-slate-300">Raio ({radius} blocos)</span>
          <input
            type="range"
            min={4}
            max={256}
            value={radius}
            onChange={(e) => setRadius(Number(e.target.value))}
            className="w-32 accent-sky-400"
          />
        </label>

        <label className="flex items-center justify-between gap-2">
          <span className="text-slate-300">Força ({strength.toFixed(1)})</span>
          <input
            type="range"
            min={0.5}
            max={25}
            step={0.5}
            value={strength}
            onChange={(e) => setStrength(Number(e.target.value))}
            className="w-32 accent-sky-400"
          />
        </label>

        <label className="flex items-center justify-between gap-2">
          <span className="text-slate-300">Curva de Falloff</span>
          <select
            value={falloff}
            onChange={(e) => setFalloff(e.target.value as FalloffCurve)}
            className="rounded bg-slate-950 border border-slate-700 px-2 py-1 text-slate-200"
          >
            <option value="smooth">Suave (Smoothstep)</option>
            <option value="linear">Linear (Cone)</option>
            <option value="plateau">Platô</option>
            <option value="sharp">Pico Afiado</option>
          </select>
        </label>

        <label className="flex items-center justify-between gap-2 pt-1 border-t border-slate-800">
          <span className="flex items-center gap-2 text-amber-300">
            <input
              type="checkbox"
              checked={enableMaxLimit}
              onChange={(e) => setEnableMaxLimit(e.target.checked)}
              className="accent-amber-400"
            />
            Limitar Altura Máxima (Y)
          </span>
          <input
            type="number"
            value={maxLimit}
            disabled={!enableMaxLimit}
            onChange={(e) => setMaxLimit(Number(e.target.value))}
            className="w-20 rounded bg-slate-950 border border-slate-700 px-2 py-1 text-right font-mono disabled:opacity-40"
          />
        </label>
      </div>

      {tool === 'noise' && (
        <div className="rounded-lg border border-slate-800 bg-slate-900/90 p-3 flex flex-col gap-2">
          <span className="font-semibold text-violet-300">Ruído do Pincel</span>
          <select
            value={noiseType}
            onChange={(e) => setNoiseType(e.target.value as NoiseType)}
            className="rounded bg-slate-950 border border-slate-700 px-2 py-1 text-slate-200"
          >
            <option value="ridged">Ridged</option>
            <option value="simplex">Simplex</option>
            <option value="perlin">Perlin</option>
            <option value="billow">Billow</option>
            <option value="voronoi">Voronoi</option>
          </select>
        </div>
      )}

      {(tool === 'paint_temp' || tool === 'paint_moisture' || tool === 'paint_vegetation' || tool === 'water') && (
        <div className="rounded-lg border border-slate-800 bg-slate-900/90 p-3 flex flex-col gap-2">
          <span className="font-semibold text-emerald-300">Valor do Pincel</span>
          {tool === 'paint_temp' && (
            <label className="flex items-center justify-between">
              <span>Temperatura ({paintValue.toFixed(2)})</span>
              <input
                type="range"
                min={-0.5}
                max={1.8}
                step={0.05}
                value={paintValue}
                onChange={(e) => setPaintValue(Number(e.target.value))}
                className="w-32 accent-orange-400"
              />
            </label>
          )}
          {tool === 'paint_moisture' && (
            <label className="flex items-center justify-between">
              <span>Umidade ({Math.round(paintValue * 100)}%)</span>
              <input
                type="range"
                min={0}
                max={1}
                step={0.05}
                value={paintValue}
                onChange={(e) => setPaintValue(Number(e.target.value))}
                className="w-32 accent-sky-400"
              />
            </label>
          )}
          {tool === 'paint_vegetation' && (
            <label className="flex items-center justify-between">
              <span>Densidade ({Math.round(paintValue)})</span>
              <input
                type="range"
                min={0}
                max={255}
                step={5}
                value={paintValue}
                onChange={(e) => setPaintValue(Number(e.target.value))}
                className="w-32 accent-emerald-400"
              />
            </label>
          )}
          {tool === 'water' && (
            <label className="flex items-center justify-between">
              <span>Nível da Água (Y)</span>
              <input
                type="number"
                value={paintValue}
                onChange={(e) => setPaintValue(Number(e.target.value))}
                className="w-24 rounded bg-slate-950 border border-slate-700 px-2 py-1 font-mono"
              />
            </label>
          )}
        </div>
      )}

      {tool === 'paint_biome' && (
        <div className="rounded-lg border border-slate-800 bg-slate-900/90 p-3 flex flex-col gap-2">
          <span className="font-semibold text-emerald-300">Selecionar Bioma</span>
          <select
            value={paintBiome}
            onChange={(e) => setPaintBiome(e.target.value)}
            className="rounded bg-slate-950 border border-slate-700 px-2 py-1.5 text-slate-200"
          >
            {BIOMES.map((b) => (
              <option key={b.key} value={b.key}>
                {b.label} ({b.key})
              </option>
            ))}
          </select>
        </div>
      )}

      {tool === 'paint_material' && (
        <div className="rounded-lg border border-slate-800 bg-slate-900/90 p-3 flex flex-col gap-2">
          <span className="font-semibold text-emerald-300">Selecionar Superfície</span>
          <select
            value={paintMaterial}
            onChange={(e) => setPaintMaterial(e.target.value)}
            className="rounded bg-slate-950 border border-slate-700 px-2 py-1.5 text-slate-200"
          >
            {MATERIALS.map((m) => (
              <option key={m.key} value={m.key}>
                {m.label}
              </option>
            ))}
          </select>
        </div>
      )}
    </div>
  );
};
