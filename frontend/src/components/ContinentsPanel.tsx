import React, { useState } from 'react';
import { ContinentClimate, ContinentRule, ContinentalRulesConfig } from '../types';
import { Brush, Crosshair, Globe2, MapPin, Plus, Sparkles, Trash2 } from 'lucide-react';

interface ContinentsPanelProps {
  worldSizeBlocks: number;
  worldMaxY: number;
  rules: ContinentalRulesConfig;
  setRules: (r: ContinentalRulesConfig) => void;
  selectedId: string | null;
  setSelectedId: (id: string | null) => void;
  pickingId: string | null;
  setPickingId: (id: string | null) => void;
  busy: boolean;
  onApply: (rules: ContinentalRulesConfig, clearEdited: boolean) => Promise<void>;
  onTeleport: (wx: number, wz: number) => void;
  onEditContinent: (c: ContinentRule) => void;
}

const CLIMATE_OPTIONS: { value: ContinentClimate; label: string }[] = [
  { value: 'auto', label: 'Automático (Clima Global)' },
  { value: 'temperate', label: 'Temperado (Florestas/Planícies)' },
  { value: 'frozen', label: 'Congelado (Neve/Taiga)' },
  { value: 'desert', label: 'Deserto / Árido' },
  { value: 'tropical', label: 'Tropical / Selva' },
  { value: 'badlands', label: 'Badlands / Mesa' },
  { value: 'cherry_highlands', label: 'Terras Altas / Cerejeiras' },
  { value: 'volcanic', label: 'Vulcânico (Vulcões, Lava & Enxofre)' },
  { value: 'pale_valleys', label: 'Vales Profundos (Pale Garden)' },
];

const SIZE_PRESETS = [
  { label: 'P (4k)', size: 4000 },
  { label: 'M (8k)', size: 8000 },
  { label: 'G (12k)', size: 12000 },
  { label: 'GG (17k)', size: 17000 },
];

type LayoutPreset = 'varied' | 'equal' | 'hub' | 'archipelago';

const CONTINENT_NAMES = [
  'Valória',
  'Nordheim',
  'Solária',
  'Eldoria',
  'Drakônia',
  'Aethelgard',
  'Zephyria',
  'Kharad',
  'Vespera',
  'Thalassia',
  'Oakhaven',
  'Cinderfall',
];

const DEFAULT_CLIMATES: ContinentClimate[] = [
  'temperate',
  'frozen',
  'desert',
  'tropical',
  'cherry_highlands',
  'badlands',
  'temperate',
  'auto',
];

