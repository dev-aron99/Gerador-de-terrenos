import React, { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { api } from './api';
import { AreaOpPanel } from './components/AreaOpPanel';
import { BiomeRulesPanel } from './components/BiomeRulesPanel';
import { BrushPanel } from './components/BrushPanel';
import { ContinentsPanel } from './components/ContinentsPanel';
import { ContinentStudioModal } from './components/ContinentStudioModal';
import { ExportModal } from './components/ExportModal';
import { NewWorldModal } from './components/NewWorldModal';
import { ShortcutsModal } from './components/ShortcutsModal';
import { Viewport3D } from './components/Viewport3D';
import { WorldMap2D } from './components/WorldMap2D';
import { WorldMinimap } from './components/WorldMinimap';
import {
  AreaOperationRequest,
  BIOMES,
  BiomeGenerationRules,
  BrushTool,
  ContinentalRulesConfig,
  EditorMode,
  FalloffCurve,
  MainViewMode,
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
  Globe,
  Grid,
  HelpCircle,
  Layers,
  Map as MapIcon,
  Mountain,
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
  const [viewportRadius, setViewportRadius] = useState(256);
  const [lodStep, setLodStep] = useState(2);
  const [viewportLoading, setViewportLoading] = useState(false);

  const [mainView, setMainView] = useState<MainViewMode>('local_3d');
  const [worldVerticalScale, setWorldVerticalScale] = useState(1);
  const [viewLayer, setViewLayer] = useState<ViewLayer>('biome');
  const [showVegetation, setShowVegetation] = useState(true);
  const [showWireframe, setShowWireframe] = useState(false);
  const [spacePanning, setSpacePanning] = useState(false);
  const [focusTrigger, setFocusTrigger] = useState(0);
  const [applyTrigger, setApplyTrigger] = useState(0);
  const [editorMode, setEditorMode] = useState<EditorMode>('select_rect');
  const [activeTab, setActiveTab] = useState<'area' | 'brush' | 'continents' | 'biomes'>('area');

  // Continental rules state
  const [draftRules, setDraftRules] = useState<ContinentalRulesConfig>({
    enabled: false,
    ocean_margin: 1800,
    continents: [],
  });
  const [draftBiomeRules, setDraftBiomeRules] = useState<BiomeGenerationRules>({});
  const [selectedContinentId, setSelectedContinentId] = useState<string | null>(null);
  const [pickingContinentId, setPickingContinentId] = useState<string | null>(null);
  const [editingContinentId, setEditingContinentId] = useState<string | null>(null);

  const viewportAbortRef = useRef<AbortController | null>(null);
  const brushInFlightRef = useRef(false);
  const pendingBrushRef = useRef<{ wx: number; wz: number; targetHeight: number } | null>(null);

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
  const [showShortcuts, setShowShortcuts] = useState(false);
  const [busy, setBusy] = useState(false);
  const [statusMsg, setStatusMsg] = useState('Pronto');
  const [cursorInfo, setCursorInfo] = useState<{ x: number; y: number; z: number; biome: string } | null>(null);

  const refreshWorldData = useCallback(
    async (worldId: string, cx = centerX, cz = centerZ, rad = viewportRadius, step = lodStep) => {
      const [ov, vp] = await Promise.all([
        api.getOverview(worldId, 360),
        api.getViewport(worldId, cx, cz, rad, step),
      ]);
      setOverview(ov);
      setGrid(vp);
    },
    [centerX, centerZ, viewportRadius, lodStep]
  );

  // Full 50k x 50k 3D grid derived directly from cached overview
  const world3dGrid = useMemo<ViewportGridResponse | null>(() => {
    if (!overview || !activeWorld) return null;
    const half = overview.size_blocks * 0.5;
    const firstSampleOffset = overview.blocks_per_cell * 0.5;
    return {
      origin_x: -half + firstSampleOffset,
      origin_z: -half + firstSampleOffset,
      step: overview.blocks_per_cell,
      width: overview.grid_size,
      depth: overview.grid_size,
      min_y: activeWorld.min_y,
      max_y: activeWorld.max_y,
      sea_level: overview.sea_level,
      heights: overview.heights,
      temperatures: overview.temperatures,
      moistures: overview.moistures,
      vegetation: overview.vegetation,
      biomes: overview.biomes,
      materials: overview.vegetation,
    };
  }, [overview, activeWorld]);

  // Initial load
  useEffect(() => {
    (async () => {
      try {
        const list = await api.listWorlds();
        setWorlds(list);
        if (list.length > 0) {
          setActiveWorld(list[0]);
          setDraftRules(
            list[0].continental_rules ?? { enabled: false, ocean_margin: 1800, continents: [] }
          );
          setDraftBiomeRules(list[0].biome_rules ?? {});
          await refreshWorldData(list[0].id, 0, 0, 256, 2);
        }
      } catch (e) {
        setStatusMsg(`Erro ao conectar no motor Rust: ${e instanceof Error ? e.message : e}`);
      }
    })();
  }, []);

  // Reload viewport when camera teleport/LOD changes (cancelling superseded in-flight requests)
  const loadViewport = useCallback(
    async (cx: number, cz: number, rad = viewportRadius, step = lodStep) => {
      if (!activeWorld) return;
      viewportAbortRef.current?.abort();
      const ctrl = new AbortController();
      viewportAbortRef.current = ctrl;

      setCenterX(cx);
      setCenterZ(cz);
      setViewportRadius(rad);
      setLodStep(step);
      setViewportLoading(true);
      try {
        const vp = await api.getViewport(activeWorld.id, cx, cz, rad, step, ctrl.signal);
        setGrid(vp);
      } catch (e) {
        if ((e as Error)?.name !== 'AbortError') {
          setStatusMsg(`Erro 3D: ${e instanceof Error ? e.message : e}`);
        }
      } finally {
        if (viewportAbortRef.current === ctrl) {
          setViewportLoading(false);
        }
      }
    },
    [activeWorld, viewportRadius, lodStep]
  );

  const handleApplyContinents = async (rules: ContinentalRulesConfig, clearEdited: boolean) => {
    if (!activeWorld) return;
    setBusy(true);
    setStatusMsg('Aplicando regras continentais no mapa 50k...');
    try {
      const updated = await api.updateContinents(activeWorld.id, rules, clearEdited);
      setActiveWorld(updated);
      setWorlds((prev) => prev.map((w) => (w.id === updated.id ? updated : w)));
      setDraftRules(updated.continental_rules);
      setPickingContinentId(null);
      await refreshWorldData(updated.id);
      setStatusMsg(
        updated.continental_rules.enabled
          ? `Regras continentais aplicadas (${updated.continental_rules.continents.length} continentes).`
          : 'Modo continental desativado (geração procedural livre).'
      );
    } catch (e) {
      setStatusMsg(`Erro continentes: ${e instanceof Error ? e.message : e}`);
    } finally {
      setBusy(false);
    }
  };

  const handleApplyBiomeRules = async (rules: BiomeGenerationRules) => {
    if (!activeWorld) return;
    setBusy(true);
    setStatusMsg('Aplicando regras de formação dos biomas...');
    try {
      const updated = await api.updateBiomeRules(activeWorld.id, rules);
      setActiveWorld(updated);
      setWorlds((prev) => prev.map((world) => (world.id === updated.id ? updated : world)));
      setDraftBiomeRules(updated.biome_rules);
      await refreshWorldData(updated.id);
      setStatusMsg('Regras dos biomas aplicadas ao terreno procedural.');
    } catch (e) {
      setStatusMsg(`Erro nas regras dos biomas: ${e instanceof Error ? e.message : e}`);
    } finally {
      setBusy(false);
    }
  };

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
      if (brushInFlightRef.current) {
        pendingBrushRef.current = { wx, wz, targetHeight };
        return;
      }
      brushInFlightRef.current = true;
      try {
        let cur: { wx: number; wz: number; targetHeight: number } | null = { wx, wz, targetHeight };
        while (cur) {
          pendingBrushRef.current = null;
          await api.applyBrush(activeWorld.id, {
            tool: brushTool,
            x: cur.wx,
            z: cur.wz,
            radius: brushRadius,
            strength: brushStrength,
            falloff: brushFalloff,
            target_height: cur.targetHeight,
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
          cur = pendingBrushRef.current;
        }
      } catch (e) {
        setStatusMsg(`Erro pincel: ${e instanceof Error ? e.message : e}`);
      } finally {
        brushInFlightRef.current = false;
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

  const handleDiveToLocal = useCallback(
    (wx: number, wz: number) => {
      setMainView('local_3d');
      loadViewport(wx, wz);
      setStatusMsg(`Focado em 3D Local em (${wx}, ${wz}).`);
    },
    [loadViewport]
  );

  // Global Keyboard Shortcuts (tools, layers, Space+drag pan, brush size, undo/redo, full-map toggle)
  useEffect(() => {
    const layers: ViewLayer[] = ['biome', 'elevation', 'temperature', 'moisture', 'vegetation', 'slope'];
    const onKeyDown = (e: KeyboardEvent) => {
      const tag = document.activeElement?.tagName;
      const inInput = tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT';

      if (e.key === 'Escape') {
        if (inInput) (document.activeElement as HTMLElement)?.blur();
        setSelection(null);
        setPickingContinentId(null);
        setShowShortcuts(false);
        return;
      }

      if (inInput) return;

      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'z') {
        e.preventDefault();
        if (e.shiftKey) handleRedo();
        else handleUndo();
        return;
      }
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'y') {
        e.preventDefault();
        handleRedo();
        return;
      }

      if (e.code === 'Space') {
        e.preventDefault();
        setSpacePanning(true);
        return;
      }

      const k = e.key.toLowerCase();
      if (k >= '1' && k <= '6') {
        setViewLayer(layers[Number(k) - 1]);
      } else if (k === 'v') {
        setEditorMode('navigate');
      } else if (k === 'r') {
        setActiveTab('area');
        setEditorMode('select_rect');
      } else if (k === 'c') {
        setActiveTab('area');
        setEditorMode('select_circle');
      } else if (k === 'p') {
        setActiveTab('area');
        setEditorMode('select_polygon');
      } else if (k === 'b') {
        setActiveTab('brush');
        setEditorMode('brush');
      } else if (k === 'k') {
        setActiveTab('continents');
      } else if (k === '[') {
        setBrushRadius((r) => Math.max(4, r - 4));
      } else if (k === ']') {
        setBrushRadius((r) => Math.min(256, r + 4));
      } else if (k === 'f') {
        setFocusTrigger((n) => n + 1);
      } else if (k === 'g') {
        setShowWireframe((v) => !v);
      } else if (k === 't') {
        setShowVegetation((v) => !v);
      } else if (k === 'h' || e.key === '?') {
        setShowShortcuts((v) => !v);
      } else if (k === 'm' || e.key === 'Tab') {
        e.preventDefault();
        setMainView((prev) =>
          prev === 'local_3d' ? 'world_3d' : prev === 'world_3d' ? 'world_2d' : 'local_3d'
        );
      } else if (e.key === 'Enter' && activeTab === 'area' && selection && !busy) {
        setApplyTrigger((n) => n + 1);
      }
    };

    const onKeyUp = (e: KeyboardEvent) => {
      if (e.code === 'Space') {
        setSpacePanning(false);
      }
    };
    const onBlur = () => setSpacePanning(false);

    window.addEventListener('keydown', onKeyDown);
    window.addEventListener('keyup', onKeyUp);
    window.addEventListener('blur', onBlur);
    return () => {
      window.removeEventListener('keydown', onKeyDown);
      window.removeEventListener('keyup', onKeyUp);
      window.removeEventListener('blur', onBlur);
    };
  }, [activeTab, selection, busy, activeWorld]);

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
    setDraftBiomeRules(created.biome_rules ?? {});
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
                setDraftRules(
                  found.continental_rules ?? { enabled: false, ocean_margin: 1800, continents: [] }
                );
                setDraftBiomeRules(found.biome_rules ?? {});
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

        {/* Main View + Tool Switcher */}
        <div className="flex items-center gap-2">
          <div className="flex items-center gap-0.5 bg-slate-950 p-1 rounded-lg border border-slate-800 text-[11px]">
            <button
              onClick={() => setMainView('local_3d')}
              className={`flex items-center gap-1 px-2 py-1 rounded transition ${
                mainView === 'local_3d'
                  ? 'bg-emerald-600 text-white font-semibold'
                  : 'text-slate-400 hover:text-slate-200'
              }`}
            >
              <Mountain className="w-3.5 h-3.5" /> 3D Local
            </button>
            <button
              onClick={() => setMainView('world_3d')}
              className={`flex items-center gap-1 px-2 py-1 rounded transition ${
                mainView === 'world_3d'
                  ? 'bg-amber-500 text-slate-950 font-semibold'
                  : 'text-slate-400 hover:text-slate-200'
              }`}
            >
              <Globe className="w-3.5 h-3.5" /> Mapa 3D (50k)
            </button>
            <button
              onClick={() => setMainView('world_2d')}
              className={`flex items-center gap-1 px-2 py-1 rounded transition ${
                mainView === 'world_2d'
                  ? 'bg-cyan-500 text-slate-950 font-semibold'
                  : 'text-slate-400 hover:text-slate-200'
              }`}
            >
              <MapIcon className="w-3.5 h-3.5" /> Mapa 2D (50k) <kbd className="text-[9px] opacity-70">M</kbd>
            </button>
          </div>

          <div className="flex items-center gap-1 bg-slate-950 p-1 rounded-lg border border-slate-800 text-xs">
            <button
              onClick={() => setEditorMode('navigate')}
              className={`flex items-center gap-1 px-2 py-1 rounded ${
                editorMode === 'navigate'
                  ? 'bg-slate-700 text-white'
                  : 'text-slate-400 hover:text-slate-200'
              }`}
            >
              <MousePointer className="w-3.5 h-3.5" /> Câmera <kbd className="text-[9px] opacity-60">V</kbd>
            </button>
            <button
              onClick={() => {
                setActiveTab('area');
                if (!editorMode.startsWith('select_')) setEditorMode('select_rect');
              }}
              className={`flex items-center gap-1 px-2 py-1 rounded ${
                editorMode.startsWith('select_')
                  ? 'bg-cyan-600 text-white'
                  : 'text-slate-400 hover:text-slate-200'
              }`}
            >
              <Scissors className="w-3.5 h-3.5" /> Seleção <kbd className="text-[9px] opacity-60">R</kbd>
            </button>
            <button
              onClick={() => {
                setActiveTab('brush');
                setEditorMode('brush');
              }}
              className={`flex items-center gap-1 px-2 py-1 rounded ${
                editorMode === 'brush'
                  ? 'bg-sky-600 text-white'
                  : 'text-slate-400 hover:text-slate-200'
              }`}
            >
              <Paintbrush className="w-3.5 h-3.5" /> Pincel <kbd className="text-[9px] opacity-60">B</kbd>
            </button>
          </div>
        </div>

        {/* Right Actions */}
        <div className="flex items-center gap-1.5">
          <button
            onClick={() => setShowShortcuts(true)}
            title="Guia e Atalhos (H)"
            className="flex items-center gap-1 px-2 py-1.5 rounded bg-slate-800 hover:bg-slate-700 border border-slate-700 text-xs text-cyan-300"
          >
            <HelpCircle className="w-3.5 h-3.5" /> Atalhos
          </button>
          <button
            onClick={handleUndo}
            title="Desfazer (Ctrl+Z)"
            className="p-1.5 rounded bg-slate-800 hover:bg-slate-700 border border-slate-700 text-slate-200"
          >
            <Undo2 className="w-4 h-4" />
          </button>
          <button
            onClick={handleRedo}
            title="Refazer (Ctrl+Y)"
            className="p-1.5 rounded bg-slate-800 hover:bg-slate-700 border border-slate-700 text-slate-200"
          >
            <Redo2 className="w-4 h-4" />
          </button>
          <button
            onClick={() => setShowExport(true)}
            disabled={!activeWorld}
            className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-emerald-600 hover:bg-emerald-500 text-xs font-semibold text-white"
          >
            <Download className="w-3.5 h-3.5" /> Exportar .mca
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
            continents={draftRules.continents}
            continentsEnabled={draftRules.enabled}
            selectedContinentId={selectedContinentId}
            pickingContinentId={pickingContinentId}
            onPlaceContinent={(id, wx, wz) => {
              setDraftRules((prev) => ({
                ...prev,
                continents: prev.continents.map((c) =>
                  c.id === id ? { ...c, center_x: wx, center_z: wz } : c
                ),
              }));
              setPickingContinentId(null);
              setStatusMsg(`Continente movido para (${wx}, ${wz}). Clique em "Aplicar Regras Continentais".`);
            }}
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
              ).map(([id, label], idx) => (
                <button
                  key={id}
                  onClick={() => setViewLayer(id)}
                  className={`flex items-center justify-between px-2 py-1 rounded border text-[11px] transition ${
                    viewLayer === id
                      ? 'bg-cyan-500/20 border-cyan-400 text-cyan-200'
                      : 'bg-slate-800 border-slate-700 text-slate-300 hover:bg-slate-700'
                  }`}
                >
                  <span>{label}</span>
                  <kbd className="text-[9px] opacity-60">{idx + 1}</kbd>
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
              <Trees className="w-3.5 h-3.5 text-emerald-400" /> Árvores 3D <kbd className="ml-auto text-[9px] opacity-60">T</kbd>
            </label>
            <label className="flex items-center gap-2 text-[11px] text-slate-300">
              <input
                type="checkbox"
                checked={showWireframe}
                onChange={(e) => setShowWireframe(e.target.checked)}
                className="accent-cyan-400"
              />
              <Grid className="w-3.5 h-3.5 text-cyan-400" /> Grade Wireframe <kbd className="ml-auto text-[9px] opacity-60">G</kbd>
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
                  <option value={256}>512×512 (Rápido)</option>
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

        {/* Center Main Canvas: Local 3D, Full 50k 3D, or Full 50k 2D */}
        <main className="flex-1 relative min-w-0">
          {viewportLoading && mainView === 'local_3d' && (
            <div className="pointer-events-none absolute top-3 right-3 z-20 rounded bg-slate-900/90 border border-cyan-500/50 px-2.5 py-1 text-xs text-cyan-300 backdrop-blur">
              Atualizando 3D...
            </div>
          )}

          {mainView === 'world_3d' && (
            <div className="absolute top-3 right-3 z-20 flex items-center gap-2 rounded-lg bg-slate-900/90 border border-amber-500/40 px-3 py-1.5 text-xs backdrop-blur">
              <span className="text-amber-300 font-medium">Relevo 50k: {worldVerticalScale.toFixed(1)}×</span>
              <input
                type="range"
                min={0.5}
                max={4}
                step={0.1}
                value={worldVerticalScale}
                onChange={(e) => setWorldVerticalScale(Number(e.target.value))}
                className="w-24 accent-amber-400"
              />
              <button
                onClick={() => setMainView('local_3d')}
                className="px-2 py-0.5 rounded bg-emerald-600 hover:bg-emerald-500 text-white text-[11px] font-medium"
              >
                Voltar p/ 3D Local
              </button>
            </div>
          )}

          {mainView === 'world_2d' ? (
            <WorldMap2D
              overview={overview}
              viewLayer={viewLayer}
              editorMode={editorMode}
              spacePanning={spacePanning}
              cameraCenterX={centerX}
              cameraCenterZ={centerZ}
              viewportRadius={viewportRadius}
              selection={selection}
              continents={draftRules.continents}
              continentsEnabled={draftRules.enabled}
              selectedContinentId={selectedContinentId}
              activeTab={activeTab === 'biomes' ? 'area' : activeTab}
              onSelectionChange={setSelection}
              onMoveContinent={(id, wx, wz) => {
                setDraftRules((prev) => ({
                  ...prev,
                  continents: prev.continents.map((c) =>
                    c.id === id ? { ...c, center_x: wx, center_z: wz } : c
                  ),
                }));
                setStatusMsg(`Continente em (${wx}, ${wz}). Clique em "Aplicar Regras Continentais".`);
              }}
              onSelectContinent={(id) => setSelectedContinentId(id)}
              onDiveToLocal={handleDiveToLocal}
              onCursorMove={(x, y, z, bId) => {
                const b = BIOMES[bId]?.label ?? 'Desconhecido';
                setCursorInfo({ x: Math.round(x), y: Math.round(y), z: Math.round(z), biome: b });
              }}
            />
          ) : (
            <Viewport3D
              grid={mainView === 'world_3d' ? world3dGrid : grid}
              viewLayer={viewLayer}
              editorMode={editorMode}
              brushRadius={brushRadius}
              selection={selection}
              maxHeightPreview={mainView === 'local_3d' ? maxHeightPreview : null}
              showVegetation={mainView === 'local_3d' && showVegetation}
              verticalScale={mainView === 'world_3d' ? worldVerticalScale : 1.0}
              showWireframe={showWireframe}
              isWorldView={mainView === 'world_3d'}
              spacePanning={spacePanning}
              focusTrigger={focusTrigger}
              onDiveToLocal={handleDiveToLocal}
              onSelectionChange={setSelection}
              onBrushStroke={handleBrushStroke}
              onCursorMove={(x, y, z, bId) => {
                const b = BIOMES[bId]?.label ?? 'Desconhecido';
                setCursorInfo({ x: Math.round(x), y: Math.round(y), z: Math.round(z), biome: b });
              }}
            />
          )}
        </main>

        {/* Right Inspector: Area Operations, Brushes & Continental Rules */}
        <aside className="w-80 shrink-0 border-l border-slate-800 bg-slate-900/70 flex flex-col min-h-0">
          <div className="grid grid-cols-4 border-b border-slate-800 text-[10px] font-semibold">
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
              Área & Ruído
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
            <button
              onClick={() => {
                setActiveTab('continents');
                setEditorMode('navigate');
              }}
              className={`py-2.5 border-b-2 transition ${
                activeTab === 'continents'
                  ? 'border-amber-400 text-amber-300 bg-slate-900'
                  : 'border-transparent text-slate-400 hover:text-slate-200'
              }`}
            >
              Continentes
            </button>
            <button
              onClick={() => {
                setActiveTab('biomes');
                setEditorMode('navigate');
              }}
              className={`py-2.5 border-b-2 transition ${
                activeTab === 'biomes'
                  ? 'border-violet-400 text-violet-300 bg-slate-900'
                  : 'border-transparent text-slate-400 hover:text-slate-200'
              }`}
            >
              Biomas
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
                applyTrigger={applyTrigger}
                onApplyAreaOp={handleApplyAreaOp}
                worldMinY={activeWorld?.min_y ?? -64}
                worldMaxY={activeWorld?.max_y ?? 384}
              />
            ) : activeTab === 'brush' ? (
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
            ) : activeTab === 'continents' ? (
              <ContinentsPanel
                worldSizeBlocks={activeWorld?.size_blocks ?? 50000}
                worldMaxY={activeWorld?.max_y ?? 384}
                rules={draftRules}
                setRules={setDraftRules}
                selectedId={selectedContinentId}
                setSelectedId={setSelectedContinentId}
                pickingId={pickingContinentId}
                setPickingId={setPickingContinentId}
                busy={busy}
                onApply={handleApplyContinents}
                onTeleport={(wx, wz) => loadViewport(wx, wz)}
                onEditContinent={(c) => {
                  setSelectedContinentId(c.id);
                  setEditingContinentId(c.id);
                }}
              />
            ) : (
              <BiomeRulesPanel
                rules={draftBiomeRules}
                setRules={setDraftBiomeRules}
                busy={busy}
                onApply={handleApplyBiomeRules}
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

      {showShortcuts && <ShortcutsModal onClose={() => setShowShortcuts(false)} />}

      {editingContinentId && (() => {
        const targetContinent = draftRules.continents.find((c) => c.id === editingContinentId);
        if (!targetContinent) return null;
        return (
          <ContinentStudioModal
            continent={targetContinent}
            busy={busy}
            onClose={(updatedRule) => {
              setDraftRules((prev) => ({
                ...prev,
                continents: prev.continents.map((c) =>
                  c.id === updatedRule.id ? updatedRule : c
                ),
              }));
              setEditingContinentId(null);
            }}
            onSave={async (updatedRule, dive3d) => {
              const nextRules: ContinentalRulesConfig = {
                ...draftRules,
                enabled: true,
                continents: draftRules.continents.map((c) =>
                  c.id === updatedRule.id ? updatedRule : c
                ),
              };
              setDraftRules(nextRules);
              setSelectedContinentId(updatedRule.id);
              await handleApplyContinents(nextRules, false);
              setEditingContinentId(null);
              if (dive3d) {
                await handleDiveToLocal(
                  Math.round(updatedRule.center_x),
                  Math.round(updatedRule.center_z)
                );
              }
            }}
          />
        );
      })()}
    </div>
  );
}
