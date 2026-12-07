import React, { useCallback, useEffect, useState } from 'react';
import { api } from './api';
import { AreaOpPanel } from './components/AreaOpPanel';
import { BrushPanel } from './components/BrushPanel';
import { ExportModal } from './components/ExportModal';
import { NewWorldModal } from './components/NewWorldModal';
import { Viewport3D } from './components/Viewport3D';
import { WorldMinimap } from './components/WorldMinimap';
import {
  AreaOperationRequest,
  BIOMES,
  BrushTool,
  EditorMode,
  FalloffCurve,
  NoiseType,
  OverviewResponse,
  SelectionShape,
  ViewLayer,
  ViewportGridResponse,
  WorldConfig,
} from './types';
import {
  Compass,
  Download,
  Layers,
  MousePointer,
  Paintbrush,
  Plus,
  Redo2,
  Scissors,
  Trees,
  Undo2,
} from 'lucide-react';

export default function App() {
  const [worlds, setWorlds] = useState<WorldConfig[]>([]);
  const [activeWorld, setActiveWorld] = useState<WorldConfig | null>(null);
  const [overview, setOverview] = useState<OverviewResponse | null>(null);
  const [grid, setGrid] = useState<ViewportGridResponse | null>(null);

  const [centerX, setCenterX] = useState(0);
  const [centerZ, setCenterZ] = useState(0);
  const [viewportRadius, setViewportRadius] = useState(320);
  const [lodStep, setLodStep] = useState(2);

  const [viewLayer, setViewLayer] = useState<ViewLayer>('biome');
  const [showVegetation, setShowVegetation] = useState(true);
  const [editorMode, setEditorMode] = useState<EditorMode>('select_rect');
  const [activeTab, setActiveTab] = useState<'area' | 'brush'>('area');

  // Area Selection & Height Limit Preview
  const [selection, setSelection] = useState<SelectionShape | null>(null);
  const [maxHeightPreview, setMaxHeightPreview] = useState<number | null>(118);

  // Brush state
  const [brushTool, setBrushTool] = useState<BrushTool>('raise');
  const [brushRadius, setBrushRadius] = useState(28);
  const [brushStrength, setBrushStrength] = useState(4.0);
  const [brushFalloff, setBrushFalloff] = useState<FalloffCurve>('smooth');
  const [enableBrushMax, setEnableBrushMax] = useState(false);
  const [brushMaxLimit, setBrushMaxLimit] = useState(120);
  const [paintValue, setPaintValue] = useState(0.8);
  const [paintBiome, setPaintBiome] = useState('cherry_grove');
  const [paintMaterial, setPaintMaterial] = useState('grass_block');
  const [brushNoiseType, setBrushNoiseType] = useState<NoiseType>('ridged');

  // Modals & Status
  const [showExport, setShowExport] = useState(false);
  const [showNewWorld, setShowNewWorld] = useState(false);
  const [busy, setBusy] = useState(false);
  const [statusMsg, setStatusMsg] = useState('Pronto');
  const [cursorInfo, setCursorInfo] = useState<{ x: number; y: number; z: number; biome: string } | null>(null);

  const refreshWorldData = useCallback(
    async (worldId: string, cx = centerX, cz = centerZ, rad = viewportRadius, step = lodStep) => {
      const [ov, vp] = await Promise.all([
        api.getOverview(worldId, 240),
        api.getViewport(worldId, cx, cz, rad, step),
      ]);
      setOverview(ov);
      setGrid(vp);
    },
    [centerX, centerZ, viewportRadius, lodStep]
  );

  // Initial load
  useEffect(() => {
    (async () => {
      try {
        const list = await api.listWorlds();
        setWorlds(list);
        if (list.length > 0) {
          setActiveWorld(list[0]);
          await refreshWorldData(list[0].id, 0, 0, 320, 2);
        }
      } catch (e) {
        setStatusMsg(`Erro ao conectar no motor Rust: ${e instanceof Error ? e.message : e}`);
      }
    })();
  }, []);

  // Reload viewport when camera teleport/LOD changes
  const loadViewport = useCallback(
    async (cx: number, cz: number, rad = viewportRadius, step = lodStep) => {
      if (!activeWorld) return;
      setCenterX(cx);
      setCenterZ(cz);
      setViewportRadius(rad);
      setLodStep(step);
      const vp = await api.getViewport(activeWorld.id, cx, cz, rad, step);
      setGrid(vp);
    },
    [activeWorld, viewportRadius, lodStep]
  );

  const handleApplyAreaOp = async (req: AreaOperationRequest) => {
    if (!activeWorld) return;
    setBusy(true);
    setStatusMsg('Aplicando seleção, limite de altura, ruído e suavização de bordas...');
    try {
      const res = await api.applyAreaOp(activeWorld.id, req);
      await refreshWorldData(activeWorld.id);
      setStatusMsg(`Operação aplicada! ${res.modified_tiles} tile(s) 512×512 atualizado(s).`);
    } catch (e) {
      setStatusMsg(`Erro: ${e instanceof Error ? e.message : e}`);
    } finally {
      setBusy(false);
    }
  };

  const handleBrushStroke = useCallback(
    async (wx: number, wz: number, targetHeight: number) => {
      if (!activeWorld) return;
      try {
        await api.applyBrush(activeWorld.id, {
          tool: brushTool,
          x: wx,
          z: wz,
          radius: brushRadius,
          strength: brushStrength,
          falloff: brushFalloff,
          target_height: targetHeight,
          max_height_limit: enableBrushMax ? brushMaxLimit : null,
          value: paintValue,
          biome: paintBiome,
          material: paintMaterial,
          noise:
            brushTool === 'noise'
              ? {
                  noise_type: brushNoiseType,
                  seed: activeWorld.seed,
                  scale: 64,
                  octaves: 4,
                  lacunarity: 2.0,
                  persistence: 0.5,
                  amplitude: 10,
                  offset: 0,
                  domain_warp: 12,
                  blend_mode: 'add',
                }
              : null,
        });
        const vp = await api.getViewport(activeWorld.id, centerX, centerZ, viewportRadius, lodStep);
        setGrid(vp);
      } catch (e) {
        setStatusMsg(`Erro pincel: ${e instanceof Error ? e.message : e}`);
      }
    },
    [
      activeWorld,
      brushTool,
      brushRadius,
      brushStrength,
      brushFalloff,
      enableBrushMax,
      brushMaxLimit,
      paintValue,
      paintBiome,
      paintMaterial,
      brushNoiseType,
      centerX,
      centerZ,
      viewportRadius,
      lodStep,
    ]
  );

  const handleUndo = async () => {
    if (!activeWorld) return;
    const res = await api.undo(activeWorld.id);
    if (res.changed) {
      await refreshWorldData(activeWorld.id);
      setStatusMsg('Ação desfeita (Undo).');
    }
  };

  const handleRedo = async () => {
    if (!activeWorld) return;
    const res = await api.redo(activeWorld.id);
    if (res.changed) {
      await refreshWorldData(activeWorld.id);
      setStatusMsg('Ação refeita (Redo).');
    }
  };

  const handleCreateWorld = async (payload: {
    name: string;
    seed: number;
    size_blocks: number;
    min_y: number;
    max_y: number;
    sea_level: number;
  }) => {
    const created = await api.createWorld(payload);
    setWorlds((prev) => [...prev, created]);
    setActiveWorld(created);
    setSelection(null);
    setCenterX(0);
    setCenterZ(0);
    await refreshWorldData(created.id, 0, 0, viewportRadius, lodStep);
    setStatusMsg(`Mundo '${created.name}' (${created.size_blocks / 1000}k) criado!`);
  };

  return (
    <div className="flex flex-col h-screen w-screen bg-slate-950 text-slate-100 overflow-hidden">
      {/* Top Studio Header */}
      <header className="h-12 shrink-0 border-b border-slate-800 bg-slate-900/95 px-3 flex items-center justify-between gap-3">
        <div className="flex items-center gap-3">
          <div className="flex items-center gap-2 font-bold tracking-tight text-sm text-white">
            <span className="h-6 w-6 rounded bg-gradient-to-br from-cyan-400 to-emerald-500 flex items-center justify-center text-slate-950 font-black">
              TF
            </span>
            TerraForge MC <span className="text-[11px] font-normal text-cyan-400">2.0 Studio</span>
          </div>

          <select
            value={activeWorld?.id ?? ''}
            onChange={async (e) => {
              const found = worlds.find((w) => w.id === e.target.value);
              if (found) {
                setActiveWorld(found);
                setSelection(null);
                await refreshWorldData(found.id, 0, 0, viewportRadius, lodStep);
              }
            }}
            className="rounded bg-slate-950 border border-slate-700 px-2.5 py-1 text-xs text-slate-200"
          >
            {worlds.map((w) => (
              <option key={w.id} value={w.id}>
                {w.name} ({w.size_blocks / 1000}k × {w.size_blocks / 1000}k)
              </option>
            ))}
          </select>

          <button
            onClick={() => setShowNewWorld(true)}
            className="flex items-center gap-1 px-2.5 py-1 rounded bg-slate-800 hover:bg-slate-700 border border-slate-700 text-xs"
          >
            <Plus className="w-3.5 h-3.5" /> Novo Mundo
          </button>
        </div>

        {/* Center Mode Switcher */}
        <div className="flex items-center gap-1 bg-slate-950 p-1 rounded-lg border border-slate-800 text-xs">
          <button
            onClick={() => setEditorMode('navigate')}
            className={`flex items-center gap-1.5 px-2.5 py-1 rounded ${
              editorMode === 'navigate'
                ? 'bg-slate-700 text-white'
                : 'text-slate-400 hover:text-slate-200'
            }`}
          >
            <MousePointer className="w-3.5 h-3.5" /> Câmera
          </button>
          <button
            onClick={() => {
              setActiveTab('area');
              if (!editorMode.startsWith('select_')) setEditorMode('select_rect');
            }}
            className={`flex items-center gap-1.5 px-2.5 py-1 rounded ${
              editorMode.startsWith('select_')
                ? 'bg-cyan-600 text-white'
                : 'text-slate-400 hover:text-slate-200'
            }`}
          >
            <Scissors className="w-3.5 h-3.5" /> Seleção & Ruído
          </button>
          <button
            onClick={() => {
              setActiveTab('brush');
              setEditorMode('brush');
            }}
            className={`flex items-center gap-1.5 px-2.5 py-1 rounded ${
              editorMode === 'brush'
                ? 'bg-sky-600 text-white'
                : 'text-slate-400 hover:text-slate-200'
            }`}
          >
            <Paintbrush className="w-3.5 h-3.5" /> Pincel 3D
          </button>
        </div>

        {/* Right Actions */}
        <div className="flex items-center gap-2">
          <button
            onClick={handleUndo}
            title="Desfazer"
            className="p-1.5 rounded bg-slate-800 hover:bg-slate-700 border border-slate-700 text-slate-200"
          >
            <Undo2 className="w-4 h-4" />
          </button>
          <button
            onClick={handleRedo}
            title="Refazer"
            className="p-1.5 rounded bg-slate-800 hover:bg-slate-700 border border-slate-700 text-slate-200"
          >
            <Redo2 className="w-4 h-4" />
          </button>
          <button
            onClick={() => setShowExport(true)}
            disabled={!activeWorld}
            className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-emerald-600 hover:bg-emerald-500 text-xs font-semibold text-white"
          >
            <Download className="w-3.5 h-3.5" /> Exportar .mca (.zip)
          </button>
        </div>
      </header>

      {/* Main Workspace */}
      <div className="flex-1 flex min-h-0">
        {/* Left Sidebar: 50k Minimap + View Layers + LOD */}
        <aside className="w-72 shrink-0 border-r border-slate-800 bg-slate-900/70 p-3 flex flex-col gap-3 overflow-y-auto">
          <WorldMinimap
            overview={overview}
            viewLayer={viewLayer}
            cameraCenterX={centerX}
            cameraCenterZ={centerZ}
            viewportRadius={viewportRadius}
            onTeleport={(wx, wz) => loadViewport(wx, wz)}
          />

          {/* Visualization Layers */}
          <div className="rounded-lg border border-slate-800 bg-slate-900/90 p-2.5 flex flex-col gap-2 text-xs">
            <span className="font-semibold text-slate-200 flex items-center gap-1.5">
              <Layers className="w-3.5 h-3.5 text-cyan-400" /> Camada de Visualização
            </span>
            <div className="grid grid-cols-2 gap-1.5">
              {(
                [
                  ['biome', 'Biomas'],
                  ['elevation', 'Relevo (Y)'],
                  ['temperature', 'Temperatura'],
                  ['moisture', 'Umidade'],
                  ['vegetation', 'Vegetação'],
                  ['slope', 'Inclinação'],
                ] as [ViewLayer, string][]
              ).map(([id, label]) => (
                <button
                  key={id}
                  onClick={() => setViewLayer(id)}
                  className={`px-2 py-1 rounded border text-[11px] transition ${
                    viewLayer === id
                      ? 'bg-cyan-500/20 border-cyan-400 text-cyan-200'
                      : 'bg-slate-800 border-slate-700 text-slate-300 hover:bg-slate-700'
                  }`}
                >
                  {label}
                </button>
              ))}
            </div>
            <label className="flex items-center gap-2 pt-1 text-[11px] text-slate-300">
              <input
                type="checkbox"
                checked={showVegetation}
                onChange={(e) => setShowVegetation(e.target.checked)}
                className="accent-emerald-400"
              />
              <Trees className="w-3.5 h-3.5 text-emerald-400" /> Prévia 3D de Árvores
            </label>
          </div>

          {/* 3D Streaming / LOD Controls */}
          <div className="rounded-lg border border-slate-800 bg-slate-900/90 p-2.5 flex flex-col gap-2 text-xs">
            <span className="font-semibold text-slate-200 flex items-center gap-1.5">
              <Compass className="w-3.5 h-3.5 text-amber-400" /> Streaming 3D (LOD)
            </span>
            <div className="grid grid-cols-2 gap-2">
              <label className="flex flex-col gap-1">
                <span className="text-[11px] text-slate-400">Janela Local</span>
                <select
                  value={viewportRadius}
                  onChange={(e) => {
                    const r = Number(e.target.value);
                    const autoStep = r <= 256 ? 1 : r <= 512 ? 2 : r <= 1024 ? 4 : 8;
                    loadViewport(centerX, centerZ, r, autoStep);
                  }}
                  className="rounded bg-slate-950 border border-slate-700 px-2 py-1 text-[11px]"
                >
                  <option value={160}>320×320 (1:1)</option>
                  <option value={320}>640×640 (LOD 2)</option>
                  <option value={640}>1280×1280 (LOD 4)</option>
                  <option value={1536}>3072×3072 (LOD 8)</option>
                </select>
              </label>
              <label className="flex flex-col gap-1">
                <span className="text-[11px] text-slate-400">Passo (Blocos)</span>
                <select
                  value={lodStep}
                  onChange={(e) => loadViewport(centerX, centerZ, viewportRadius, Number(e.target.value))}
                  className="rounded bg-slate-950 border border-slate-700 px-2 py-1 text-[11px]"
                >
                  <option value={1}>1 bloco (Máx)</option>
                  <option value={2}>2 blocos</option>
                  <option value={4}>4 blocos</option>
                  <option value={8}>8 blocos</option>
                </select>
              </label>
            </div>

            <div className="grid grid-cols-2 gap-1.5 pt-1">
              <input
                type="number"
                value={centerX}
                onChange={(e) => setCenterX(Number(e.target.value))}
                placeholder="X"
                className="rounded bg-slate-950 border border-slate-700 px-2 py-1 font-mono text-[11px]"
              />
              <input
                type="number"
                value={centerZ}
                onChange={(e) => setCenterZ(Number(e.target.value))}
                placeholder="Z"
                className="rounded bg-slate-950 border border-slate-700 px-2 py-1 font-mono text-[11px]"
              />
            </div>
            <button
              onClick={() => loadViewport(centerX, centerZ, viewportRadius, lodStep)}
              className="py-1 rounded bg-slate-800 hover:bg-slate-700 border border-slate-700 text-[11px]"
            >
              Ir para Coordenada (X, Z)
            </button>
          </div>
        </aside>

        {/* Center 3D WebGL Viewport */}
        <main className="flex-1 relative min-w-0">
          <Viewport3D
            grid={grid}
            viewLayer={viewLayer}
            editorMode={editorMode}
            brushRadius={brushRadius}
            selection={selection}
            maxHeightPreview={maxHeightPreview}
            showVegetation={showVegetation}
            onSelectionChange={setSelection}
            onBrushStroke={handleBrushStroke}
            onCursorMove={(x, y, z, bId) => {
              const b = BIOMES[bId]?.label ?? 'Desconhecido';
              setCursorInfo({ x: Math.round(x), y: Math.round(y), z: Math.round(z), biome: b });
            }}
          />
        </main>

        {/* Right Inspector: Area Operations (Selection + Height Limit + Noise + Edge Smooth) & Brushes */}
        <aside className="w-80 shrink-0 border-l border-slate-800 bg-slate-900/70 flex flex-col min-h-0">
          <div className="grid grid-cols-2 border-b border-slate-800 text-xs font-semibold">
            <button
              onClick={() => {
                setActiveTab('area');
                if (!editorMode.startsWith('select_')) setEditorMode('select_rect');
              }}
              className={`py-2.5 border-b-2 transition ${
                activeTab === 'area'
                  ? 'border-cyan-400 text-cyan-300 bg-slate-900'
                  : 'border-transparent text-slate-400 hover:text-slate-200'
              }`}
            >
              Área + Altura + Ruído
            </button>
            <button
              onClick={() => {
                setActiveTab('brush');
                setEditorMode('brush');
              }}
              className={`py-2.5 border-b-2 transition ${
                activeTab === 'brush'
                  ? 'border-sky-400 text-sky-300 bg-slate-900'
                  : 'border-transparent text-slate-400 hover:text-slate-200'
              }`}
            >
              Pincéis 3D
            </button>
          </div>

          <div className="flex-1 overflow-y-auto p-3">
            {activeTab === 'area' ? (
              <AreaOpPanel
                editorMode={editorMode}
                setEditorMode={setEditorMode}
                selection={selection}
                setSelection={setSelection}
                maxHeightPreview={maxHeightPreview}
                setMaxHeightPreview={setMaxHeightPreview}
                busy={busy}
                onApplyAreaOp={handleApplyAreaOp}
                worldMinY={activeWorld?.min_y ?? -64}
                worldMaxY={activeWorld?.max_y ?? 384}
              />
            ) : (
              <BrushPanel
                tool={brushTool}
                setTool={setBrushTool}
                radius={brushRadius}
                setRadius={setBrushRadius}
                strength={brushStrength}
                setStrength={setBrushStrength}
                falloff={brushFalloff}
                setFalloff={setBrushFalloff}
                enableMaxLimit={enableBrushMax}
                setEnableMaxLimit={setEnableBrushMax}
                maxLimit={brushMaxLimit}
                setMaxLimit={setBrushMaxLimit}
                paintValue={paintValue}
                setPaintValue={setPaintValue}
                paintBiome={paintBiome}
                setPaintBiome={setPaintBiome}
                paintMaterial={paintMaterial}
                setPaintMaterial={setPaintMaterial}
                noiseType={brushNoiseType}
                setNoiseType={setBrushNoiseType}
              />
            )}
          </div>
        </aside>
      </div>

      {/* Bottom Status Bar */}
      <footer className="h-7 shrink-0 border-t border-slate-800 bg-slate-900 px-3 flex items-center justify-between text-[11px] text-slate-400">
        <span>{statusMsg}</span>
        {cursorInfo && (
          <span className="font-mono text-slate-300">
            Bloco ({cursorInfo.x}, {cursorInfo.y}, {cursorInfo.z}) • Bioma: <b className="text-emerald-300">{cursorInfo.biome}</b>
          </span>
        )}
      </footer>

      {showExport && activeWorld && (
        <ExportModal
          world={activeWorld}
          centerX={centerX}
          centerZ={centerZ}
          viewportRadius={viewportRadius}
          onClose={() => setShowExport(false)}
        />
      )}

      {showNewWorld && (
        <NewWorldModal
          onClose={() => setShowNewWorld(false)}
          onCreate={handleCreateWorld}
        />
      )}
    </div>
  );
}