export const ContinentsPanel: React.FC<ContinentsPanelProps> = ({
  worldSizeBlocks,
  worldMaxY,
  rules,
  setRules,
  selectedId,
  setSelectedId,
  pickingId,
  setPickingId,
  busy,
  onApply,
  onTeleport,
  onEditContinent,
}) => {
  const [count, setCount] = useState(Math.max(1, rules.continents.length || 8));
  const [layoutPreset, setLayoutPreset] = useState<LayoutPreset>('varied');
  const [clearEdited, setClearEdited] = useState(false);

  const generateNContinents = () => {
    const n = Math.max(1, Math.min(20, count));
    const half = worldSizeBlocks * 0.5;
    const generated: ContinentRule[] = [];

    for (let i = 0; i < n; i++) {
      let cx = 0;
      let cz = 0;
      let size = 8000;

      if (layoutPreset === 'hub' && i === 0) {
        cx = 0;
        cz = 0;
        size = Math.min(18000, worldSizeBlocks * 0.34);
      } else {
        const ringIdx = layoutPreset === 'hub' ? i - 1 : i;
        const ringCount = layoutPreset === 'hub' ? Math.max(1, n - 1) : n;
        const innerRing = ringCount > 7 && ringIdx % 2 === 1;
        const angle = (ringIdx / ringCount) * Math.PI * 2 + (i % 3) * 0.14;
        const orbitFactor = innerRing ? 0.34 : 0.64;
        const orbitR = n === 1 ? 0 : half * orbitFactor;
        cx = Math.round(Math.cos(angle) * orbitR);
        cz = Math.round(Math.sin(angle) * orbitR);

        if (layoutPreset === 'equal') {
          size = Math.round(Math.min(13000, (worldSizeBlocks * 0.62) / Math.sqrt(n)));
        } else if (layoutPreset === 'archipelago') {
          size = 3800 + ((i * 950) % 3400);
        } else if (layoutPreset === 'hub') {
          size = 5500 + ((i * 1200) % 4500);
        } else {
          // Varied realistic mix of large, medium, and small continents
          const pattern = [12500, 9500, 7500, 11000, 6000, 14000, 8200, 5400];
          size = pattern[i % pattern.length];
        }
      }

      generated.push({
        id: `c_${i + 1}_${Date.now().toString(36).slice(-3)}`,
        name: CONTINENT_NAMES[i % CONTINENT_NAMES.length] + (i >= CONTINENT_NAMES.length ? ` ${i + 1}` : ''),
        center_x: cx,
        center_z: cz,
        size_blocks: Math.min(size, worldSizeBlocks * 0.65),
        aspect_ratio: 0.78 + ((i * 17) % 45) / 100,
        rotation_deg: (i * 47) % 180,
        coastline_roughness: 0.42,
        max_elevation: Math.min(worldMaxY - 20, 165 + ((i * 35) % 85)),
        climate: DEFAULT_CLIMATES[i % DEFAULT_CLIMATES.length],
        rivers_enabled: true,
        river_density: 1.0,
        river_width: 1.0,
        river_depth: 5.0,
      });
    }

    setRules({
      ...rules,
      enabled: true,
      continents: generated,
    });
    if (generated.length > 0) setSelectedId(generated[0].id);
    setPickingId(null);
  };

  const updateOne = (id: string, patch: Partial<ContinentRule>) => {
    setRules({
      ...rules,
      continents: rules.continents.map((c) => (c.id === id ? { ...c, ...patch } : c)),
    });
  };

  const addContinent = () => {
    const idx = rules.continents.length;
    const newC: ContinentRule = {
      id: `c_${Date.now().toString(36)}`,
      name: `Continente ${idx + 1}`,
      center_x: 0,
      center_z: 0,
      size_blocks: 8000,
      aspect_ratio: 1.0,
      rotation_deg: 0,
      coastline_roughness: 0.4,
      max_elevation: 185,
      climate: 'temperate',
      rivers_enabled: true,
      river_density: 1.0,
      river_width: 1.0,
      river_depth: 5.0,
    };
    setRules({
      ...rules,
      enabled: true,
      continents: [...rules.continents, newC],
    });
    setSelectedId(newC.id);
    setPickingId(newC.id);
  };

  const removeContinent = (id: string) => {
    setRules({
      ...rules,
      continents: rules.continents.filter((c) => c.id !== id),
    });
    if (selectedId === id) setSelectedId(null);
    if (pickingId === id) setPickingId(null);
  };

  return (
    <div className="flex flex-col gap-3 text-xs">
      {/* Enable Toggle */}
      <div className="rounded-lg border border-slate-800 bg-slate-900/90 p-3 flex flex-col gap-2">
        <label className="flex items-center justify-between gap-2 cursor-pointer">
          <span className="font-semibold text-amber-300 flex items-center gap-1.5">
            <Globe2 className="w-4 h-4" /> Regras Continentais
          </span>
          <input
            type="checkbox"
            checked={rules.enabled}
            onChange={(e) => setRules({ ...rules, enabled: e.target.checked })}
            className="accent-amber-400 w-4 h-4"
          />
        </label>
        <p className="text-[11px] text-slate-400 leading-relaxed">
          Quando ativo, apenas os continentes listados abaixo emergem acima do mar; o restante do mapa 50k vira oceano aberto.
        </p>
      </div>

      {/* Quick Generator */}
      <div className="rounded-lg border border-slate-800 bg-slate-900/90 p-3 flex flex-col gap-2.5">
        <span className="font-semibold text-cyan-300 flex items-center gap-1.5">
          <Sparkles className="w-3.5 h-3.5" /> Gerador Rápido de Continentes
        </span>

        <div className="grid grid-cols-2 gap-2">
          <label className="flex flex-col gap-1">
            <span className="text-slate-400">Quantidade</span>
            <input
              type="number"
              min={1}
              max={20}
              value={count}
              onChange={(e) => setCount(Number(e.target.value))}
              className="rounded bg-slate-950 border border-slate-700 px-2 py-1.5 font-mono text-amber-300"
            />
          </label>
          <label className="flex flex-col gap-1">
            <span className="text-slate-400">Tamanhos</span>
            <select
              value={layoutPreset}
              onChange={(e) => setLayoutPreset(e.target.value as LayoutPreset)}
              className="rounded bg-slate-950 border border-slate-700 px-2 py-1.5 text-slate-200"
            >
              <option value="varied">Variado (Realista)</option>
              <option value="equal">Tamanhos Iguais</option>
              <option value="hub">1 Central + Satélites</option>
              <option value="archipelago">Arquipélago (Ilhas)</option>
            </select>
          </label>
        </div>

        <button
          onClick={generateNContinents}
          className="w-full py-1.5 rounded bg-slate-800 hover:bg-slate-700 border border-cyan-500/40 text-cyan-200 font-medium transition"
        >
          Gerar {count} Continente{count > 1 ? 's' : ''} no Mapa
        </button>
      </div>

      {/* Continent List */}
      <div className="flex flex-col gap-2">
        <div className="flex items-center justify-between px-1">
          <span className="font-semibold text-slate-200">
            Continentes ({rules.continents.length})
          </span>
          <button
            onClick={addContinent}
            className="flex items-center gap-1 px-2 py-1 rounded bg-slate-800 hover:bg-slate-700 border border-slate-700 text-[11px] text-emerald-300"
          >
            <Plus className="w-3 h-3" /> Adicionar
          </button>
        </div>

        {rules.continents.length === 0 && (
          <div className="rounded-lg border border-dashed border-slate-700 p-4 text-center text-[11px] text-slate-400">
            Clique em <b>Gerar {count} Continentes no Mapa</b> acima para criar e ajustar os tamanhos individualmente.
          </div>
        )}

        {rules.continents.map((c, idx) => {
          const isSel = selectedId === c.id;
          const isPicking = pickingId === c.id;
          return (
            <div
              key={c.id}
              onClick={() => setSelectedId(c.id)}
              className={`rounded-lg border p-2.5 flex flex-col gap-2 transition ${
                isPicking
                  ? 'border-amber-400 bg-amber-950/25'
                  : isSel
                  ? 'border-cyan-500/70 bg-slate-900'
                  : 'border-slate-800 bg-slate-900/70'
              }`}
            >
              <div className="flex items-center gap-1.5">
                <span className="h-5 w-5 shrink-0 rounded-full bg-cyan-500/20 border border-cyan-400/50 text-cyan-300 font-bold flex items-center justify-center text-[11px]">
                  {idx + 1}
                </span>
                <input
                  value={c.name}
                  onChange={(e) => updateOne(c.id, { name: e.target.value })}
                  className="flex-1 min-w-0 rounded bg-slate-950 border border-slate-700 px-2 py-1 text-xs font-medium text-slate-100"
                />
                <button
                  type="button"
                  title="Mover no minimapa"
                  onClick={(e) => {
                    e.stopPropagation();
                    setPickingId(isPicking ? null : c.id);
                  }}
                  className={`p-1 rounded border ${
                    isPicking
                      ? 'bg-amber-500 text-slate-950 border-amber-400'
                      : 'bg-slate-800 hover:bg-slate-700 border-slate-700 text-amber-300'
                  }`}
                >
                  <MapPin className="w-3.5 h-3.5" />
                </button>
                <button
                  type="button"
                  title="Ir para o centro em 3D"
                  onClick={(e) => {
                    e.stopPropagation();
                    onTeleport(Math.round(c.center_x), Math.round(c.center_z));
                  }}
                  className="p-1 rounded bg-slate-800 hover:bg-slate-700 border border-slate-700 text-cyan-300"
                >
                  <Crosshair className="w-3.5 h-3.5" />
                </button>
                <button
                  type="button"
                  title="Remover"
                  onClick={(e) => {
                    e.stopPropagation();
                    removeContinent(c.id);
                  }}
                  className="p-1 rounded bg-slate-800 hover:bg-rose-900/60 border border-slate-700 text-rose-400"
                >
                  <Trash2 className="w-3.5 h-3.5" />
                </button>
              </div>

              {/* Studio Button: Draw Silhouette & Paint Noise Zones */}
              <button
                type="button"
                onClick={(e) => {
                  e.stopPropagation();
                  onEditContinent(c);
                }}
                className="w-full py-1.5 px-2.5 rounded-lg bg-amber-500/15 hover:bg-amber-500/25 border border-amber-400/50 text-amber-200 text-[11px] font-semibold flex items-center justify-between transition"
              >
                <span className="flex items-center gap-1.5">
                  <Brush className="w-3.5 h-3.5 text-amber-300" />
                  Editar Formato &amp; Regiões
                </span>
                {(c.design_res ?? 0) > 0 && (
                  <span className="px-1.5 py-0.5 rounded bg-emerald-500/25 border border-emerald-400/40 text-[9px] font-bold text-emerald-200 uppercase">
                    Personalizado
                  </span>
                )}
              </button>

              {/* Size Slider + Presets */}
              <div className="flex flex-col gap-1">
                <div className="flex items-center justify-between text-[11px]">
                  <span className="text-slate-400">Tamanho (Diâmetro)</span>
                  <span className="font-mono font-semibold text-cyan-300">
                    {Math.round(c.size_blocks).toLocaleString('pt-BR')} blocos
                  </span>
                </div>
                <input
                  type="range"
                  min={1500}
                  max={Math.min(25000, Math.round(worldSizeBlocks * 0.65))}
                  step={250}
                  value={c.size_blocks}
                  onChange={(e) => updateOne(c.id, { size_blocks: Number(e.target.value) })}
                  className="w-full accent-cyan-400"
                />
                <div className="grid grid-cols-4 gap-1">
                  {SIZE_PRESETS.map((p) => (
                    <button
                      key={p.label}
                      type="button"
                      onClick={() => updateOne(c.id, { size_blocks: p.size })}
                      className={`py-0.5 rounded border text-[10px] font-medium ${
                        Math.abs(c.size_blocks - p.size) < 300
                          ? 'bg-cyan-500/20 border-cyan-400 text-cyan-200'
                          : 'bg-slate-800 border-slate-700 text-slate-300 hover:bg-slate-700'
                      }`}
                    >
                      {p.label}
                    </button>
                  ))}
                </div>
              </div>

              <div className="grid grid-cols-2 gap-2 text-[11px]">
                <label className="flex flex-col gap-0.5">
                  <span className="text-slate-400">Clima</span>
                  <select
                    value={c.climate}
                    onChange={(e) => updateOne(c.id, { climate: e.target.value as ContinentClimate })}
                    className="rounded bg-slate-950 border border-slate-700 px-1.5 py-1 text-slate-200"
                  >
                    {CLIMATE_OPTIONS.map((opt) => (
                      <option key={opt.value} value={opt.value}>
                        {opt.label}
                      </option>
                    ))}
                  </select>
                </label>
                <label className="flex flex-col gap-0.5">
                  <span className="text-slate-400">Altura Máx. ({Math.round(c.max_elevation)})</span>
                  <input
                    type="range"
                    min={90}
                    max={Math.max(120, worldMaxY - 12)}
                    step={5}
                    value={c.max_elevation}
                    onChange={(e) => updateOne(c.id, { max_elevation: Number(e.target.value) })}
                    className="mt-1.5 accent-amber-400"
                  />
                </label>
              </div>

              <div className="flex items-center justify-between gap-2 text-[10px] text-slate-400 font-mono">
                <span>Centro: ({Math.round(c.center_x)}, {Math.round(c.center_z)})</span>
                <label className="flex items-center gap-1">
                  Costa:
                  <input
                    type="range"
                    min={0}
                    max={1}
                    step={0.05}
                    value={c.coastline_roughness}
                    onChange={(e) => updateOne(c.id, { coastline_roughness: Number(e.target.value) })}
                    className="w-16 accent-emerald-400"
                  />
                </label>
              </div>

              {/* Per-Continent Rivers */}
              <div className="pt-1.5 border-t border-slate-800/80 flex flex-col gap-1.5 text-[10px]">
                <label className="flex items-center justify-between cursor-pointer text-slate-300 font-medium">
                  <span className="text-sky-300">Rios do Continente</span>
                  <input
                    type="checkbox"
                    checked={c.rivers_enabled ?? true}
                    onChange={(e) => updateOne(c.id, { rivers_enabled: e.target.checked })}
                    className="accent-sky-400"
                  />
                </label>
                {(c.rivers_enabled ?? true) && (
                  <div className="grid grid-cols-3 gap-1.5 text-slate-400">
                    <label className="flex flex-col gap-0.5">
                      <span>Dens. {Number(c.river_density ?? 1.0).toFixed(1)}×</span>
                      <input
                        type="range"
                        min={0.2}
                        max={2.0}
                        step={0.1}
                        value={c.river_density ?? 1.0}
                        onChange={(e) => updateOne(c.id, { river_density: Number(e.target.value) })}
                        className="accent-sky-400"
                      />
                    </label>
                    <label className="flex flex-col gap-0.5">
                      <span>Larg. {Number(c.river_width ?? 1.0).toFixed(1)}×</span>
                      <input
                        type="range"
                        min={0.4}
                        max={2.5}
                        step={0.1}
                        value={c.river_width ?? 1.0}
                        onChange={(e) => updateOne(c.id, { river_width: Number(e.target.value) })}
                        className="accent-sky-400"
                      />
                    </label>
                    <label className="flex flex-col gap-0.5">
                      <span>Prof. {Math.round(c.river_depth ?? 5)}bl</span>
                      <input
                        type="range"
                        min={2}
                        max={18}
                        step={1}
                        value={c.river_depth ?? 5}
                        onChange={(e) => updateOne(c.id, { river_depth: Number(e.target.value) })}
                        className="accent-sky-400"
                      />
                    </label>
                  </div>
                )}
              </div>
            </div>
          );
        })}
      </div>

      {/* Apply Footer */}
      <div className="sticky bottom-0 bg-slate-900/95 pt-2 pb-1 border-t border-slate-800 flex flex-col gap-2">
        <label className="flex items-center gap-2 text-[11px] text-slate-300">
          <input
            type="checkbox"
            checked={clearEdited}
            onChange={(e) => setClearEdited(e.target.checked)}
            className="accent-amber-400"
          />
          Limpar pincéis/edições manuais ao aplicar
        </label>
        <button
          disabled={busy}
          onClick={() => onApply(rules, clearEdited)}
          className="w-full py-2.5 rounded-lg bg-gradient-to-r from-amber-500 to-orange-600 hover:from-amber-400 hover:to-orange-500 disabled:opacity-40 text-slate-950 font-bold shadow-lg transition"
        >
          {busy ? 'Atualizando Mundo...' : 'Aplicar Regras Continentais'}
        </button>
      </div>
    </div>
  );
};
