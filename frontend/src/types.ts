export interface MacroClimateConfig {
  continent_scale: number;
  mountain_scale: number;
  temperature_scale: number;
  moisture_scale: number;
  base_amplitude: number;
  temperature_bias: number;
  moisture_bias: number;
}

export interface BiomeGenerationRule {
  noise_scale: number;
  noise_intensity: number;
  river_frequency: number;
  river_width: number;
  river_depth: number;
  river_intensity: number;
}

export type BiomeGenerationRules = Record<string, BiomeGenerationRule>;

export type ContinentClimate =
  | 'auto'
  | 'temperate'
  | 'frozen'
  | 'desert'
  | 'tropical'
  | 'badlands'
  | 'cherry_highlands'
  | 'volcanic'
  | 'pale_valleys';

export type TerrainZoneId = 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8;

export interface TerrainZoneMeta {
  id: TerrainZoneId;
  label: string;
  color: string;
  desc: string;
}

export const TERRAIN_ZONES: TerrainZoneMeta[] = [
  { id: 0, label: 'Padrão (Auto)', color: '#64748b', desc: 'Relevo natural do continente' },
  { id: 1, label: 'Planícies', color: '#84cc16', desc: 'Campos abertos e suaves' },
  { id: 2, label: 'Montanhas', color: '#94a3b8', desc: 'Cordilheiras e picos altos' },
  { id: 3, label: 'Cânions / Mesas', color: '#ea580c', desc: 'Platôs em degraus e desfiladeiros' },
  { id: 4, label: 'Lençóis Maranhenses', color: '#fde047', desc: 'Dunas de areia + lagoas cristalinas' },
  { id: 5, label: 'Colinas / Floresta', color: '#16a34a', desc: 'Colinas onduladas arborizadas' },
  { id: 6, label: 'Vulcânico', color: '#dc2626', desc: 'Grandes vulcões, crateras, rios e lagos de lava' },
  { id: 7, label: 'Vale de Enxofre', color: '#eab308', desc: 'Fundo de vale profundo com enxofre e fontes termais' },
  { id: 8, label: 'Vale Pale Garden', color: '#94a3b8', desc: 'Fundo de vale profundo sombrio com Pale Oak' },
];

export interface ContinentRule {
  id: string;
  name: string;
  center_x: number;
  center_z: number;
  size_blocks: number;
  aspect_ratio: number;
  rotation_deg: number;
  coastline_roughness: number;
  max_elevation: number;
  climate: ContinentClimate;
  rivers_enabled?: boolean;
  river_density?: number;
  river_width?: number;
  river_depth?: number;
  design_res?: number;
  mask_b64?: string | null;
  zones_b64?: string | null;
  rivers_b64?: string | null;
}

export interface OreDistributionConfig {
  coal: number;
  copper: number;
  iron: number;
  gold: number;
  redstone: number;
  lapis: number;
  diamond: number;
  emerald: number;
}

export interface UndergroundConfig {
  caves_enabled: boolean;
  cave_density: number;
  surface_openings: boolean;
  lava_level: number;
  ores_enabled: boolean;
  ores: OreDistributionConfig;
}

export interface ContinentalRulesConfig {
  enabled: boolean;
  ocean_margin: number;
  continents: ContinentRule[];
}

export interface WorldConfig {
  id: string;
  name: string;
  seed: number;
  size_blocks: number;
  min_y: number;
  max_y: number;
  sea_level: number;
  macro_climate: MacroClimateConfig;
  continental_rules: ContinentalRulesConfig;
  biome_rules: BiomeGenerationRules;
  edited_tiles_count: number;
}

export interface ViewportGridResponse {
  origin_x: number;
  origin_z: number;
  step: number;
  width: number;
  depth: number;
  min_y: number;
  max_y: number;
  sea_level: number;
  heights: Float32Array | number[];
  temperatures: Float32Array | number[];
  moistures: Float32Array | number[];
  vegetation: Uint8Array | number[];
  biomes: Uint16Array | Uint8Array | number[];
  materials: Uint8Array | number[];
  water_levels?: Float32Array | number[];
}

export interface OverviewResponse {
  size_blocks: number;
  grid_size: number;
  blocks_per_cell: number;
  sea_level: number;
  heights: Float32Array | number[];
  temperatures: Float32Array | number[];
  moistures: Float32Array | number[];
  biomes: Uint16Array | Uint8Array | number[];
  vegetation: Uint8Array | number[];
  edited_tiles: [number, number][];
}

export type SelectionShape =
  | { type: 'rect'; min_x: number; min_z: number; max_x: number; max_z: number }
  | { type: 'circle'; cx: number; cz: number; radius: number }
  | { type: 'polygon'; points: [number, number][] };

