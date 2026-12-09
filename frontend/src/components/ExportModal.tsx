import React, { useEffect, useState } from 'react';
import { api } from '../api';
import { ExportJobStatus, OreDistributionConfig, UndergroundConfig, WorldConfig } from '../types';
import { ChevronDown, ChevronRight, Download, Layers, Package, Pickaxe, X } from 'lucide-react';

interface ExportModalProps {
  world: WorldConfig;
  centerX: number;
  centerZ: number;
  viewportRadius: number;
  onClose: () => void;
}

const DEFAULT_ORES: OreDistributionConfig = {
  coal: 1.0,
  copper: 1.0,
  iron: 1.0,
  gold: 1.0,
  redstone: 1.0,
  lapis: 1.0,
  diamond: 1.0,
  emerald: 1.0,
};

const ORE_ITEMS: { key: keyof OreDistributionConfig; label: string; color: string }[] = [
  { key: 'coal', label: 'Carvão', color: 'accent-slate-400' },
  { key: 'copper', label: 'Cobre', color: 'accent-orange-400' },
  { key: 'iron', label: 'Ferro', color: 'accent-amber-200' },
  { key: 'gold', label: 'Ouro', color: 'accent-yellow-400' },
  { key: 'redstone', label: 'Redstone', color: 'accent-rose-500' },
  { key: 'lapis', label: 'Lápis', color: 'accent-blue-500' },
  { key: 'diamond', label: 'Diamante', color: 'accent-cyan-400' },
  { key: 'emerald', label: 'Esmeralda', color: 'accent-emerald-400' },
];

