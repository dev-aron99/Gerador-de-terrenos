use crate::noise::{
    classify_column, sample_macro_column_with_biome_rules, sample_noise_spec,
};
use crate::types::{
    AreaOperationRequest, BiomeId, BiomeGenerationRule, BlendMode, BrushStrokeRequest, BrushTool,
    ContinentalRulesConfig, CreateWorldRequest, FalloffCurve, HeightClampMode, MacroClimateConfig,
    MaterialId, OverviewResponse, SelectionShape, TILE_SIZE, ViewportGridResponse, ViewportQuery,
    WorldConfig,
};
use anyhow::{Result, anyhow};
use flate2::Compression;
use flate2::read::ZlibDecoder;
use flate2::write::{GzEncoder, ZlibEncoder};
use lru::LruCache;
use rayon::prelude::*;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::io::{Read, Write};
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use uuid::Uuid;

const TILE_CELLS: usize = TILE_SIZE * TILE_SIZE;
const TILE_MAGIC: &[u8; 4] = b"TFG1";

#[derive(Clone)]
pub struct TileData {
    pub tx: i32,
    pub tz: i32,
    pub heights: Vec<f32>,
    pub temperatures: Vec<f32>,
    pub moistures: Vec<f32>,
    pub biomes: Vec<u16>,
    pub vegetation: Vec<u8>,
    pub materials: Vec<u8>,
    pub water_levels: Vec<f32>,
    pub dirty: bool,
}

impl TileData {
    pub fn generate_procedural(tx: i32, tz: i32, cfg: &WorldConfig) -> Self {
        let base_x = tx * TILE_SIZE as i32;
        let base_z = tz * TILE_SIZE as i32;

        let rows: Vec<(
            Vec<f32>,
            Vec<f32>,
            Vec<f32>,
            Vec<u16>,
            Vec<u8>,
            Vec<u8>,
            Vec<f32>,
        )> = (0..TILE_SIZE)
            .into_par_iter()
            .map(|lz| {
                let wz = base_z + lz as i32;
                let mut h = Vec::with_capacity(TILE_SIZE);
                let mut t = Vec::with_capacity(TILE_SIZE);
                let mut m = Vec::with_capacity(TILE_SIZE);
                let mut b = Vec::with_capacity(TILE_SIZE);
                let mut v = Vec::with_capacity(TILE_SIZE);
                let mut mat = Vec::with_capacity(TILE_SIZE);
                let mut w = Vec::with_capacity(TILE_SIZE);
                for lx in 0..TILE_SIZE {
                    let wx = base_x + lx as i32;
                    let col = sample_macro_column_with_biome_rules(
                        wx,
                        wz,
                        cfg.seed,
                        cfg.sea_level,
                        cfg.min_y,
                        cfg.max_y,
                        &cfg.macro_climate,
                        &cfg.continental_rules,
                        &cfg.biome_rules,
                    );
                    h.push(col.height);
                    t.push(col.temperature);
                    m.push(col.moisture);
                    b.push(col.biome as u16);
                    v.push(col.vegetation);
                    mat.push(col.material as u8);
                    w.push(col.water_level);
                }
                (h, t, m, b, v, mat, w)
            })
            .collect();

        let mut heights = Vec::with_capacity(TILE_CELLS);
        let mut temperatures = Vec::with_capacity(TILE_CELLS);
        let mut moistures = Vec::with_capacity(TILE_CELLS);
        let mut biomes = Vec::with_capacity(TILE_CELLS);
        let mut vegetation = Vec::with_capacity(TILE_CELLS);
        let mut materials = Vec::with_capacity(TILE_CELLS);
        let mut water_levels = Vec::with_capacity(TILE_CELLS);

        for (h, t, m, b, v, mat, w) in rows {
            heights.extend_from_slice(&h);
            temperatures.extend_from_slice(&t);
            moistures.extend_from_slice(&m);
            biomes.extend_from_slice(&b);
            vegetation.extend_from_slice(&v);
            materials.extend_from_slice(&mat);
            water_levels.extend_from_slice(&w);
        }

        Self {
            tx,
            tz,
            heights,
            temperatures,
            moistures,
            biomes,
            vegetation,
            materials,
            water_levels,
            dirty: false,
        }
    }

    pub fn save_to_path(&self, path: &Path) -> Result<()> {
        let mut raw = Vec::with_capacity(TILE_CELLS * 20);
        for &v in &self.heights {
            raw.extend_from_slice(&v.to_le_bytes());
        }
        for &v in &self.temperatures {
            raw.extend_from_slice(&v.to_le_bytes());
        }
        for &v in &self.moistures {
            raw.extend_from_slice(&v.to_le_bytes());
        }
        for &v in &self.biomes {
            raw.extend_from_slice(&v.to_le_bytes());
        }
        raw.extend_from_slice(&self.vegetation);
        raw.extend_from_slice(&self.materials);
        for &v in &self.water_levels {
            raw.extend_from_slice(&v.to_le_bytes());
        }

        let mut encoder = ZlibEncoder::new(Vec::new(), Compression::fast());
        encoder.write_all(&raw)?;
        let compressed = encoder.finish()?;

        let mut out = Vec::with_capacity(4 + compressed.len());
        out.extend_from_slice(TILE_MAGIC);
        out.extend_from_slice(&compressed);
        fs::write(path, out)?;
        Ok(())
    }

    pub fn load_from_path(tx: i32, tz: i32, path: &Path) -> Result<Self> {
        let bytes = fs::read(path)?;
        if bytes.len() < 4 || &bytes[0..4] != TILE_MAGIC {
            return Err(anyhow!("Invalid tile file magic"));
        }
        let mut decoder = ZlibDecoder::new(&bytes[4..]);
        let mut raw = Vec::with_capacity(TILE_CELLS * 20);
        decoder.read_to_end(&mut raw)?;

        let expected = TILE_CELLS * (4 + 4 + 4 + 2 + 1 + 1 + 4);
        if raw.len() != expected {
            return Err(anyhow!(
                "Corrupt tile payload: expected {} bytes, got {}",
                expected,
                raw.len()
            ));
        }

        let mut off = 0;
        let read_f32_vec = |buf: &[u8], offset: &mut usize| -> Vec<f32> {
            let mut out = Vec::with_capacity(TILE_CELLS);
            for _ in 0..TILE_CELLS {
                let v = f32::from_le_bytes(buf[*offset..*offset + 4].try_into().unwrap());
                out.push(v);
                *offset += 4;
            }
            out
        };

        let heights = read_f32_vec(&raw, &mut off);
        let temperatures = read_f32_vec(&raw, &mut off);
        let moistures = read_f32_vec(&raw, &mut off);

        let mut biomes = Vec::with_capacity(TILE_CELLS);
        for _ in 0..TILE_CELLS {
            let v = u16::from_le_bytes(raw[off..off + 2].try_into().unwrap());
            biomes.push(v);
            off += 2;
        }

        let vegetation = raw[off..off + TILE_CELLS].to_vec();
        off += TILE_CELLS;
        let materials = raw[off..off + TILE_CELLS].to_vec();
        off += TILE_CELLS;
        let water_levels = read_f32_vec(&raw, &mut off);

        Ok(Self {
            tx,
            tz,
            heights,
            temperatures,
            moistures,
            biomes,
            vegetation,
            materials,
            water_levels,
            dirty: false,
        })
    }
}

pub struct UndoEntry {
    pub tiles: HashMap<(i32, i32), Arc<TileData>>,
}