export interface SelectionMaskSpec {
  shape: SelectionShape;
  filter_min_height?: number | null;
  filter_max_height?: number | null;
  filter_max_slope?: number | null;
}

export type NoiseType = 'perlin' | 'simplex' | 'ridged' | 'billow' | 'voronoi' | 'swiss' | 'terrace';
export type BlendMode = 'add' | 'replace' | 'max' | 'min' | 'multiply';
export type HeightClampMode = 'hard' | 'soft_knee' | 'fit_below_max';

export interface NoiseOpSpec {
  noise_type: NoiseType;
  seed: number;
  scale: number;
  octaves: number;
  lacunarity: number;
  persistence: number;
  amplitude: number;
  offset: number;
  domain_warp: number;
  blend_mode: BlendMode;
}

export interface ClimateOverrideSpec {
  temperature?: number | null;
  moisture?: number | null;
  vegetation_density?: number | null;
  biome?: string | null;
  material?: string | null;
  auto_reclassify_biome: boolean;
}

export interface AreaOperationRequest {
  selection: SelectionMaskSpec;
  max_solid_height?: number | null;
  min_solid_height?: number | null;
  clamp_mode?: HeightClampMode;
  base_flatten_height?: number | null;
  base_flatten_strength?: number | null;
  noise?: NoiseOpSpec | null;
  edge_smooth_radius: number;
  edge_smooth_iterations: number;
  organic_edge_noise?: number;
  erosion_passes?: number;
  climate?: ClimateOverrideSpec | null;
}

export type BrushTool =
  | 'raise'
  | 'lower'
  | 'flatten'
  | 'smooth'
  | 'noise'
  | 'erode'
  | 'paint_temp'
  | 'paint_moisture'
  | 'paint_vegetation'
  | 'paint_biome'
  | 'paint_material'
  | 'water';

export type FalloffCurve = 'smooth' | 'linear' | 'plateau' | 'sharp';

export interface BrushStrokeRequest {
  tool: BrushTool;
  x: number;
  z: number;
  radius: number;
  strength: number;
  falloff: FalloffCurve;
  target_height?: number | null;
  max_height_limit?: number | null;
  min_height_limit?: number | null;
  value?: number | null;
  biome?: string | null;
  material?: string | null;
  noise?: NoiseOpSpec | null;
}

export interface ExportJobStatus {
  job_id: string;
  status: 'running' | 'completed' | 'failed';
  progress: number;
  total_regions: number;
  completed_regions: number;
  download_url?: string | null;
  error?: string | null;
  file_size_bytes?: number | null;
}

export interface StorageInfo {
  exports_count: number;
  exports_bytes: number;
  worlds_bytes: number;
  free_bytes: number | null;
}

export interface ExportDatapackFile {
  path: string;
  content: string;
}

export interface ExportManifestResponse {
  world_folder: string;
  regions: [number, number][];
  level_dat_b64: string;
  datapack_files: ExportDatapackFile[];
}

export type ViewLayer = 'biome' | 'elevation' | 'temperature' | 'moisture' | 'vegetation' | 'slope';
export type EditorMode = 'navigate' | 'brush' | 'select_rect' | 'select_circle' | 'select_polygon';
export type MainViewMode = 'local_3d' | 'world_3d' | 'world_2d';

export interface BiomeMeta {
  id: number;
  key: string;
  label: string;
  rgb: [number, number, number];
}