export const ExportModal: React.FC<ExportModalProps> = ({
  world,
  centerX,
  centerZ,
  viewportRadius,
  onClose,
}) => {
  const [minX, setMinX] = useState(centerX - 512);
  const [maxX, setMaxX] = useState(centerX + 511);
  const [minZ, setMinZ] = useState(centerZ - 512);
  const [maxZ, setMaxZ] = useState(centerZ + 511);
  const [includeVeg, setIncludeVeg] = useState(true);
  const [includeDatapack, setIncludeDatapack] = useState(true);
  const [showUnderground, setShowUnderground] = useState(true);
  const [underground, setUnderground] = useState<UndergroundConfig>({
    caves_enabled: true,
    cave_density: 0.45,
    surface_openings: true,
    lava_level: Math.max(world.min_y + 2, -54),
    ores_enabled: true,
    ores: { ...DEFAULT_ORES },
  });
  const [job, setJob] = useState<ExportJobStatus | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (!job || job.status !== 'running') return;
    const timer = setInterval(async () => {
      try {
        const st = await api.getExportStatus(job.job_id);
        setJob(st);
      } catch (e) {
        setError(e instanceof Error ? e.message : 'Erro ao checar status');
      }
    }, 800);
    return () => clearInterval(timer);
  }, [job]);

  const setPreset = (halfSpan: number) => {
    setMinX(centerX - halfSpan);
    setMaxX(centerX + halfSpan - 1);
    setMinZ(centerZ - halfSpan);
    setMaxZ(centerZ + halfSpan - 1);
  };

  const regionCount =
    (Math.floor(maxX / 512) - Math.floor(minX / 512) + 1) *
    (Math.floor(maxZ / 512) - Math.floor(minZ / 512) + 1);

  const handleStart = async () => {
    setError(null);
    try {
      const started = await api.startExport(world.id, {
        min_x: minX,
        min_z: minZ,
        max_x: maxX,
        max_z: maxZ,
        include_vegetation: includeVeg,
        include_datapack: includeDatapack,
        underground,
      });
      setJob(started);
    } catch (e) {
      setError(e instanceof Error ? e.message : 'Falha ao iniciar exportação');
    }
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/70 backdrop-blur-sm p-4">
      <div className="w-full max-w-lg max-h-[92vh] overflow-y-auto rounded-xl border border-slate-700 bg-slate-900 shadow-2xl p-5 flex flex-col gap-4">
        <div className="flex items-center justify-between border-b border-slate-800 pb-3">
          <div className="flex items-center gap-2 text-base font-bold text-slate-100">
            <Package className="w-5 h-5 text-emerald-400" />
            Exportar Mapa Minecraft 1.21+ (.mca + .zip)
          </div>
          <button onClick={onClose} className="text-slate-400 hover:text-white">
            <X className="w-5 h-5" />
          </button>
        </div>

        <div className="flex flex-wrap gap-2 text-xs">
          <button
            onClick={() => setPreset(viewportRadius)}
            className="px-2.5 py-1 rounded bg-slate-800 hover:bg-slate-700 border border-slate-700"
          >
            Área Visível ({viewportRadius * 2}×{viewportRadius * 2})
          </button>
          <button
            onClick={() => setPreset(1024)}
            className="px-2.5 py-1 rounded bg-slate-800 hover:bg-slate-700 border border-slate-700"
          >
            2k × 2k (16 regiões)
          </button>
          <button
            onClick={() => setPreset(2560)}
            className="px-2.5 py-1 rounded bg-slate-800 hover:bg-slate-700 border border-slate-700"
          >
            5k × 5k (100 regiões)
          </button>
          <button
            onClick={() => {
              const half = Math.floor(world.size_blocks / 2);
              setMinX(-half);
              setMaxX(half - 1);
              setMinZ(-half);
              setMaxZ(half - 1);
            }}
            className="px-2.5 py-1 rounded bg-amber-950/60 hover:bg-amber-900/60 border border-amber-700/60 text-amber-200"
          >
            Mundo Completo ({world.size_blocks / 1000}k × {world.size_blocks / 1000}k)
          </button>
        </div>

        <div className="grid grid-cols-2 gap-3 text-xs">
          <label className="flex flex-col gap-1">
            <span className="text-slate-400">Min X</span>
            <input
              type="number"
              value={minX}
              onChange={(e) => setMinX(Number(e.target.value))}
              className="rounded bg-slate-950 border border-slate-700 px-2.5 py-1.5 font-mono"
            />
          </label>
          <label className="flex flex-col gap-1">
            <span className="text-slate-400">Max X</span>
            <input
              type="number"
              value={maxX}
              onChange={(e) => setMaxX(Number(e.target.value))}
              className="rounded bg-slate-950 border border-slate-700 px-2.5 py-1.5 font-mono"
            />
          </label>
          <label className="flex flex-col gap-1">
            <span className="text-slate-400">Min Z</span>
            <input
              type="number"
              value={minZ}
              onChange={(e) => setMinZ(Number(e.target.value))}
              className="rounded bg-slate-950 border border-slate-700 px-2.5 py-1.5 font-mono"
            />
          </label>
          <label className="flex flex-col gap-1">
            <span className="text-slate-400">Max Z</span>
            <input
              type="number"
              value={maxZ}
              onChange={(e) => setMaxZ(Number(e.target.value))}
              className="rounded bg-slate-950 border border-slate-700 px-2.5 py-1.5 font-mono"
            />
          </label>
        </div>

        <div className="rounded-lg bg-slate-950/70 border border-slate-800 p-3 text-xs flex flex-col gap-2">
          <div className="flex justify-between text-slate-300">
            <span>Regiões Anvil (.mca de 512×512):</span>
            <span className="font-mono font-semibold text-cyan-300">{Math.max(1, regionCount)} regiões</span>
          </div>
          <label className="flex items-center gap-2 text-slate-300">
            <input
              type="checkbox"
              checked={includeVeg}
              onChange={(e) => setIncludeVeg(e.target.checked)}
              className="accent-emerald-400"
            />
            Gerar árvores 3D, vegetação e biomas nos chunks (.mca)
          </label>
          <label className="flex items-center gap-2 text-slate-300">
            <input
              type="checkbox"
              checked={includeDatapack}
              onChange={(e) => setIncludeDatapack(e.target.checked)}
              className="accent-emerald-400"
            />
            Incluir Datapack 1.21+ (altura {world.min_y} até {world.max_y})
          </label>
        </div>

        {/* Underground 3D Caves & Custom Ores */}
        <div className="rounded-lg border border-slate-800 bg-slate-950/75 overflow-hidden">
          <button
            type="button"
            onClick={() => setShowUnderground((v) => !v)}
            className="w-full px-3 py-2 flex items-center justify-between text-xs font-semibold text-slate-200 hover:bg-slate-900/80"
          >
            <span className="flex items-center gap-1.5">
              <Pickaxe className="w-3.5 h-3.5 text-cyan-400" />
              Subsolo: Cavernas 3D &amp; Minérios
              <span className="text-[10px] font-normal text-slate-400">
                ({underground.caves_enabled ? `Cavernas ${Math.round(underground.cave_density * 100)}%` : 'Sem cavernas'}
                {' • '}
                {underground.ores_enabled ? 'Minérios ativos' : 'Sem minérios'})
              </span>
            </span>
            {showUnderground ? <ChevronDown className="w-4 h-4 text-slate-400" /> : <ChevronRight className="w-4 h-4 text-slate-400" />}
          </button>

          {showUnderground && (
            <div className="px-3 pb-3 pt-1 border-t border-slate-800/80 flex flex-col gap-2.5 text-[11px]">
              <div className="grid grid-cols-2 gap-2">
                <label className="flex items-center gap-2 text-slate-300">
                  <input
                    type="checkbox"
                    checked={underground.caves_enabled}
                    onChange={(e) =>
                      setUnderground((u) => ({ ...u, caves_enabled: e.target.checked }))
                    }
                    className="accent-cyan-400"
                  />
                  Cavernas 3D (4×4×4)
                </label>
                <label className="flex items-center gap-2 text-slate-300">
                  <input
                    type="checkbox"
                    checked={underground.surface_openings}
                    disabled={!underground.caves_enabled}
                    onChange={(e) =>
                      setUnderground((u) => ({ ...u, surface_openings: e.target.checked }))
                    }
                    className="accent-cyan-400"
                  />
                  Entradas na superfície
                </label>
              </div>

              {underground.caves_enabled && (
                <div className="grid grid-cols-2 gap-3 items-center">
                  <label className="flex flex-col gap-0.5 text-slate-300">
                    <div className="flex justify-between">
                      <span>Densidade</span>
                      <span className="font-mono text-cyan-300">
                        {Math.round(underground.cave_density * 100)}%
                      </span>
                    </div>
                    <input
                      type="range"
                      min={0}
                      max={1}
                      step={0.05}
                      value={underground.cave_density}
                      onChange={(e) =>
                        setUnderground((u) => ({ ...u, cave_density: Number(e.target.value) }))
                      }
                      className="accent-cyan-400"
                    />
                  </label>

                  <label className="flex flex-col gap-0.5 text-slate-300">
                    <span>Nível da Lava (Y)</span>
                    <input
                      type="number"
                      min={world.min_y}
                      max={0}
                      value={underground.lava_level}
                      onChange={(e) =>
                        setUnderground((u) => ({ ...u, lava_level: Number(e.target.value) }))
                      }
                      className="rounded bg-slate-900 border border-slate-700 px-2 py-0.5 font-mono text-xs text-amber-300"
                    />
                  </label>
                </div>
              )}

              <div className="pt-1 border-t border-slate-800/80 flex items-center justify-between gap-2">
                <label className="flex items-center gap-2 text-slate-200 font-medium">
                  <input
                    type="checkbox"
                    checked={underground.ores_enabled}
                    onChange={(e) =>
                      setUnderground((u) => ({ ...u, ores_enabled: e.target.checked }))
                    }
                    className="accent-emerald-400"
                  />
                  <Layers className="w-3 h-3 text-emerald-400" /> Minérios
                </label>
                {underground.ores_enabled && (
                  <div className="flex items-center gap-1">
                    {[
                      { label: 'Escasso 0.5×', mult: 0.5 },
                      { label: 'Vanilla 1×', mult: 1.0 },
                      { label: 'Rico 2×', mult: 2.0 },
                    ].map((preset) => (
                      <button
                        key={preset.label}
                        type="button"
                        onClick={() =>
                          setUnderground((u) => ({
                            ...u,
                            ores: {
                              coal: preset.mult,
                              copper: preset.mult,
                              iron: preset.mult,
                              gold: preset.mult,
                              redstone: preset.mult,
                              lapis: preset.mult,
                              diamond: preset.mult,
                              emerald: preset.mult,
                            },
                          }))
                        }
                        className="px-1.5 py-0.5 rounded bg-slate-800 hover:bg-slate-700 border border-slate-700 text-[10px] text-slate-300"
                      >
                        {preset.label}
                      </button>
                    ))}
                  </div>
                )}
              </div>

              {underground.ores_enabled && (
                <div className="grid grid-cols-2 sm:grid-cols-4 gap-x-2.5 gap-y-1.5">
                  {ORE_ITEMS.map((ore) => {
                    const val = underground.ores[ore.key];
                    return (
                      <label key={ore.key} className="flex flex-col gap-0.5 text-slate-300">
                        <div className="flex justify-between text-[10px]">
                          <span>{ore.label}</span>
                          <span className="font-mono text-slate-200">{val.toFixed(1)}×</span>
                        </div>
                        <input
                          type="range"
                          min={0}
                          max={3}
                          step={0.1}
                          value={val}
                          onChange={(e) =>
                            setUnderground((u) => ({
                              ...u,
                              ores: { ...u.ores, [ore.key]: Number(e.target.value) },
                            }))
                          }
                          className={ore.color}
                        />
                      </label>
                    );
                  })}
                </div>
              )}
            </div>
          )}
        </div>

        {error && (
          <div className="rounded bg-rose-950/60 border border-rose-700 px-3 py-2 text-xs text-rose-200">
            {error}
          </div>
        )}

        {job && (
          <div className="flex flex-col gap-2 rounded-lg bg-slate-950 border border-slate-800 p-3 text-xs">
            <div className="flex justify-between">
              <span className="text-slate-300">
                Status:{' '}
                <b className={job.status === 'completed' ? 'text-emerald-400' : 'text-cyan-300'}>
                  {job.status === 'running'
                    ? `Gerando Anvil (${job.completed_regions}/${job.total_regions})`
                    : job.status === 'completed'
                    ? 'Concluído!'
                    : 'Falhou'}
                </b>
              </span>
              <span className="font-mono">{Math.round(job.progress * 100)}%</span>
            </div>
            <div className="w-full h-2 rounded-full bg-slate-800 overflow-hidden">
              <div
                className="h-full bg-emerald-500 transition-all"
                style={{ width: `${Math.round(job.progress * 100)}%` }}
              />
            </div>
            {job.status === 'completed' && job.download_url && (
              <a
                href={job.download_url}
                download
                className="mt-1 flex items-center justify-center gap-2 py-2 rounded-lg bg-emerald-600 hover:bg-emerald-500 text-white font-semibold"
              >
                <Download className="w-4 h-4" />
                Baixar Mundo (.zip)
                {job.file_size_bytes
                  ? ` (${(job.file_size_bytes / (1024 * 1024)).toFixed(2)} MB)`
                  : ''}
              </a>
            )}
            {job.error && <span className="text-rose-400">{job.error}</span>}
          </div>
        )}

        <div className="flex justify-end gap-2">
          <button
            onClick={onClose}
            className="px-4 py-2 rounded-lg bg-slate-800 hover:bg-slate-700 text-xs font-medium"
          >
            Fechar
          </button>
          <button
            onClick={handleStart}
            disabled={job?.status === 'running'}
            className="px-4 py-2 rounded-lg bg-emerald-600 hover:bg-emerald-500 disabled:opacity-40 text-xs font-semibold text-white"
          >
            Gerar Pacote .zip
          </button>
        </div>
      </div>
    </div>
  );
};