pub struct WorldInstance {
    pub config: WorldConfig,
    pub root_dir: PathBuf,
    pub tile_cache: LruCache<(i32, i32), Arc<TileData>>,
    pub edited_tiles: HashSet<(i32, i32)>,
    pub undo_stack: Vec<UndoEntry>,
    pub redo_stack: Vec<UndoEntry>,
}

impl WorldInstance {
    pub fn tiles_dir(&self) -> PathBuf {
        self.root_dir.join("tiles")
    }

    pub fn tile_path(&self, tx: i32, tz: i32) -> PathBuf {
        self.tiles_dir().join(format!("r.{}.{}.tforge", tx, tz))
    }

    pub fn save_config(&self) -> Result<()> {
        let mut cfg = self.config.clone();
        cfg.edited_tiles_count = self.edited_tiles.len();
        let json = serde_json::to_string_pretty(&cfg)?;
        fs::write(self.root_dir.join("world.json"), json)?;
        Ok(())
    }

    pub fn get_or_load_tile(&mut self, tx: i32, tz: i32) -> Result<Arc<TileData>> {
        if !self.tile_cache.contains(&(tx, tz)) {
            let path = self.tile_path(tx, tz);
            let tile = if path.exists() {
                TileData::load_from_path(tx, tz, &path)?
            } else {
                TileData::generate_procedural(tx, tz, &self.config)
            };
            self.tile_cache.put((tx, tz), Arc::new(tile));
        }
        Ok(self.tile_cache.get(&(tx, tz)).unwrap().clone())
    }

    pub fn clone_tile(&mut self, tx: i32, tz: i32) -> Result<TileData> {
        let t = self.get_or_load_tile(tx, tz)?;
        Ok((*t).clone())
    }

    pub fn commit_tile(&mut self, mut tile: TileData) -> Result<()> {
        let key = (tile.tx, tile.tz);
        tile.dirty = true;
        let path = self.tile_path(tile.tx, tile.tz);
        tile.save_to_path(&path)?;
        self.edited_tiles.insert(key);
        self.config.edited_tiles_count = self.edited_tiles.len();
        self.tile_cache.put(key, Arc::new(tile));
        Ok(())
    }

    pub fn push_undo(&mut self, keys: &[(i32, i32)]) -> Result<()> {
        let mut snapshot = HashMap::new();
        for &k in keys {
            let tile = self.get_or_load_tile(k.0, k.1)?;
            snapshot.insert(k, tile);
        }
        self.undo_stack.push(UndoEntry { tiles: snapshot });
        if self.undo_stack.len() > 20 {
            self.undo_stack.remove(0);
        }
        self.redo_stack.clear();
        Ok(())
    }

    pub fn undo(&mut self) -> Result<bool> {
        let Some(entry) = self.undo_stack.pop() else {
            return Ok(false);
        };
        let mut redo_map = HashMap::new();
        for (&key, old_tile) in &entry.tiles {
            let current = self.get_or_load_tile(key.0, key.1)?;
            redo_map.insert(key, current);
            old_tile.save_to_path(&self.tile_path(key.0, key.1))?;
            self.tile_cache.put(key, old_tile.clone());
        }
        self.redo_stack.push(UndoEntry { tiles: redo_map });
        Ok(true)
    }

    pub fn redo(&mut self) -> Result<bool> {
        let Some(entry) = self.redo_stack.pop() else {
            return Ok(false);
        };
        let mut undo_map = HashMap::new();
        for (&key, next_tile) in &entry.tiles {
            let current = self.get_or_load_tile(key.0, key.1)?;
            undo_map.insert(key, current);
            next_tile.save_to_path(&self.tile_path(key.0, key.1))?;
            self.tile_cache.put(key, next_tile.clone());
        }
        self.undo_stack.push(UndoEntry { tiles: undo_map });
        Ok(true)
    }

    pub fn update_continental_rules(
        &mut self,
        mut rules: ContinentalRulesConfig,
        clear_edited: bool,
    ) -> Result<WorldConfig> {
        rules.hydrate();
        self.config.continental_rules = rules;
        self.tile_cache.clear();
        if clear_edited {
            let tiles_dir = self.tiles_dir();
            if tiles_dir.exists() {
                for entry in fs::read_dir(&tiles_dir)?.flatten() {
                    let p = entry.path();
                    if p.extension().and_then(|e| e.to_str()) == Some("tforge") {
                        let _ = fs::remove_file(p);
                    }
                }
            }
            self.edited_tiles.clear();
            self.undo_stack.clear();
            self.redo_stack.clear();
            self.config.edited_tiles_count = 0;
        }
        self.save_config()?;
        Ok(self.config.clone())
    }

    pub fn update_biome_rules(
        &mut self,
        mut rules: BTreeMap<u16, BiomeGenerationRule>,
    ) -> Result<WorldConfig> {
        if rules.keys().any(|biome_id| *biome_id > BiomeId::NetherWastes as u16) {
            return Err(anyhow!("Invalid biome ID in generation rules"));
        }
        for rule in rules.values_mut() {
            rule.noise_scale = rule.noise_scale.clamp(64.0, 20_000.0);
            rule.noise_intensity = rule.noise_intensity.clamp(0.0, 64.0);
            rule.river_frequency = rule.river_frequency.clamp(0.0, 4.0);
            rule.river_width = rule.river_width.clamp(0.0, 4.0);
            rule.river_depth = rule.river_depth.clamp(0.0, 4.0);
            rule.river_intensity = rule.river_intensity.clamp(0.0, 4.0);
        }
        self.config.biome_rules = rules;
        self.tile_cache.clear();
        self.save_config()?;
        Ok(self.config.clone())
    }
}

pub struct WorldManager {
    pub data_dir: PathBuf,
    pub worlds: Mutex<HashMap<String, Arc<Mutex<WorldInstance>>>>,
}

impl WorldManager {
    pub fn new(data_dir: PathBuf) -> Result<Self> {
        fs::create_dir_all(data_dir.join("worlds"))?;
        fs::create_dir_all(data_dir.join("exports"))?;
        let mgr = Self {
            data_dir,
            worlds: Mutex::new(HashMap::new()),
        };
        mgr.scan_existing_worlds()?;
        Ok(mgr)
    }

    fn scan_existing_worlds(&self) -> Result<()> {
        let worlds_dir = self.data_dir.join("worlds");
        for entry in fs::read_dir(&worlds_dir)? {
            let entry = entry?;
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let cfg_path = path.join("world.json");
            if !cfg_path.exists() {
                continue;
            }
            if let Ok(raw) = fs::read_to_string(&cfg_path) {
                if let Ok(mut cfg) = serde_json::from_str::<WorldConfig>(&raw) {
                    let mut edited_tiles = HashSet::new();
                    let tiles_dir = path.join("tiles");
                    if tiles_dir.exists() {
                        if let Ok(t_entries) = fs::read_dir(&tiles_dir) {
                            for te in t_entries.flatten() {
                                if let Some(name) = te.file_name().to_str() {
                                    if let Some((tx, tz)) = parse_tile_filename(name) {
                                        edited_tiles.insert((tx, tz));
                                    }
                                }
                            }
                        }
                    }
                    cfg.edited_tiles_count = edited_tiles.len();
                    cfg.continental_rules.hydrate();
                    let instance = WorldInstance {
                        config: cfg.clone(),
                        root_dir: path,
                        tile_cache: LruCache::new(NonZeroUsize::new(48).unwrap()),
                        edited_tiles,
                        undo_stack: Vec::new(),
                        redo_stack: Vec::new(),
                    };
                    self.worlds
                        .lock()
                        .unwrap()
                        .insert(cfg.id, Arc::new(Mutex::new(instance)));
                }
            }
        }
        Ok(())
    }