export const BIOMES: BiomeMeta[] = [
  { id: 0, key: 'ocean', label: 'Oceano', rgb: [29, 78, 158] },
  { id: 1, key: 'deep_ocean', label: 'Oceano Profundo', rgb: [17, 47, 108] },
  { id: 2, key: 'frozen_ocean', label: 'Oceano Congelado', rgb: [112, 148, 200] },
  { id: 3, key: 'beach', label: 'Praia', rgb: [235, 217, 146] },
  { id: 4, key: 'snowy_beach', label: 'Praia Nevada', rgb: [228, 232, 235] },
  { id: 5, key: 'plains', label: 'Planície', rgb: [118, 179, 75] },
  { id: 6, key: 'sunflower_plains', label: 'Planície Girassóis', rgb: [149, 194, 72] },
  { id: 7, key: 'meadow', label: 'Prado Alpino', rgb: [98, 173, 106] },
  { id: 8, key: 'forest', label: 'Floresta', rgb: [64, 134, 58] },
  { id: 9, key: 'birch_forest', label: 'Floresta Bétula', rgb: [108, 159, 86] },
  { id: 10, key: 'dark_forest', label: 'Floresta Negra', rgb: [45, 92, 42] },
  { id: 11, key: 'cherry_grove', label: 'Cerejeiras', rgb: [226, 144, 178] },
  { id: 12, key: 'taiga', label: 'Taiga', rgb: [49, 103, 81] },
  { id: 13, key: 'snowy_taiga', label: 'Taiga Nevada', rgb: [168, 198, 189] },
  { id: 14, key: 'old_growth_pine_taiga', label: 'Taiga Ancestral', rgb: [68, 96, 62] },
  { id: 15, key: 'desert', label: 'Deserto', rgb: [226, 194, 118] },
  { id: 16, key: 'savanna', label: 'Savana', rgb: [169, 165, 81] },
  { id: 17, key: 'badlands', label: 'Badlands / Mesa', rgb: [198, 104, 59] },
  { id: 18, key: 'jungle', label: 'Selva Tropical', rgb: [47, 160, 48] },
  { id: 19, key: 'bamboo_jungle', label: 'Selva de Bambu', rgb: [84, 184, 58] },
  { id: 20, key: 'swamp', label: 'Pântano', rgb: [74, 107, 68] },
  { id: 21, key: 'mangrove_swamp', label: 'Manguezal', rgb: [62, 118, 82] },
  { id: 22, key: 'stony_peaks', label: 'Picos Rochosos', rgb: [136, 141, 148] },
  { id: 23, key: 'jagged_peaks', label: 'Picos Escarpados', rgb: [186, 195, 204] },
  { id: 24, key: 'frozen_peaks', label: 'Picos Congelados', rgb: [236, 244, 250] },
  { id: 25, key: 'snowy_slopes', label: 'Encostas Nevadas', rgb: [222, 232, 240] },
  { id: 26, key: 'river', label: 'Rio', rgb: [46, 115, 198] },
  { id: 27, key: 'frozen_river', label: 'Rio Congelado', rgb: [146, 189, 232] },
  { id: 28, key: 'volcanic_peaks', label: 'Picos Vulcânicos', rgb: [48, 42, 46] },
  { id: 29, key: 'lava_river', label: 'Rio / Lago de Lava', rgb: [242, 92, 18] },
  { id: 30, key: 'sulfur_basin', label: 'Vale de Enxofre', rgb: [218, 198, 56] },
  { id: 31, key: 'pale_garden', label: 'Pale Garden', rgb: [116, 126, 120] },
  { id: 32, key: 'the_end', label: 'The End', rgb: [106, 76, 147] },
  { id: 33, key: 'nether_wastes', label: 'Nether (Planícies do Nether)', rgb: [164, 61, 43] },
  { id: 34, key: 'snowy_plains', label: 'Planície Nevada', rgb: [218, 230, 241] },
  { id: 35, key: 'old_growth_birch_forest', label: 'Bosque Ancestral', rgb: [55, 111, 62] },
  { id: 36, key: 'lush_caves', label: 'Cavernas Exuberantes', rgb: [52, 135, 92] },
  { id: 37, key: 'frozen_caves', label: 'Cavernas Geladas', rgb: [154, 205, 232] },
];

export const MATERIALS = [
  { key: 'grass_block', label: 'Grama' },
  { key: 'dirt', label: 'Terra' },
  { key: 'coarse_dirt', label: 'Terra Grossa' },
  { key: 'podzol', label: 'Podzol' },
  { key: 'stone', label: 'Pedra' },
  { key: 'deepslate', label: 'Ardósia (Deepslate)' },
  { key: 'granite', label: 'Granito' },
  { key: 'andesite', label: 'Andesito' },
  { key: 'sand', label: 'Areia' },
  { key: 'red_sand', label: 'Areia Vermelha' },
  { key: 'gravel', label: 'Cascalho' },
  { key: 'snow_block', label: 'Neve' },
  { key: 'terracotta', label: 'Terracota' },
  { key: 'moss_block', label: 'Musgo' },
  { key: 'mud', label: 'Lama' },
  { key: 'basalt', label: 'Basalto' },
  { key: 'blackstone', label: 'Pedra-Negra (Blackstone)' },
  { key: 'magma_block', label: 'Magma' },
  { key: 'obsidian', label: 'Obsidiana' },
  { key: 'lava', label: 'Lava' },
  { key: 'sulfur_crust', label: 'Crosta de Enxofre' },
  { key: 'yellow_terracotta', label: 'Terracota Amarela' },
  { key: 'pale_moss_block', label: 'Musgo Pálido' },
  { key: 'tuff', label: 'Tufo (Tuff)' },
];
