import React, { useEffect, useRef, useState } from 'react';
import {
  AreaOperationRequest,
  BIOMES,
  BlendMode,
  EditorMode,
  HeightClampMode,
  MATERIALS,
  NoiseType,
  SelectionShape,
} from '../types';
import { Layers, Mountain, Scissors, Sparkles, Waves } from 'lucide-react';

interface AreaOpPanelProps {
  editorMode: EditorMode;
  setEditorMode: (m: EditorMode) => void;
  selection: SelectionShape | null;
  setSelection: (s: SelectionShape | null) => void;
  maxHeightPreview: number | null;
  setMaxHeightPreview: (h: number | null) => void;
  busy: boolean;
  applyTrigger?: number;
  onApplyAreaOp: (req: AreaOperationRequest) => Promise<void>;
  worldMaxY: number;
  worldMinY: number;
}

const ORGANIC_PRESETS: {
  id: string;
  label: string;
  noiseType: NoiseType;
  scale: number;
  octaves: number;
  amp: number;
  warp: number;
  blend: BlendMode;
  organicEdge: number;
  erosion: number;
  smoothRad: number;
}[] = [
  { id: 'alpina', label: 'Alpina', noiseType: 'ridged', scale: 120, octaves: 6, amp: 65, warp: 42, blend: 'add', organicEdge: 0.55, erosion: 4, smoothRad: 32 },
  { id: 'colinas', label: 'Colinas', noiseType: 'swiss', scale: 110, octaves: 5, amp: 38, warp: 30, blend: 'add', organicEdge: 0.6, erosion: 3, smoothRad: 36 },
  { id: 'canions', label: 'Cânions', noiseType: 'terrace', scale: 95, octaves: 4, amp: 48, warp: 26, blend: 'add', organicEdge: 0.45, erosion: 2, smoothRad: 24 },
  { id: 'dunas', label: 'Dunas', noiseType: 'billow', scale: 75, octaves: 3, amp: 24, warp: 40, blend: 'add', organicEdge: 0.7, erosion: 2, smoothRad: 40 },
  { id: 'vulcao', label: 'Vulcânica', noiseType: 'voronoi', scale: 85, octaves: 5, amp: 70, warp: 22, blend: 'add', organicEdge: 0.4, erosion: 5, smoothRad: 28 },
];