    pub fn list_worlds(&self) -> Vec<WorldConfig> {
        let map = self.worlds.lock().unwrap();
        map.values()
            .map(|w| w.lock().unwrap().config.clone())
            .collect()
    }

    pub fn get_world(&self, id: &str) -> Result<Arc<Mutex<WorldInstance>>> {
        self.worlds
            .lock()
            .unwrap()
            .get(id)
            .cloned()
            .ok_or_else(|| anyhow!("World '{}' not found", id))
    }

    pub fn create_world(&self, req: CreateWorldRequest) -> Result<WorldConfig> {
        let id = Uuid::new_v4().to_string()[..8].to_string();
        let size_blocks = req.size_blocks.unwrap_or(50_000).clamp(1024, 100_000);
        let mut continental_rules = req
            .continental_rules
            .unwrap_or_else(ContinentalRulesConfig::default);
        continental_rules.hydrate();
        let cfg = WorldConfig {
            id: id.clone(),
            name: if req.name.trim().is_empty() {
                "Novo Mundo 50k".to_string()
            } else {
                req.name.trim().to_string()
            },
            seed: req.seed.unwrap_or(847291045),
            size_blocks,
            min_y: req.min_y.unwrap_or(-64),
            max_y: req.max_y.unwrap_or(384).clamp(256, 1024),
            sea_level: req.sea_level.unwrap_or(62),
            macro_climate: req.macro_climate.unwrap_or_else(MacroClimateConfig::default),
            continental_rules,
            biome_rules: BTreeMap::new(),
            edited_tiles_count: 0,
        };

        let root_dir = self.data_dir.join("worlds").join(&id);
        fs::create_dir_all(root_dir.join("tiles"))?;
        let instance = WorldInstance {
            config: cfg.clone(),
            root_dir,
            tile_cache: LruCache::new(NonZeroUsize::new(48).unwrap()),
            edited_tiles: HashSet::new(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
        };
        instance.save_config()?;
        self.worlds
            .lock()
            .unwrap()
            .insert(id, Arc::new(Mutex::new(instance)));
        Ok(cfg)
    }

    pub fn ensure_default_world(&self) -> Result<WorldConfig> {
        let existing = self.list_worlds();
        if let Some(first) = existing.into_iter().next() {
            return Ok(first);
        }
        self.create_world(CreateWorldRequest {
            name: "Continente Aethelgard 50k".to_string(),
            seed: Some(20261204),
            size_blocks: Some(50_000),
            min_y: Some(-64),
            max_y: Some(384),
            sea_level: Some(62),
            macro_climate: None,
            continental_rules: None,
        })
    }
}

fn parse_tile_filename(name: &str) -> Option<(i32, i32)> {
    let trimmed = name.strip_prefix("r.")?.strip_suffix(".tforge")?;
    let mut parts = trimmed.split('.');
    let tx: i32 = parts.next()?.parse().ok()?;
    let tz: i32 = parts.next()?.parse().ok()?;
    Some((tx, tz))
}

#[inline]
pub fn block_to_tile_coord(w: i32) -> (i32, usize) {
    let t = w.div_euclid(TILE_SIZE as i32);
    let l = w.rem_euclid(TILE_SIZE as i32) as usize;
    (t, l)
}

#[inline]
fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    if edge1 <= edge0 {
        return if x >= edge1 { 1.0 } else { 0.0 };
    }
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[inline]
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Build an overview grid across the entire 50k x 50k world in parallel.
pub fn compute_world_overview(world: &mut WorldInstance, grid_size: usize) -> Result<OverviewResponse> {
    let grid_size = grid_size.clamp(64, 512);
    let size_blocks = world.config.size_blocks;
    let half = size_blocks as f32 * 0.5;
    let blocks_per_cell = size_blocks as f32 / grid_size as f32;
    let cfg = world.config.clone();

    // Load edited tiles that might overlap sampled cells (zero-copy Arc map)
    let edited_keys: Vec<(i32, i32)> = world.edited_tiles.iter().copied().collect();
    let mut edited_map: HashMap<(i32, i32), Arc<TileData>> = HashMap::new();
    for &(tx, tz) in &edited_keys {
        if let Ok(tile) = world.get_or_load_tile(tx, tz) {
            edited_map.insert((tx, tz), tile);
        }
    }

    let rows: Vec<_> = (0..grid_size)
        .into_par_iter()
        .map(|gz| {
            let wz = (-half + (gz as f32 + 0.5) * blocks_per_cell).round() as i32;
            let mut h_row = Vec::with_capacity(grid_size);
            let mut t_row = Vec::with_capacity(grid_size);
            let mut m_row = Vec::with_capacity(grid_size);
            let mut b_row = Vec::with_capacity(grid_size);
            let mut v_row = Vec::with_capacity(grid_size);
            for gx in 0..grid_size {
                let wx = (-half + (gx as f32 + 0.5) * blocks_per_cell).round() as i32;
                let (tx, lx) = block_to_tile_coord(wx);
                let (tz, lz) = block_to_tile_coord(wz);
                if let Some(tile) = edited_map.get(&(tx, tz)) {
                    let idx = lz * TILE_SIZE + lx;
                    h_row.push(tile.heights[idx]);
                    t_row.push(tile.temperatures[idx]);
                    m_row.push(tile.moistures[idx]);
                    b_row.push(tile.biomes[idx]);
                    v_row.push(tile.vegetation[idx]);
                } else {
                    let col = sample_macro_column_with_biome_rules(
                        wx,
                        wz,
                        cfg.seed,
                        cfg.sea_level,
                        cfg.min_y,
                        cfg.max_y,
                        &cfg.macro_climate,
                        &cfg.continental_rules,
                        &cfg.biome_rules,
                    );
                    h_row.push(col.height);
                    t_row.push(col.temperature);
                    m_row.push(col.moisture);
                    b_row.push(col.biome as u16);
                    v_row.push(col.vegetation);
                }
            }
            (h_row, t_row, m_row, b_row, v_row)
        })
        .collect();

    let total = grid_size * grid_size;
    let mut heights = Vec::with_capacity(total);
    let mut temperatures = Vec::with_capacity(total);
    let mut moistures = Vec::with_capacity(total);
    let mut biomes = Vec::with_capacity(total);
    let mut vegetation = Vec::with_capacity(total);

    for (h, t, m, b, v) in rows {
        heights.extend_from_slice(&h);
        temperatures.extend_from_slice(&t);
        moistures.extend_from_slice(&m);
        biomes.extend_from_slice(&b);
        vegetation.extend_from_slice(&v);
    }

    Ok(OverviewResponse {
        size_blocks,
        grid_size,
        blocks_per_cell,
        sea_level: cfg.sea_level,
        heights,
        temperatures,
        moistures,
        biomes,
        vegetation,
        edited_tiles: edited_keys.into_iter().map(|(x, z)| [x, z]).collect(),
    })
}

/// Extract a 3D viewport height/attribute grid around (center_x, center_z) with LOD step.
/// Unedited regions are sampled directly in parallel without materializing full 512x512 tiles.
pub fn query_viewport_grid(world: &mut WorldInstance, q: &ViewportQuery) -> Result<ViewportGridResponse> {
    let step = q.step.clamp(1, 32);
    let radius = q.radius.clamp(32, 4096);
    let origin_x = q.center_x - radius;
    let origin_z = q.center_z - radius;
    let width = ((radius * 2) / step + 1).min(513) as usize;
    let depth = width;

    let min_tx = origin_x.div_euclid(TILE_SIZE as i32);
    let max_tx = (origin_x + (width as i32 - 1) * step).div_euclid(TILE_SIZE as i32);
    let min_tz = origin_z.div_euclid(TILE_SIZE as i32);
    let max_tz = (origin_z + (depth as i32 - 1) * step).div_euclid(TILE_SIZE as i32);

    // Pre-fetch ONLY already-cached or edited tiles (Arc pointer clone, zero tile payload copy)
    let mut tiles: HashMap<(i32, i32), Arc<TileData>> = HashMap::new();
    for tz in min_tz..=max_tz {
        for tx in min_tx..=max_tx {
            if world.tile_cache.contains(&(tx, tz)) || world.edited_tiles.contains(&(tx, tz)) {
                let t = world.get_or_load_tile(tx, tz)?;
                tiles.insert((tx, tz), t);
            }
        }
    }

    let cfg = world.config.clone();

    let rows: Vec<_> = (0..depth)
        .into_par_iter()
        .map(|gz| {
            let wz = origin_z + gz as i32 * step;
            let (tz, lz) = block_to_tile_coord(wz);
            let mut h_row = Vec::with_capacity(width);
            let mut t_row = Vec::with_capacity(width);
            let mut m_row = Vec::with_capacity(width);
            let mut v_row = Vec::with_capacity(width);
            let mut b_row = Vec::with_capacity(width);
            let mut mat_row = Vec::with_capacity(width);
            let mut w_row = Vec::with_capacity(width);
            for gx in 0..width {
                let wx = origin_x + gx as i32 * step;
                let (tx, lx) = block_to_tile_coord(wx);
                if let Some(tile) = tiles.get(&(tx, tz)) {
                    let tidx = lz * TILE_SIZE + lx;
                    h_row.push(tile.heights[tidx]);
                    t_row.push(tile.temperatures[tidx]);
                    m_row.push(tile.moistures[tidx]);
                    v_row.push(tile.vegetation[tidx]);
                    b_row.push(tile.biomes[tidx]);
                    mat_row.push(tile.materials[tidx]);
                    w_row.push(tile.water_levels[tidx]);
                } else {
                    let col = sample_macro_column_with_biome_rules(
                        wx,
                        wz,
                        cfg.seed,
                        cfg.sea_level,
                        cfg.min_y,
                        cfg.max_y,
                        &cfg.macro_climate,
                        &cfg.continental_rules,
                        &cfg.biome_rules,
                    );
                    h_row.push(col.height);
                    t_row.push(col.temperature);
                    m_row.push(col.moisture);
                    v_row.push(col.vegetation);
                    b_row.push(col.biome as u16);
                    mat_row.push(col.material as u8);
                    w_row.push(col.water_level);
                }
            }
            (h_row, t_row, m_row, v_row, b_row, mat_row, w_row)
        })
        .collect();

    let total = width * depth;
    let mut heights = Vec::with_capacity(total);
    let mut temperatures = Vec::with_capacity(total);
    let mut moistures = Vec::with_capacity(total);
    let mut vegetation = Vec::with_capacity(total);
    let mut biomes = Vec::with_capacity(total);
    let mut materials = Vec::with_capacity(total);
    let mut water_levels = Vec::with_capacity(total);

    for (h, t, m, v, b, mat, w) in rows {
        heights.extend_from_slice(&h);
        temperatures.extend_from_slice(&t);
        moistures.extend_from_slice(&m);
        vegetation.extend_from_slice(&v);
        biomes.extend_from_slice(&b);
        materials.extend_from_slice(&mat);
        water_levels.extend_from_slice(&w);
    }

    Ok(ViewportGridResponse {
        origin_x,
        origin_z,
        step,
        width,
        depth,
        min_y: cfg.min_y,
        max_y: cfg.max_y,
        sea_level: cfg.sea_level,
        heights,
        temperatures,
        moistures,
        vegetation,
        biomes,
        materials,
        water_levels,
    })
}

/// Encode `ViewportGridResponse` into a compact little-endian gzipped binary payload.
pub fn encode_viewport_bin_gz(vp: &ViewportGridResponse) -> Result<Vec<u8>> {
    let count = vp.width * vp.depth;
    let mut raw = Vec::with_capacity(32 + count * 7);
    for v in [
        vp.origin_x,
        vp.origin_z,
        vp.step,
        vp.width as i32,
        vp.depth as i32,
        vp.min_y,
        vp.max_y,
        vp.sea_level,
    ] {
        raw.extend_from_slice(&v.to_le_bytes());
    }
    for &h in &vp.heights {
        let q = (h * 16.0).round().clamp(-32768.0, 32767.0) as i16;
        raw.extend_from_slice(&q.to_le_bytes());
    }
    for &t in &vp.temperatures {
        let q = (t * 60.0).round().clamp(-127.0, 127.0) as i8;
        raw.push(q as u8);
    }
    for &m in &vp.moistures {
        let q = (m * 255.0).round().clamp(0.0, 255.0) as u8;
        raw.push(q);
    }
    raw.extend_from_slice(&vp.vegetation);
    for &b in &vp.biomes {
        raw.push(b.min(255) as u8);
    }
    raw.extend_from_slice(&vp.materials);

    let mut enc = GzEncoder::new(Vec::new(), Compression::fast());
    enc.write_all(&raw)?;
    Ok(enc.finish()?)
}

/// Encode `OverviewResponse` into a compact little-endian gzipped binary payload.
pub fn encode_overview_bin_gz(ov: &OverviewResponse) -> Result<Vec<u8>> {
    let count = ov.grid_size * ov.grid_size;
    let mut raw = Vec::with_capacity(16 + count * 6 + ov.edited_tiles.len() * 8);
    for v in [
        ov.size_blocks,
        ov.grid_size as i32,
        ov.sea_level,
        ov.edited_tiles.len() as i32,
    ] {
        raw.extend_from_slice(&v.to_le_bytes());
    }
    for &h in &ov.heights {
        let q = (h * 16.0).round().clamp(-32768.0, 32767.0) as i16;
        raw.extend_from_slice(&q.to_le_bytes());
    }
    for &t in &ov.temperatures {
        let q = (t * 60.0).round().clamp(-127.0, 127.0) as i8;
        raw.push(q as u8);
    }
    for &m in &ov.moistures {
        let q = (m * 255.0).round().clamp(0.0, 255.0) as u8;
        raw.push(q);
    }
    for &b in &ov.biomes {
        raw.push(b.min(255) as u8);
    }
    raw.extend_from_slice(&ov.vegetation);
    for &[tx, tz] in &ov.edited_tiles {
        raw.extend_from_slice(&tx.to_le_bytes());
        raw.extend_from_slice(&tz.to_le_bytes());
    }

    let mut enc = GzEncoder::new(Vec::new(), Compression::fast());
    enc.write_all(&raw)?;
    Ok(enc.finish()?)
}

fn shape_bounds(shape: &SelectionShape) -> (i32, i32, i32, i32) {
    match shape {
        SelectionShape::Rect {
            min_x,
            min_z,
            max_x,
            max_z,
        } => (
            min_x.min(*max_x).floor() as i32,
            min_z.min(*max_z).floor() as i32,
            min_x.max(*max_x).ceil() as i32,
            min_z.max(*max_z).ceil() as i32,
        ),
        SelectionShape::Circle { cx, cz, radius } => {
            let r = radius.abs().ceil() as i32;
            (
                cx.floor() as i32 - r,
                cz.floor() as i32 - r,
                cx.ceil() as i32 + r,
                cz.ceil() as i32 + r,
            )
        }
        SelectionShape::Polygon { points } => {
            if points.is_empty() {
                return (0, 0, 0, 0);
            }
            let mut min_x = f64::INFINITY;
            let mut min_z = f64::INFINITY;
            let mut max_x = f64::NEG_INFINITY;
            let mut max_z = f64::NEG_INFINITY;
            for &[x, z] in points {
                min_x = min_x.min(x);
                min_z = min_z.min(z);
                max_x = max_x.max(x);
                max_z = max_z.max(z);
            }
            (
                min_x.floor() as i32,
                min_z.floor() as i32,
                max_x.ceil() as i32,
                max_z.ceil() as i32,
            )
        }
    }
}

fn point_in_shape(x: f64, z: f64, shape: &SelectionShape) -> bool {
    match shape {
        SelectionShape::Rect {
            min_x,
            min_z,
            max_x,
            max_z,
        } => {
            let x0 = min_x.min(*max_x);
            let x1 = min_x.max(*max_x);
            let z0 = min_z.min(*max_z);
            let z1 = min_z.max(*max_z);
            x >= x0 && x <= x1 && z >= z0 && z <= z1
        }
        SelectionShape::Circle { cx, cz, radius } => {
            let dx = x - cx;
            let dz = z - cz;
            dx * dx + dz * dz <= radius * radius
        }
        SelectionShape::Polygon { points } => {
            if points.len() < 3 {
                return false;
            }
            let mut inside = false;
            let mut j = points.len() - 1;
            for i in 0..points.len() {
                let (xi, zi) = (points[i][0], points[i][1]);
                let (xj, zj) = (points[j][0], points[j][1]);
                let intersect = ((zi > z) != (zj > z))
                    && (x < (xj - xi) * (z - zi) / ((zj - zi) + 1e-12) + xi);
                if intersect {
                    inside = !inside;
                }
                j = i;
            }
            inside
        }
    }
}

/// Fast 2-pass Chamfer (3-4) distance transform in O(W*D).
/// Returns distance in blocks to the nearest cell where `target[i] == true`.
fn distance_transform(target: &[bool], w: usize, d: usize) -> Vec<f32> {
    let inf = 1e6_f32;
    let mut dist = vec![inf; w * d];
    for i in 0..w * d {
        if target[i] {
            dist[i] = 0.0;
        }
    }

    // Forward pass
    for z in 0..d {
        for x in 0..w {
            let idx = z * w + x;
            let mut best = dist[idx];
            if x > 0 {
                best = best.min(dist[idx - 1] + 1.0);
            }
            if z > 0 {
                best = best.min(dist[idx - w] + 1.0);
                if x > 0 {
                    best = best.min(dist[idx - w - 1] + 1.4142);
                }
                if x + 1 < w {
                    best = best.min(dist[idx - w + 1] + 1.4142);
                }
            }
            dist[idx] = best;
        }
    }

    // Backward pass
    for z in (0..d).rev() {
        for x in (0..w).rev() {
            let idx = z * w + x;
            let mut best = dist[idx];
            if x + 1 < w {
                best = best.min(dist[idx + 1] + 1.0);
            }
            if z + 1 < d {
                best = best.min(dist[idx + w] + 1.0);
                if x > 0 {
                    best = best.min(dist[idx + w - 1] + 1.4142);
                }
                if x + 1 < w {
                    best = best.min(dist[idx + w + 1] + 1.4142);
                }
            }
            dist[idx] = best;
        }
    }

    dist
}

/// Core area workflow:
/// 1) Select area (rect/circle/polygon + optional height/slope filters)
/// 2) Clamp max/min solid-ground height
/// 3) Apply custom fractal noise stack
/// 4) Feather & smooth borders so modified terrain harmonizes organically with surrounding terrain
/// 5) Optional climate/biome/vegetation/material updates
pub fn apply_area_operation(
    world: &mut WorldInstance,
    op: &AreaOperationRequest,
) -> Result<usize> {
    let (bx0, bz0, bx1, bz1) = shape_bounds(&op.selection.shape);
    let feather = op.edge_smooth_radius.clamp(0.0, 256.0);
    let organic_edge = op.organic_edge_noise.unwrap_or(0.45).clamp(0.0, 1.0);
    let extra_warp_pad = if organic_edge > 0.01 && feather > 1.0 {
        (feather * organic_edge * 0.9).ceil() as i32
    } else {
        0
    };
    let pad = feather.ceil() as i32 + extra_warp_pad + 4;

    let min_x = bx0 - pad;
    let min_z = bz0 - pad;
    let max_x = bx1 + pad;
    let max_z = bz1 + pad;

    let w = (max_x - min_x + 1).max(1) as usize;
    let d = (max_z - min_z + 1).max(1) as usize;
    if w * d > 4096 * 4096 {
        return Err(anyhow!(
            "Selected area ({} x {}) exceeds single-operation limit of 4096 x 4096 blocks. Break large edits into sub-regions.",
            w,
            d
        ));
    }

    let min_tx = min_x.div_euclid(TILE_SIZE as i32);
    let max_tx = max_x.div_euclid(TILE_SIZE as i32);
    let min_tz = min_z.div_euclid(TILE_SIZE as i32);
    let max_tz = max_z.div_euclid(TILE_SIZE as i32);

    let mut touched_keys = Vec::new();
    for tz in min_tz..=max_tz {
        for tx in min_tx..=max_tx {
            touched_keys.push((tx, tz));
        }
    }

    world.push_undo(&touched_keys)?;

    let mut tiles_map: HashMap<(i32, i32), TileData> = HashMap::new();
    for &key in &touched_keys {
        tiles_map.insert(key, world.clone_tile(key.0, key.1)?);
    }

    let total = w * d;
    let mut orig_h = vec![0.0_f32; total];
    let mut cur_h = vec![0.0_f32; total];
    let mut cur_t = vec![0.0_f32; total];
    let mut cur_m = vec![0.0_f32; total];
    let mut cur_v = vec![0_u8; total];
    let mut cur_b = vec![0_u16; total];
    let mut cur_mat = vec![0_u8; total];
    let mut cur_w = vec![0.0_f32; total];

    for gz in 0..d {
        let wz = min_z + gz as i32;
        let (tz, lz) = block_to_tile_coord(wz);
        for gx in 0..w {
            let wx = min_x + gx as i32;
            let (tx, lx) = block_to_tile_coord(wx);
            let tile = tiles_map.get(&(tx, tz)).unwrap();
            let tidx = lz * TILE_SIZE + lx;
            let idx = gz * w + gx;
            orig_h[idx] = tile.heights[tidx];
            cur_h[idx] = tile.heights[tidx];
            cur_t[idx] = tile.temperatures[tidx];
            cur_m[idx] = tile.moistures[tidx];
            cur_v[idx] = tile.vegetation[tidx];
            cur_b[idx] = tile.biomes[tidx];
            cur_mat[idx] = tile.materials[tidx];
            cur_w[idx] = tile.water_levels[tidx];
        }
    }

    // Build boolean selection mask with optional organic boundary distortion + height/slope filters
    let mut inside_mask = vec![false; total];
    let mut outside_mask = vec![false; total];
    let edge_warp_scale = (feather * 1.6).max(24.0);
    let edge_warp_amp = (feather * organic_edge * 0.85) as f64;
    let warp_seed = world.config.seed ^ 0xE57A;
    for gz in 0..d {
        let wz = (min_z + gz as i32) as f64;
        for gx in 0..w {
            let wx = (min_x + gx as i32) as f64;
            let idx = gz * w + gx;
            let (test_x, test_z) = if edge_warp_amp > 0.5 {
                let fx = wx as f32 / edge_warp_scale;
                let fz = wz as f32 / edge_warp_scale;
                let dx = (crate::noise::simplex2(fx, fz, warp_seed)
                    + crate::noise::simplex2(fx * 2.2 + 7.3, fz * 2.2 - 4.1, warp_seed ^ 0x13) * 0.45)
                    as f64
                    * edge_warp_amp;
                let dz = (crate::noise::simplex2(fx + 19.7, fz - 11.3, warp_seed ^ 0x29)
                    + crate::noise::simplex2(fx * 2.2 - 5.9, fz * 2.2 + 8.4, warp_seed ^ 0x47) * 0.45)
                    as f64
                    * edge_warp_amp;
                (wx + dx, wz + dz)
            } else {
                (wx, wz)
            };
            let mut sel = point_in_shape(test_x, test_z, &op.selection.shape);
            if sel {
                let h = orig_h[idx];
                if let Some(hmin) = op.selection.filter_min_height {
                    if h < hmin {
                        sel = false;
                    }
                }
                if let Some(hmax) = op.selection.filter_max_height {
                    if h > hmax {
                        sel = false;
                    }
                }
                if let Some(smax) = op.selection.filter_max_slope {
                    let hx0 = if gx > 0 { orig_h[idx - 1] } else { h };
                    let hx1 = if gx + 1 < w { orig_h[idx + 1] } else { h };
                    let hz0 = if gz > 0 { orig_h[idx - w] } else { h };
                    let hz1 = if gz + 1 < d { orig_h[idx + w] } else { h };
                    let slope = ((hx1 - hx0) * 0.5).hypot((hz1 - hz0) * 0.5);
                    if slope > smax {
                        sel = false;
                    }
                }
            }
            inside_mask[idx] = sel;
            outside_mask[idx] = !sel;
        }
    }

    // Distance fields to boundary for smooth edge feathering & harmonization
    let dist_to_outside = distance_transform(&outside_mask, w, d);
    let dist_to_inside = distance_transform(&inside_mask, w, d);

    let clamp_mode = op.clamp_mode.unwrap_or(HeightClampMode::SoftKnee);
    let world_min_y = (world.config.min_y + 2) as f32;
    let world_max_y = (world.config.max_y - 2) as f32;
    let flatten_strength = op.base_flatten_strength.unwrap_or(1.0).clamp(0.0, 1.0);

    // Step 1: Apply base flatten, noise, and solid-ground height limits inside selection
    for gz in 0..d {
        let wz = (min_z + gz as i32) as f32;
        for gx in 0..w {
            let wx = (min_x + gx as i32) as f32;
            let idx = gz * w + gx;
            if !inside_mask[idx] {
                continue;
            }

            let inner_weight = if feather > 0.5 {
                smoothstep(0.0, feather * 0.65, dist_to_outside[idx])
            } else {
                1.0
            };

            let mut h = orig_h[idx];
            if let Some(flat_h) = op.base_flatten_height {
                h = lerp(h, flat_h, flatten_strength);
            }

            if let Some(noise_spec) = &op.noise {
                let n = sample_noise_spec(wx, wz, noise_spec);
                h = match noise_spec.blend_mode {
                    BlendMode::Add => h + n,
                    BlendMode::Replace => n,
                    BlendMode::Max => h.max(n),
                    BlendMode::Min => h.min(n),
                    BlendMode::Multiply => h * (1.0 + n * 0.01),
                };
            }

            if let Some(max_h) = op.max_solid_height {
                h = match clamp_mode {
                    HeightClampMode::Hard => h.min(max_h),
                    HeightClampMode::SoftKnee => {
                        let knee = 14.0_f32.min((max_h - world_min_y) * 0.25).max(2.0);
                        let threshold = max_h - knee;
                        if h > threshold {
                            let excess = (h - threshold) / knee;
                            threshold + knee * excess.tanh()
                        } else {
                            h
                        }
                    }
                    HeightClampMode::FitBelowMax => {
                        let base = op
                            .min_solid_height
                            .unwrap_or_else(|| (world.config.sea_level - 8) as f32);
                        if h > max_h && max_h > base {
                            let overshoot = (h - base) / ((h - base) + (max_h - base) * 0.5);
                            base + (max_h - base) * overshoot
                        } else {
                            h
                        }
                    }
                };
            }

            if let Some(min_h) = op.min_solid_height {
                h = h.max(min_h);
            }

            h = h.clamp(world_min_y, world_max_y);
            cur_h[idx] = lerp(orig_h[idx], h, inner_weight);
        }
    }

    // Step 1.5: Post-noise thermal talus erosion inside selection for natural foothills & valleys
    let erosion_passes = op.erosion_passes.unwrap_or(3).min(12);
    if erosion_passes > 0 {
        let talus = 1.15_f32;
        let mut delta = vec![0.0_f32; total];
        for _ in 0..erosion_passes {
            delta.fill(0.0);
            for gz in 1..(d - 1) {
                for gx in 1..(w - 1) {
                    let idx = gz * w + gx;
                    if !inside_mask[idx] {
                        continue;
                    }
                    let h = cur_h[idx];
                    let n_idxs = [idx - 1, idx + 1, idx - w, idx + w];
                    let mut total_excess = 0.0_f32;
                    let mut diffs = [0.0_f32; 4];
                    for (k, &ni) in n_idxs.iter().enumerate() {
                        let diff = h - cur_h[ni];
                        if diff > talus {
                            let ex = diff - talus;
                            diffs[k] = ex;
                            total_excess += ex;
                        }
                    }
                    if total_excess > 0.0 {
                        let max_diff = diffs.iter().copied().fold(0.0_f32, f32::max);
                        let transfer = (max_diff * 0.28).min(total_excess * 0.45);
                        delta[idx] -= transfer;
                        for (k, &ni) in n_idxs.iter().enumerate() {
                            if diffs[k] > 0.0 {
                                delta[ni] += transfer * (diffs[k] / total_excess);
                            }
                        }
                    }
                }
            }
            for i in 0..total {
                if delta[i] != 0.0 {
                    let mut nh = cur_h[i] + delta[i];
                    if inside_mask[i] {
                        if let Some(max_h) = op.max_solid_height {
                            nh = nh.min(max_h);
                        }
                        if let Some(min_h) = op.min_solid_height {
                            nh = nh.max(min_h);
                        }
                    }
                    cur_h[i] = nh.clamp(world_min_y, world_max_y);
                }
            }
        }
    }

    // Step 2: Border smoothing / harmonization with surrounding terrain
    let smooth_iters = if feather > 0.5 {
        op.edge_smooth_iterations.clamp(1, 24)
    } else {
        0
    };

    if smooth_iters > 0 {
        let mut scratch = cur_h.clone();
        for _ in 0..smooth_iters {
            for gz in 1..(d - 1) {
                for gx in 1..(w - 1) {
                    let idx = gz * w + gx;
                    let d_border = if inside_mask[idx] {
                        dist_to_outside[idx]
                    } else {
                        dist_to_inside[idx]
                    };

                    if d_border > feather {
                        scratch[idx] = cur_h[idx];
                        continue;
                    }

                    // Gaussian 3x3 weighted average
                    let avg = (cur_h[idx] * 4.0
                        + (cur_h[idx - 1] + cur_h[idx + 1] + cur_h[idx - w] + cur_h[idx + w]) * 2.0
                        + (cur_h[idx - w - 1]
                            + cur_h[idx - w + 1]
                            + cur_h[idx + w - 1]
                            + cur_h[idx + w + 1]))
                        / 16.0;

                    // Peak smoothing right along the boundary, decaying smoothly toward interior & exterior
                    let band_w = 1.0 - smoothstep(0.0, feather, d_border);
                    let mut blended = lerp(cur_h[idx], avg, band_w * 0.85);
                    if inside_mask[idx] {
                        if let Some(max_h) = op.max_solid_height {
                            blended = blended.min(max_h);
                        }
                    }
                    scratch[idx] = blended.clamp(world_min_y, world_max_y);
                }
            }
            cur_h.copy_from_slice(&scratch);
        }
    }

    // Step 3: Optional climate / biome / vegetation / material overrides + water level update
    let sea = world.config.sea_level as f32;
    let parsed_biome = op
        .climate
        .as_ref()
        .and_then(|c| c.biome.as_deref())
        .and_then(BiomeId::from_name);
    let parsed_mat = op
        .climate
        .as_ref()
        .and_then(|c| c.material.as_deref())
        .and_then(MaterialId::from_name);

    for gz in 0..d {
        let wz = (min_z + gz as i32) as f32;
        for gx in 0..w {
            let wx = (min_x + gx as i32) as f32;
            let idx = gz * w + gx;

            // Update water level if height dipped below sea level or rose above it
            if cur_h[idx] < sea {
                cur_w[idx] = cur_w[idx].max(sea);
            } else if cur_w[idx] <= sea + 0.1 {
                cur_w[idx] = world_min_y;
            }

            if !inside_mask[idx] {
                continue;
            }

            let inner_weight = if feather > 0.5 {
                smoothstep(0.0, feather * 0.5, dist_to_outside[idx])
            } else {
                1.0
            };

            if let Some(clim) = &op.climate {
                if let Some(temp) = clim.temperature {
                    cur_t[idx] = lerp(cur_t[idx], temp, inner_weight).clamp(-0.6, 2.0);
                }
                if let Some(moist) = clim.moisture {
                    cur_m[idx] = lerp(cur_m[idx], moist, inner_weight).clamp(0.0, 1.0);
                }
                if let Some(veg) = clim.vegetation_density {
                    cur_v[idx] = lerp(cur_v[idx] as f32, veg as f32, inner_weight)
                        .round()
                        .clamp(0.0, 255.0) as u8;
                }
                if inner_weight > 0.35 {
                    if let Some(b) = parsed_biome {
                        cur_b[idx] = b as u16;
                    } else if clim.auto_reclassify_biome {
                        let var = crate::noise::simplex2(wx / 180.0, wz / 180.0, world.config.seed ^ 0x303);
                        let (b, mat, _) = classify_column(
                            cur_h[idx],
                            sea,
                            cur_t[idx],
                            cur_m[idx],
                            false,
                            var,
                        );
                        cur_b[idx] = b as u16;
                        if parsed_mat.is_none() {
                            cur_mat[idx] = mat as u8;
                        }
                    }
                    if let Some(m) = parsed_mat {
                        cur_mat[idx] = m as u8;
                    }
                }
            } else {
                // Auto-update material/biome on steep cliffs or newly submerged zones
                let h = cur_h[idx];
                let hx0 = if gx > 0 { cur_h[idx - 1] } else { h };
                let hx1 = if gx + 1 < w { cur_h[idx + 1] } else { h };
                let hz0 = if gz > 0 { cur_h[idx - w] } else { h };
                let hz1 = if gz + 1 < d { cur_h[idx + w] } else { h };
                let slope = ((hx1 - hx0) * 0.5).hypot((hz1 - hz0) * 0.5);
                if h > sea + 95.0 && cur_t[idx] < 0.25 {
                    cur_mat[idx] = MaterialId::SnowBlock as u8;
                } else if slope > 1.25 && h > sea + 2.0 {
                    cur_mat[idx] = MaterialId::Stone as u8;
                } else if h < sea - 1.0 {
                    cur_mat[idx] = MaterialId::Sand as u8;
                }
            }
        }
    }

    // Write back into tiles
    for gz in 0..d {
        let wz = min_z + gz as i32;
        let (tz, lz) = block_to_tile_coord(wz);
        for gx in 0..w {
            let wx = min_x + gx as i32;
            let (tx, lx) = block_to_tile_coord(wx);
            let tile = tiles_map.get_mut(&(tx, tz)).unwrap();
            let tidx = lz * TILE_SIZE + lx;
            let idx = gz * w + gx;
            tile.heights[tidx] = cur_h[idx];
            tile.temperatures[tidx] = cur_t[idx];
            tile.moistures[tidx] = cur_m[idx];
            tile.vegetation[tidx] = cur_v[idx];
            tile.biomes[tidx] = cur_b[idx];
            tile.materials[tidx] = cur_mat[idx];
            tile.water_levels[tidx] = cur_w[idx];
        }
    }

    let count = tiles_map.len();
    for (_, tile) in tiles_map {
        world.commit_tile(tile)?;
    }
    world.save_config()?;
    Ok(count)
}

fn eval_falloff(dist_norm: f32, curve: FalloffCurve) -> f32 {
    let t = (1.0 - dist_norm).clamp(0.0, 1.0);
    match curve {
        FalloffCurve::Smooth => t * t * (3.0 - 2.0 * t),
        FalloffCurve::Linear => t,
        FalloffCurve::Plateau => {
            if t > 0.35 {
                1.0
            } else {
                let s = t / 0.35;
                s * s * (3.0 - 2.0 * s)
            }
        }
        FalloffCurve::Sharp => t * t,
    }
}

/// Real-time 3D brush stroke (Axiom / WorldPainter style) with height limits.
pub fn apply_brush_stroke(
    world: &mut WorldInstance,
    stroke: &BrushStrokeRequest,
) -> Result<usize> {
    let r = stroke.radius.clamp(1.0, 512.0);
    let r_i = r.ceil() as i32 + 2;
    let cx = stroke.x.round() as i32;
    let cz = stroke.z.round() as i32;

    let min_x = cx - r_i;
    let max_x = cx + r_i;
    let min_z = cz - r_i;
    let max_z = cz + r_i;

    let min_tx = min_x.div_euclid(TILE_SIZE as i32);
    let max_tx = max_x.div_euclid(TILE_SIZE as i32);
    let min_tz = min_z.div_euclid(TILE_SIZE as i32);
    let max_tz = max_z.div_euclid(TILE_SIZE as i32);

    let mut keys = Vec::new();
    for tz in min_tz..=max_tz {
        for tx in min_tx..=max_tx {
            keys.push((tx, tz));
        }
    }
    world.push_undo(&keys)?;

    let mut tiles_map: HashMap<(i32, i32), TileData> = HashMap::new();
    for &k in &keys {
        tiles_map.insert(k, world.clone_tile(k.0, k.1)?);
    }

    let w = (max_x - min_x + 1) as usize;
    let d = (max_z - min_z + 1) as usize;
    let mut buf_h = vec![0.0_f32; w * d];

    for gz in 0..d {
        let wz = min_z + gz as i32;
        let (tz, lz) = block_to_tile_coord(wz);
        for gx in 0..w {
            let wx = min_x + gx as i32;
            let (tx, lx) = block_to_tile_coord(wx);
            let tile = tiles_map.get(&(tx, tz)).unwrap();
            buf_h[gz * w + gx] = tile.heights[lz * TILE_SIZE + lx];
        }
    }

    let target_h = stroke
        .target_height
        .unwrap_or_else(|| buf_h[(d / 2) * w + (w / 2)]);
    let strength = stroke.strength.clamp(0.01, 40.0);
    let world_min_y = (world.config.min_y + 2) as f32;
    let world_max_y = (world.config.max_y - 2) as f32;
    let sea = world.config.sea_level as f32;

    let parsed_biome = stroke.biome.as_deref().and_then(BiomeId::from_name);
    let parsed_mat = stroke.material.as_deref().and_then(MaterialId::from_name);

    for gz in 1..(d - 1) {
        let wz = min_z + gz as i32;
        let (tz, lz) = block_to_tile_coord(wz);
        for gx in 1..(w - 1) {
            let wx = min_x + gx as i32;
            let dx = wx as f64 - stroke.x;
            let dz = wz as f64 - stroke.z;
            let dist = (dx * dx + dz * dz).sqrt() as f32;
            if dist > r {
                continue;
            }
            let falloff = eval_falloff(dist / r, stroke.falloff);
            let idx = gz * w + gx;
            let (tx, lx) = block_to_tile_coord(wx);
            let tile = tiles_map.get_mut(&(tx, tz)).unwrap();
            let tidx = lz * TILE_SIZE + lx;

            let mut h = buf_h[idx];
            match stroke.tool {
                BrushTool::Raise => {
                    h += strength * falloff;
                }
                BrushTool::Lower => {
                    h -= strength * falloff;
                }
                BrushTool::Flatten => {
                    let t = (strength * 0.15 * falloff).clamp(0.0, 1.0);
                    h = lerp(h, target_h, t);
                }
                BrushTool::Smooth => {
                    let avg = (buf_h[idx] * 2.0
                        + buf_h[idx - 1]
                        + buf_h[idx + 1]
                        + buf_h[idx - w]
                        + buf_h[idx + w])
                        / 6.0;
                    let t = (strength * 0.2 * falloff).clamp(0.0, 1.0);
                    h = lerp(h, avg, t);
                }
                BrushTool::Noise => {
                    if let Some(ns) = &stroke.noise {
                        let n = sample_noise_spec(wx as f32, wz as f32, ns);
                        h += n * falloff * (strength * 0.25).clamp(0.05, 1.5);
                    }
                }
                BrushTool::Erode => {
                    // Erosion is applied as a conservative sediment transfer below.
                }
                BrushTool::PaintTemp => {
                    let target = stroke.value.unwrap_or(0.8);
                    let t = (falloff * strength * 0.15).clamp(0.0, 1.0);
                    tile.temperatures[tidx] = lerp(tile.temperatures[tidx], target, t).clamp(-0.6, 2.0);
                }
                BrushTool::PaintMoisture => {
                    let target = stroke.value.unwrap_or(0.8);
                    let t = (falloff * strength * 0.15).clamp(0.0, 1.0);
                    tile.moistures[tidx] = lerp(tile.moistures[tidx], target, t).clamp(0.0, 1.0);
                }
                BrushTool::PaintVegetation => {
                    let target = stroke.value.unwrap_or(200.0);
                    let t = (falloff * strength * 0.2).clamp(0.0, 1.0);
                    tile.vegetation[tidx] = lerp(tile.vegetation[tidx] as f32, target, t)
                        .round()
                        .clamp(0.0, 255.0) as u8;
                }
                BrushTool::PaintBiome => {
                    if let Some(b) = parsed_biome {
                        if falloff > 0.25 {
                            tile.biomes[tidx] = b as u16;
                        }
                    }
                }
                BrushTool::PaintMaterial => {
                    if let Some(m) = parsed_mat {
                        if falloff > 0.25 {
                            tile.materials[tidx] = m as u8;
                        }
                    }
                }
                BrushTool::Water => {
                    let wl = stroke.value.unwrap_or(sea);
                    if falloff > 0.2 {
                        tile.water_levels[tidx] = wl;
                    }
                }
            }

            if let Some(max_lim) = stroke.max_height_limit {
                h = h.min(max_lim);
            }
            if let Some(min_lim) = stroke.min_height_limit {
                h = h.max(min_lim);
            }
            h = h.clamp(world_min_y, world_max_y);
            tile.heights[tidx] = h;
        }
    }

    if matches!(stroke.tool, BrushTool::Erode) {
        let mut erosion_delta = vec![0.0_f32; w * d];
        let talus = 1.25_f32;

        for gz in 1..(d - 1) {
            let wz = min_z + gz as i32;
            for gx in 1..(w - 1) {
                let wx = min_x + gx as i32;
                let dx = wx as f64 - stroke.x;
                let dz = wz as f64 - stroke.z;
                let dist = (dx * dx + dz * dz).sqrt() as f32;
                if dist > r {
                    continue;
                }
                let falloff = eval_falloff(dist / r, stroke.falloff);
                let idx = gz * w + gx;
                let h = buf_h[idx];
                let neighbors = [idx - 1, idx + 1, idx - w, idx + w];
                let excesses = neighbors.map(|ni| (h - buf_h[ni] - talus).max(0.0));
                let total_excess = excesses.iter().sum::<f32>();
                if total_excess <= 0.0 {
                    continue;
                }

                let transfer = (total_excess * 0.25).min(strength * 0.08) * falloff;
                erosion_delta[idx] -= transfer;
                for (neighbor, excess) in neighbors.into_iter().zip(excesses) {
                    if excess > 0.0 {
                        erosion_delta[neighbor] += transfer * excess / total_excess;
                    }
                }
            }
        }

        for gz in 1..(d - 1) {
            let wz = min_z + gz as i32;
            let (tz, lz) = block_to_tile_coord(wz);
            for gx in 1..(w - 1) {
                let delta = erosion_delta[gz * w + gx];
                if delta == 0.0 {
                    continue;
                }
                let wx = min_x + gx as i32;
                let (tx, lx) = block_to_tile_coord(wx);
                let tidx = lz * TILE_SIZE + lx;
                let tile = tiles_map.get_mut(&(tx, tz)).unwrap();
                let mut height = buf_h[gz * w + gx] + delta;
                if let Some(max_lim) = stroke.max_height_limit {
                    height = height.min(max_lim);
                }
                if let Some(min_lim) = stroke.min_height_limit {
                    height = height.max(min_lim);
                }
                tile.heights[tidx] = height.clamp(world_min_y, world_max_y);
            }
        }
    }

    let count = tiles_map.len();
    for (_, tile) in tiles_map {
        world.commit_tile(tile)?;
    }
    world.save_config()?;
    Ok(count)
}