export const AreaOpPanel: React.FC<AreaOpPanelProps> = ({
  editorMode,
  setEditorMode,
  selection,
  setSelection,
  maxHeightPreview,
  setMaxHeightPreview,
  busy,
  applyTrigger = 0,
  onApplyAreaOp,
  worldMaxY,
  worldMinY,
}) => {
  // Max & Min Solid Ground Height Limits
  const [enableMaxHeight, setEnableMaxHeight] = useState(true);
  const [maxHeight, setMaxHeight] = useState(118);
  const [enableMinHeight, setEnableMinHeight] = useState(false);
  const [minHeight, setMinHeight] = useState(50);
  const [clampMode, setClampMode] = useState<HeightClampMode>('soft_knee');

  // Optional base flatten
  const [enableFlatten, setEnableFlatten] = useState(false);
  const [flattenHeight, setFlattenHeight] = useState(76);
  const [flattenStrength, setFlattenStrength] = useState(0.75);

  // Custom procedural noise
  const [enableNoise, setEnableNoise] = useState(true);
  const [noiseType, setNoiseType] = useState<NoiseType>('ridged');
  const [noiseSeed, setNoiseSeed] = useState(4201);
  const [noiseScale, setNoiseScale] = useState(95);
  const [noiseOctaves, setNoiseOctaves] = useState(5);
  const [noiseAmp, setNoiseAmp] = useState(42);
  const [noiseWarp, setNoiseWarp] = useState(28);
  const [blendMode, setBlendMode] = useState<BlendMode>('add');

  // Edge smoothing / border harmonization & organic erosion
  const [edgeSmoothRadius, setEdgeSmoothRadius] = useState(28);
  const [edgeSmoothIterations, setEdgeSmoothIterations] = useState(6);
  const [organicEdgeNoise, setOrganicEdgeNoise] = useState(0.45);
  const [erosionPasses, setErosionPasses] = useState(3);

  // Climate / Biome / Vegetation override
  const [enableClimate, setEnableClimate] = useState(false);
  const [temp, setTemp] = useState(0.7);
  const [moist, setMoist] = useState(0.55);
  const [veg, setVeg] = useState(140);
  const [biomeOverride, setBiomeOverride] = useState<string>('');
  const [matOverride, setMatOverride] = useState<string>('');
  const [autoReclassify, setAutoReclassify] = useState(true);

  const syncCeilingPreview = (enabled: boolean, val: number) => {
    setMaxHeightPreview(enabled ? val : null);
  };

  const handleApply = async () => {
    if (!selection) return;
    const req: AreaOperationRequest = {
      selection: { shape: selection },
      max_solid_height: enableMaxHeight ? maxHeight : null,
      min_solid_height: enableMinHeight ? minHeight : null,
      clamp_mode: clampMode,
      base_flatten_height: enableFlatten ? flattenHeight : null,
      base_flatten_strength: enableFlatten ? flattenStrength : null,
      noise: enableNoise
        ? {
            noise_type: noiseType,
            seed: noiseSeed,
            scale: noiseScale,
            octaves: noiseOctaves,
            lacunarity: 2.05,
            persistence: 0.5,
            amplitude: noiseAmp,
            offset: 0,
            domain_warp: noiseWarp,
            blend_mode: blendMode,
          }
        : null,
      edge_smooth_radius: edgeSmoothRadius,
      edge_smooth_iterations: edgeSmoothIterations,
      organic_edge_noise: organicEdgeNoise,
      erosion_passes: erosionPasses,
      climate: enableClimate
        ? {
            temperature: temp,
            moisture: moist,
            vegetation_density: veg,
            biome: biomeOverride || null,
            material: matOverride || null,
            auto_reclassify_biome: autoReclassify,
          }
        : null,
    };
    await onApplyAreaOp(req);
  };

  const applyRef = useRef(handleApply);
  applyRef.current = handleApply;
  useEffect(() => {
    if (applyTrigger > 0 && selection && !busy) {
      applyRef.current();
    }
  }, [applyTrigger]);

  const applyPreset = (p: (typeof ORGANIC_PRESETS)[number]) => {
    setEnableNoise(true);
    setNoiseType(p.noiseType);
    setNoiseScale(p.scale);
    setNoiseOctaves(p.octaves);
    setNoiseAmp(p.amp);
    setNoiseWarp(p.warp);
    setBlendMode(p.blend);
    setOrganicEdgeNoise(p.organicEdge);
    setErosionPasses(p.erosion);
    setEdgeSmoothRadius(p.smoothRad);
  };

  const describeSelection = () => {
    if (!selection) return 'Nenhuma área selecionada';
    if (selection.type === 'rect') {
      const w = Math.abs(selection.max_x - selection.min_x);
      const d = Math.abs(selection.max_z - selection.min_z);
      return `Retângulo ${w} × ${d} blocos`;
    }
    if (selection.type === 'circle') {
      return `Círculo R=${selection.radius} em (${selection.cx}, ${selection.cz})`;
    }
    return `Polígono (${selection.points.length} vértices)`;
  };

  return (
    <div className="flex flex-col gap-3 text-xs">
      {/* 1. Area Selection Tools */}
      <div className="rounded-lg border border-slate-800 bg-slate-900/90 p-3 flex flex-col gap-2">
        <div className="flex items-center justify-between">
          <span className="font-semibold text-cyan-300 flex items-center gap-1.5">
            <Scissors className="w-3.5 h-3.5" /> 1. Seleção de Área
          </span>
          {selection && (
            <button
              onClick={() => {
                setSelection(null);
                setMaxHeightPreview(null);
              }}
              className="text-[11px] text-rose-400 hover:text-rose-300"
            >
              Limpar
            </button>
          )}
        </div>

        <div className="grid grid-cols-3 gap-1.5">
          <button
            onClick={() => setEditorMode('select_rect')}
            className={`px-2 py-1.5 rounded border text-[11px] font-medium transition ${
              editorMode === 'select_rect'
                ? 'bg-cyan-500/20 border-cyan-400 text-cyan-200'
                : 'bg-slate-800 border-slate-700 text-slate-300 hover:bg-slate-700'
            }`}
          >
            Retâng. <kbd className="ml-0.5 text-[9px] opacity-70">R</kbd>
          </button>
          <button
            onClick={() => setEditorMode('select_circle')}
            className={`px-2 py-1.5 rounded border text-[11px] font-medium transition ${
              editorMode === 'select_circle'
                ? 'bg-cyan-500/20 border-cyan-400 text-cyan-200'
                : 'bg-slate-800 border-slate-700 text-slate-300 hover:bg-slate-700'
            }`}
          >
            Círculo <kbd className="ml-0.5 text-[9px] opacity-70">C</kbd>
          </button>
          <button
            onClick={() => setEditorMode('select_polygon')}
            className={`px-2 py-1.5 rounded border text-[11px] font-medium transition ${
              editorMode === 'select_polygon'
                ? 'bg-cyan-500/20 border-cyan-400 text-cyan-200'
                : 'bg-slate-800 border-slate-700 text-slate-300 hover:bg-slate-700'
            }`}
          >
            Políg. <kbd className="ml-0.5 text-[9px] opacity-70">P</kbd>
          </button>
        </div>

        <div className="rounded bg-slate-950/70 border border-slate-800 px-2.5 py-1.5 font-mono text-[11px] text-slate-300">
          {describeSelection()}
        </div>
        {editorMode === 'select_polygon' && (
          <p className="text-[11px] text-slate-400">
            Clique no terreno 3D para adicionar vértices do polígono (mínimo 3).
          </p>
        )}
      </div>

      {/* 2. Solid Ground Height Limits */}
      <div className="rounded-lg border border-slate-800 bg-slate-900/90 p-3 flex flex-col gap-2.5">
        <span className="font-semibold text-amber-300 flex items-center gap-1.5">
          <Mountain className="w-3.5 h-3.5" /> 2. Limite de Altura (Terra Firme)
        </span>

        <label className="flex items-center justify-between gap-2">
          <span className="flex items-center gap-2 text-slate-200">
            <input
              type="checkbox"
              checked={enableMaxHeight}
              onChange={(e) => {
                setEnableMaxHeight(e.target.checked);
                syncCeilingPreview(e.target.checked, maxHeight);
              }}
              className="accent-amber-400"
            />
            Altura Máxima (Y)
          </span>
          <input
            type="number"
            value={maxHeight}
            min={worldMinY}
            max={worldMaxY}
            onChange={(e) => {
              const v = Number(e.target.value);
              setMaxHeight(v);
              syncCeilingPreview(enableMaxHeight, v);
            }}
            className="w-20 rounded bg-slate-950 border border-slate-700 px-2 py-1 text-right font-mono text-amber-300"
          />
        </label>

        {enableMaxHeight && (
          <>
            <input
              type="range"
              min={worldMinY + 10}
              max={worldMaxY - 10}
              value={maxHeight}
              onChange={(e) => {
                const v = Number(e.target.value);
                setMaxHeight(v);
                syncCeilingPreview(true, v);
              }}
              className="w-full accent-amber-400"
            />
            <div className="flex items-center justify-between gap-2">
              <span className="text-slate-400">Modo de Limite</span>
              <select
                value={clampMode}
                onChange={(e) => setClampMode(e.target.value as HeightClampMode)}
                className="rounded bg-slate-950 border border-slate-700 px-2 py-1 text-slate-200"
              >
                <option value="soft_knee">Soft Knee (Orgânico)</option>
                <option value="hard">Hard Clamp (Platô)</option>
                <option value="fit_below_max">Escalar p/ Caber Abaixo</option>
              </select>
            </div>
          </>
        )}

        <label className="flex items-center justify-between gap-2 pt-1 border-t border-slate-800/80">
          <span className="flex items-center gap-2 text-slate-300">
            <input
              type="checkbox"
              checked={enableMinHeight}
              onChange={(e) => setEnableMinHeight(e.target.checked)}
              className="accent-amber-400"
            />
            Altura Mínima (Y)
          </span>
          <input
            type="number"
            value={minHeight}
            disabled={!enableMinHeight}
            onChange={(e) => setMinHeight(Number(e.target.value))}
            className="w-20 rounded bg-slate-950 border border-slate-700 px-2 py-1 text-right font-mono text-slate-200 disabled:opacity-40"
          />
        </label>

        <label className="flex items-center justify-between gap-2">
          <span className="flex items-center gap-2 text-slate-300">
            <input
              type="checkbox"
              checked={enableFlatten}
              onChange={(e) => setEnableFlatten(e.target.checked)}
              className="accent-amber-400"
            />
            Nivelar Base antes do Ruído
          </span>
          <input
            type="number"
            value={flattenHeight}
            disabled={!enableFlatten}
            onChange={(e) => setFlattenHeight(Number(e.target.value))}
            className="w-20 rounded bg-slate-950 border border-slate-700 px-2 py-1 text-right font-mono text-slate-200 disabled:opacity-40"
          />
        </label>
        {enableFlatten && (
          <label className="flex items-center justify-between gap-2 text-[11px] text-slate-400">
            <span>Força ({Math.round(flattenStrength * 100)}%)</span>
            <input
              type="range"
              min={0.1}
              max={1}
              step={0.05}
              value={flattenStrength}
              onChange={(e) => setFlattenStrength(Number(e.target.value))}
              className="w-32 accent-amber-400"
            />
          </label>
        )}
      </div>

      {/* 3. Custom Procedural Noise Generator */}
      <div className="rounded-lg border border-slate-800 bg-slate-900/90 p-3 flex flex-col gap-2">
        <label className="flex items-center justify-between font-semibold text-violet-300">
          <span className="flex items-center gap-1.5">
            <Sparkles className="w-3.5 h-3.5" /> 3. Ruído Personalizado
          </span>
          <input
            type="checkbox"
            checked={enableNoise}
            onChange={(e) => setEnableNoise(e.target.checked)}
            className="accent-violet-400"
          />
        </label>

        {enableNoise && (
          <div className="flex flex-col gap-2">
            <div className="flex flex-wrap gap-1">
              {ORGANIC_PRESETS.map((p) => (
                <button
                  key={p.id}
                  type="button"
                  onClick={() => applyPreset(p)}
                  className="px-2 py-0.5 rounded bg-violet-500/15 hover:bg-violet-500/30 border border-violet-500/40 text-[10px] text-violet-200 transition"
                >
                  {p.label}
                </button>
              ))}
            </div>
            <div className="grid grid-cols-2 gap-2">
              <label className="flex flex-col gap-1">
                <span className="text-slate-400">Algoritmo</span>
                <select
                  value={noiseType}
                  onChange={(e) => setNoiseType(e.target.value as NoiseType)}
                  className="rounded bg-slate-950 border border-slate-700 px-2 py-1 text-slate-200"
                >
                  <option value="ridged">Ridged (Cordilheiras)</option>
                  <option value="swiss">Swiss (Colinas Orgânicas)</option>
                  <option value="terrace">Terrace (Platôs/Cânions)</option>
                  <option value="simplex">Simplex (Orgânico)</option>
                  <option value="perlin">Perlin Clássico</option>
                  <option value="billow">Billow (Ondulado)</option>
                  <option value="voronoi">Voronoi (Células)</option>
                </select>
              </label>

              <label className="flex flex-col gap-1">
                <span className="text-slate-400">Mistura</span>
                <select
                  value={blendMode}
                  onChange={(e) => setBlendMode(e.target.value as BlendMode)}
                  className="rounded bg-slate-950 border border-slate-700 px-2 py-1 text-slate-200"
                >
                  <option value="add">Somar ao Terreno</option>
                  <option value="replace">Substituir Altura</option>
                  <option value="max">Máximo (Elevar)</option>
                  <option value="min">Mínimo (Escavar)</option>
                  <option value="multiply">Multiplicar</option>
                </select>
              </label>
            </div>

            <div className="grid grid-cols-2 gap-2">
              <label className="flex flex-col gap-1">
                <span className="text-slate-400">Amplitude ({noiseAmp}b)</span>
                <input
                  type="range"
                  min={4}
                  max={180}
                  value={noiseAmp}
                  onChange={(e) => setNoiseAmp(Number(e.target.value))}
                  className="accent-violet-400"
                />
              </label>
              <label className="flex flex-col gap-1">
                <span className="text-slate-400">Escala ({noiseScale}b)</span>
                <input
                  type="range"
                  min={16}
                  max={400}
                  value={noiseScale}
                  onChange={(e) => setNoiseScale(Number(e.target.value))}
                  className="accent-violet-400"
                />
              </label>
            </div>

            <div className="grid grid-cols-3 gap-2">
              <label className="flex flex-col gap-1">
                <span className="text-slate-400">Oitavas ({noiseOctaves})</span>
                <input
                  type="number"
                  min={1}
                  max={8}
                  value={noiseOctaves}
                  onChange={(e) => setNoiseOctaves(Number(e.target.value))}
                  className="rounded bg-slate-950 border border-slate-700 px-2 py-1 font-mono"
                />
              </label>
              <label className="flex flex-col gap-1">
                <span className="text-slate-400">Warp ({noiseWarp})</span>
                <input
                  type="number"
                  min={0}
                  max={200}
                  value={noiseWarp}
                  onChange={(e) => setNoiseWarp(Number(e.target.value))}
                  className="rounded bg-slate-950 border border-slate-700 px-2 py-1 font-mono"
                />
              </label>
              <label className="flex flex-col gap-1">
                <span className="text-slate-400">Seed</span>
                <input
                  type="number"
                  value={noiseSeed}
                  onChange={(e) => setNoiseSeed(Number(e.target.value))}
                  className="rounded bg-slate-950 border border-slate-700 px-2 py-1 font-mono"
                />
              </label>
            </div>
          </div>
        )}
      </div>

      {/* 4. Border Harmonization / Smoothing */}
      <div className="rounded-lg border border-slate-800 bg-slate-900/90 p-3 flex flex-col gap-2">
        <span className="font-semibold text-emerald-300 flex items-center gap-1.5">
          <Waves className="w-3.5 h-3.5" /> 4. Suavização de Bordas (Harmonização)
        </span>
        <label className="flex items-center justify-between gap-2">
          <span className="text-slate-300">Raio de Transição ({edgeSmoothRadius} blocos)</span>
          <input
            type="range"
            min={0}
            max={128}
            value={edgeSmoothRadius}
            onChange={(e) => setEdgeSmoothRadius(Number(e.target.value))}
            className="w-28 accent-emerald-400"
          />
        </label>
        <label className="flex items-center justify-between gap-2">
          <span className="text-slate-300">Passadas de Suavização ({edgeSmoothIterations}×)</span>
          <input
            type="range"
            min={0}
            max={20}
            value={edgeSmoothIterations}
            onChange={(e) => setEdgeSmoothIterations(Number(e.target.value))}
            className="w-28 accent-emerald-400"
          />
        </label>
        <label className="flex items-center justify-between gap-2">
          <span className="text-slate-300">Borda Orgânica ({Math.round(organicEdgeNoise * 100)}%)</span>
          <input
            type="range"
            min={0}
            max={1}
            step={0.05}
            value={organicEdgeNoise}
            onChange={(e) => setOrganicEdgeNoise(Number(e.target.value))}
            className="w-28 accent-emerald-400"
          />
        </label>
        <label className="flex items-center justify-between gap-2">
          <span className="text-slate-300">Erosão Natural ({erosionPasses}×)</span>
          <input
            type="range"
            min={0}
            max={8}
            value={erosionPasses}
            onChange={(e) => setErosionPasses(Number(e.target.value))}
            className="w-28 accent-emerald-400"
          />
        </label>
      </div>

      {/* 5. Optional Climate / Vegetation Override */}
      <div className="rounded-lg border border-slate-800 bg-slate-900/90 p-3 flex flex-col gap-2">
        <label className="flex items-center justify-between font-semibold text-sky-300">
          <span className="flex items-center gap-1.5">
            <Layers className="w-3.5 h-3.5" /> 5. Clima, Bioma & Vegetação
          </span>
          <input
            type="checkbox"
            checked={enableClimate}
            onChange={(e) => setEnableClimate(e.target.checked)}
            className="accent-sky-400"
          />
        </label>
        {enableClimate && (
          <div className="flex flex-col gap-2">
            <label className="flex items-center justify-between gap-2">
              <span className="text-slate-400">Temperatura ({temp.toFixed(2)})</span>
              <input
                type="range"
                min={-0.5}
                max={1.8}
                step={0.05}
                value={temp}
                onChange={(e) => setTemp(Number(e.target.value))}
                className="w-32 accent-sky-400"
              />
            </label>
            <label className="flex items-center justify-between gap-2">
              <span className="text-slate-400">Umidade ({Math.round(moist * 100)}%)</span>
              <input
                type="range"
                min={0}
                max={1}
                step={0.05}
                value={moist}
                onChange={(e) => setMoist(Number(e.target.value))}
                className="w-32 accent-sky-400"
              />
            </label>
            <label className="flex items-center justify-between gap-2">
              <span className="text-slate-400">Vegetação ({Math.round((veg / 255) * 100)}%)</span>
              <input
                type="range"
                min={0}
                max={255}
                value={veg}
                onChange={(e) => setVeg(Number(e.target.value))}
                className="w-32 accent-emerald-400"
              />
            </label>
            <select
              value={biomeOverride}
              onChange={(e) => setBiomeOverride(e.target.value)}
              className="rounded bg-slate-950 border border-slate-700 px-2 py-1 text-slate-200"
            >
              <option value="">Bioma: Automático pelo Clima</option>
              {BIOMES.map((b) => (
                <option key={b.key} value={b.key}>
                  {b.label} ({b.key})
                </option>
              ))}
            </select>
            <select
              value={matOverride}
              onChange={(e) => setMatOverride(e.target.value)}
              className="rounded bg-slate-950 border border-slate-700 px-2 py-1 text-slate-200"
            >
              <option value="">Superfície: Automática</option>
              {MATERIALS.map((m) => (
                <option key={m.key} value={m.key}>
                  {m.label}
                </option>
              ))}
            </select>
            <label className="flex items-center gap-2 text-[11px] text-slate-400">
              <input
                type="checkbox"
                checked={autoReclassify}
                onChange={(e) => setAutoReclassify(e.target.checked)}
                className="accent-sky-400"
              />
              Reclassificar biomas pela nova altitude/clima
            </label>
          </div>
        )}
      </div>

      <button
        disabled={!selection || busy}
        onClick={handleApply}
        className="w-full py-2.5 rounded-lg bg-gradient-to-r from-cyan-500 to-blue-600 hover:from-cyan-400 hover:to-blue-500 disabled:opacity-40 disabled:cursor-not-allowed text-white font-semibold shadow-lg shadow-cyan-950/50 transition"
      >
        {busy ? 'Processando Terreno...' : 'Aplicar na Área Selecionada (Enter)'}
      </button>
    </div>
  );
};
