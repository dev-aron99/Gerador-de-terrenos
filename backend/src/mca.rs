use crate::noise::hash2d;
use crate::terrain::{TileData, WorldInstance, block_to_tile_coord};
use crate::types::{BiomeId, CHUNK_SIZE, CHUNKS_PER_TILE, ExportWorldRequest, MaterialId, TILE_SIZE};
use anyhow::Result;
use flate2::Compression;
use flate2::write::{GzEncoder, ZlibEncoder};
use rayon::prelude::*;
use std::collections::HashMap;
use std::fs::File;
use std::io::Write;
use std::path::Path;
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

/// Minecraft Java 1.21.1 DataVersion
const MC_DATA_VERSION: i32 = 3955;

/// Minimal pure-Rust NBT writer (big-endian as required by Minecraft Java Anvil).
pub struct NbtWriter {
    buf: Vec<u8>,
}

impl NbtWriter {
    pub fn new() -> Self {
        Self { buf: Vec::with_capacity(4096) }
    }

    pub fn into_bytes(self) -> Vec<u8> {
        self.buf
    }

    fn write_str_raw(&mut self, s: &str) {
        let b = s.as_bytes();
        self.buf.extend_from_slice(&(b.len() as u16).to_be_bytes());
        self.buf.extend_from_slice(b);
    }

    fn write_tag_header(&mut self, tag: u8, name: &str) {
        self.buf.push(tag);
        self.write_str_raw(name);
    }

    pub fn begin_root(&mut self, name: &str) {
        self.write_tag_header(10, name);
    }

    pub fn begin_compound(&mut self, name: &str) {
        self.write_tag_header(10, name);
    }

    pub fn end_compound(&mut self) {
        self.buf.push(0); // TAG_End
    }

    pub fn byte(&mut self, name: &str, v: i8) {
        self.write_tag_header(1, name);
        self.buf.push(v as u8);
    }

    pub fn int(&mut self, name: &str, v: i32) {
        self.write_tag_header(3, name);
        self.buf.extend_from_slice(&v.to_be_bytes());
    }

    pub fn long(&mut self, name: &str, v: i64) {
        self.write_tag_header(4, name);
        self.buf.extend_from_slice(&v.to_be_bytes());
    }

    pub fn float(&mut self, name: &str, v: f32) {
        self.write_tag_header(5, name);
        self.buf.extend_from_slice(&v.to_be_bytes());
    }

    pub fn double(&mut self, name: &str, v: f64) {
        self.write_tag_header(6, name);
        self.buf.extend_from_slice(&v.to_be_bytes());
    }

    pub fn string(&mut self, name: &str, v: &str) {
        self.write_tag_header(8, name);
        self.write_str_raw(v);
    }

    pub fn long_array(&mut self, name: &str, data: &[i64]) {
        self.write_tag_header(12, name);
        self.buf.extend_from_slice(&(data.len() as i32).to_be_bytes());
        for &v in data {
            self.buf.extend_from_slice(&v.to_be_bytes());
        }
    }

    pub fn begin_list(&mut self, name: &str, elem_tag: u8, len: usize) {
        self.write_tag_header(9, name);
        self.buf.push(elem_tag);
        self.buf.extend_from_slice(&(len as i32).to_be_bytes());
    }

    pub fn list_string_elem(&mut self, s: &str) {
        self.write_str_raw(s);
    }

    pub fn begin_list_compound_elem(&mut self) {
        // List of compounds has no tag byte or name per element
    }
}

/// Pack palette indices into Minecraft 1.16+ non-spanning u64/i64 array.
fn pack_palette_indices(indices: &[u32], min_bits: usize, palette_len: usize) -> Vec<i64> {
    if palette_len <= 1 {
        return Vec::new();
    }
    let mut bits = min_bits;
    while (1usize << bits) < palette_len {
        bits += 1;
    }
    let per_long = 64 / bits;
    let num_longs = (indices.len() + per_long - 1) / per_long;
    let mut longs = vec![0_i64; num_longs];
    let mask = (1_u64 << bits) - 1;

    for (i, &val) in indices.iter().enumerate() {
        let long_idx = i / per_long;
        let bit_offset = (i % per_long) * bits;
        longs[long_idx] |= ((val as u64 & mask) << bit_offset) as i64;
    }
    longs
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum BlockKind {
    Air,
    Bedrock,
    Deepslate,
    Stone,
    Granite,
    Andesite,
    Diorite,
    Dirt,
    CoarseDirt,
    Podzol,
    Mycelium,
    GrassBlock,
    Sand,
    RedSand,
    Gravel,
    Clay,
    Terracotta,
    MossBlock,
    Mud,
    Water,
    SnowBlock,
    Ice,
    PackedIce,
    OakLog,
    OakLeaves,
    BirchLog,
    BirchLeaves,
    SpruceLog,
    SpruceLeaves,
    CherryLog,
    CherryLeaves,
    JungleLog,
    JungleLeaves,
    AcaciaLog,
    AcaciaLeaves,
    DarkOakLog,
    DarkOakLeaves,
    ShortGrass,
    Cactus,
}

impl BlockKind {
    fn mc_name(self) -> &'static str {
        match self {
            Self::Air => "minecraft:air",
            Self::Bedrock => "minecraft:bedrock",
            Self::Deepslate => "minecraft:deepslate",
            Self::Stone => "minecraft:stone",
            Self::Granite => "minecraft:granite",
            Self::Andesite => "minecraft:andesite",
            Self::Diorite => "minecraft:diorite",
            Self::Dirt => "minecraft:dirt",
            Self::CoarseDirt => "minecraft:coarse_dirt",
            Self::Podzol => "minecraft:podzol",
            Self::Mycelium => "minecraft:mycelium",
            Self::GrassBlock => "minecraft:grass_block",
            Self::Sand => "minecraft:sand",
            Self::RedSand => "minecraft:red_sand",
            Self::Gravel => "minecraft:gravel",
            Self::Clay => "minecraft:clay",
            Self::Terracotta => "minecraft:terracotta",
            Self::MossBlock => "minecraft:moss_block",
            Self::Mud => "minecraft:mud",
            Self::Water => "minecraft:water",
            Self::SnowBlock => "minecraft:snow_block",
            Self::Ice => "minecraft:ice",
            Self::PackedIce => "minecraft:packed_ice",
            Self::OakLog => "minecraft:oak_log",
            Self::OakLeaves => "minecraft:oak_leaves",
            Self::BirchLog => "minecraft:birch_log",
            Self::BirchLeaves => "minecraft:birch_leaves",
            Self::SpruceLog => "minecraft:spruce_log",
            Self::SpruceLeaves => "minecraft:spruce_leaves",
            Self::CherryLog => "minecraft:cherry_log",
            Self::CherryLeaves => "minecraft:cherry_leaves",
            Self::JungleLog => "minecraft:jungle_log",
            Self::JungleLeaves => "minecraft:jungle_leaves",
            Self::AcaciaLog => "minecraft:acacia_log",
            Self::AcaciaLeaves => "minecraft:acacia_leaves",
            Self::DarkOakLog => "minecraft:dark_oak_log",
            Self::DarkOakLeaves => "minecraft:dark_oak_leaves",
            Self::ShortGrass => "minecraft:short_grass",
            Self::Cactus => "minecraft:cactus",
        }
    }
}

fn material_to_block(mat: MaterialId) -> BlockKind {
    match mat {
        MaterialId::GrassBlock => BlockKind::GrassBlock,
        MaterialId::Dirt => BlockKind::Dirt,
        MaterialId::CoarseDirt => BlockKind::CoarseDirt,
        MaterialId::Podzol => BlockKind::Podzol,
        MaterialId::Mycelium => BlockKind::Mycelium,
        MaterialId::Stone => BlockKind::Stone,
        MaterialId::Deepslate => BlockKind::Deepslate,
        MaterialId::Granite => BlockKind::Granite,
        MaterialId::Andesite => BlockKind::Andesite,
        MaterialId::Diorite => BlockKind::Diorite,
        MaterialId::Sand => BlockKind::Sand,
        MaterialId::RedSand => BlockKind::RedSand,
        MaterialId::Gravel => BlockKind::Gravel,
        MaterialId::Clay => BlockKind::Clay,
        MaterialId::SnowBlock => BlockKind::SnowBlock,
        MaterialId::Ice => BlockKind::Ice,
        MaterialId::PackedIce => BlockKind::PackedIce,
        MaterialId::Terracotta => BlockKind::Terracotta,
        MaterialId::MossBlock => BlockKind::MossBlock,
        MaterialId::Mud => BlockKind::Mud,
    }
}

fn tree_blocks_for_biome(biome: BiomeId) -> (BlockKind, BlockKind, i32) {
    match biome {
        BiomeId::BirchForest => (BlockKind::BirchLog, BlockKind::BirchLeaves, 6),
        BiomeId::Taiga | BiomeId::SnowyTaiga | BiomeId::OldGrowthPineTaiga => {
            (BlockKind::SpruceLog, BlockKind::SpruceLeaves, 7)
        }
        BiomeId::CherryGrove => (BlockKind::CherryLog, BlockKind::CherryLeaves, 5),
        BiomeId::Jungle | BiomeId::BambooJungle => (BlockKind::JungleLog, BlockKind::JungleLeaves, 9),
        BiomeId::Savanna => (BlockKind::AcaciaLog, BlockKind::AcaciaLeaves, 5),
        BiomeId::DarkForest => (BlockKind::DarkOakLog, BlockKind::DarkOakLeaves, 5),
        _ => (BlockKind::OakLog, BlockKind::OakLeaves, 5),
    }
}

/// Build a single Minecraft 1.21+ chunk NBT payload.
fn build_chunk_nbt(
    tile: &TileData,
    cx_local: usize,
    cz_local: usize,
    world_min_y: i32,
    world_max_y: i32,
    seed: u64,
    include_vegetation: bool,
) -> Vec<u8> {
    let chunk_wx = tile.tx * CHUNKS_PER_TILE as i32 + cx_local as i32;
    let chunk_wz = tile.tz * CHUNKS_PER_TILE as i32 + cz_local as i32;
    let base_bx = cx_local * CHUNK_SIZE;
    let base_bz = cz_local * CHUNK_SIZE;

    let min_sec = world_min_y.div_euclid(16);
    let max_sec = (world_max_y - 1).div_euclid(16);
    let num_secs = (max_sec - min_sec + 1) as usize;
    let total_height = (world_max_y - world_min_y) as usize;

    // 16 x H x 16 column buffer indexed as ((y - min_y) * 16 + z) * 16 + x
    let mut blocks = vec![BlockKind::Air; CHUNK_SIZE * total_height * CHUNK_SIZE];
    let mut col_surface_y = vec![world_min_y; 256];
    let mut col_biome = vec![BiomeId::Plains; 256];

    for lz in 0..CHUNK_SIZE {
        for lx in 0..CHUNK_SIZE {
            let tx_x = base_bx + lx;
            let tz_z = base_bz + lz;
            let tidx = tz_z * TILE_SIZE + tx_x;
            let surf_y = tile.heights[tidx]
                .round()
                .clamp((world_min_y + 1) as f32, (world_max_y - 10) as f32) as i32;
            let water_y = tile.water_levels[tidx].round() as i32;
            let mat = MaterialId::from_u8(tile.materials[tidx]);
            let biome = BiomeId::from_u16(tile.biomes[tidx]);
            let top_block = material_to_block(mat);

            col_surface_y[lz * 16 + lx] = surf_y.max(water_y);
            col_biome[lz * 16 + lx] = biome;

            let sub_block = match mat {
                MaterialId::Sand => BlockKind::Sand,
                MaterialId::RedSand => BlockKind::RedSand,
                MaterialId::Terracotta => BlockKind::Terracotta,
                MaterialId::Stone | MaterialId::Granite | MaterialId::Andesite | MaterialId::Diorite => {
                    BlockKind::Stone
                }
                _ => BlockKind::Dirt,
            };

            for y in world_min_y..=surf_y {
                let b = if y == world_min_y {
                    BlockKind::Bedrock
                } else if y < 0 {
                    BlockKind::Deepslate
                } else if y < surf_y - 3 {
                    BlockKind::Stone
                } else if y < surf_y {
                    sub_block
                } else {
                    top_block
                };
                let y_off = (y - world_min_y) as usize;
                blocks[(y_off * 16 + lz) * 16 + lx] = b;
            }

            if water_y > surf_y {
                let freeze = tile.temperatures[tidx] < 0.05;
                for y in (surf_y + 1)..=water_y.min(world_max_y - 1) {
                    let y_off = (y - world_min_y) as usize;
                    let b = if freeze && y == water_y {
                        BlockKind::Ice
                    } else {
                        BlockKind::Water
                    };
                    blocks[(y_off * 16 + lz) * 16 + lx] = b;
                }
            } else if include_vegetation {
                let veg = tile.vegetation[tidx];
                let wx = tile.tx * TILE_SIZE as i32 + tx_x as i32;
                let wz = tile.tz * TILE_SIZE as i32 + tz_z as i32;
                let h = hash2d(wx as i64, wz as i64, seed ^ 0xBEEF);

                if biome == BiomeId::Desert && veg > 4 && (h % 290 == 0) && surf_y + 3 < world_max_y {
                    for dy in 1..=3 {
                        let y_off = (surf_y + dy - world_min_y) as usize;
                        blocks[(y_off * 16 + lz) * 16 + lx] = BlockKind::Cactus;
                    }
                } else if veg > 25 && mat == MaterialId::GrassBlock && (h % 24 == 0) && surf_y + 1 < world_max_y {
                    let y_off = (surf_y + 1 - world_min_y) as usize;
                    blocks[(y_off * 16 + lz) * 16 + lx] = BlockKind::ShortGrass;
                }
            }
        }
    }

    // Place deterministic trees inside chunk interior [2..14) so crowns never clip chunk borders
    if include_vegetation {
        for lz in 2..14 {
            for lx in 2..14 {
                let tx_x = base_bx + lx;
                let tz_z = base_bz + lz;
                let tidx = tz_z * TILE_SIZE + tx_x;
                let surf_y = tile.heights[tidx].round() as i32;
                let water_y = tile.water_levels[tidx].round() as i32;
                if water_y > surf_y || surf_y + 12 >= world_max_y {
                    continue;
                }
                let mat = MaterialId::from_u8(tile.materials[tidx]);
                if !matches!(
                    mat,
                    MaterialId::GrassBlock | MaterialId::Podzol | MaterialId::SnowBlock | MaterialId::Mud
                ) {
                    continue;
                }
                let veg = tile.vegetation[tidx] as u64;
                if veg < 30 {
                    continue;
                }

                let wx = tile.tx * TILE_SIZE as i32 + tx_x as i32;
                let wz = tile.tz * TILE_SIZE as i32 + tz_z as i32;
                let h = hash2d(wx as i64, wz as i64, seed ^ 0x7711);
                // Tree probability scales with vegetation_density (max ~1 tree per 22 blocks in dense jungle)
                let threshold = (veg * 110) / 255;
                if (h % 2400) < threshold {
                    let biome = BiomeId::from_u16(tile.biomes[tidx]);
                    let (log, leaves, base_h) = tree_blocks_for_biome(biome);
                    let trunk_h = base_h + ((h >> 8) % 3) as i32;

                    for dy in 1..=trunk_h {
                        let y_off = (surf_y + dy - world_min_y) as usize;
                        blocks[(y_off * 16 + lz) * 16 + lx] = log;
                    }
                    let top = surf_y + trunk_h;
                    for dy in -2..=1_i32 {
                        let r: i32 = if dy == 1 { 1 } else { 2 };
                        let cy = top + dy;
                        if cy < world_min_y || cy >= world_max_y {
                            continue;
                        }
                        let y_off = (cy - world_min_y) as usize;
                        for dz in -r..=r {
                            for dx in -r..=r {
                                if dx.abs() == r && dz.abs() == r && dy != -1 {
                                    continue;
                                }
                                let nx = lx as i32 + dx;
                                let nz = lz as i32 + dz;
                                if nx >= 0 && nx < 16 && nz >= 0 && nz < 16 {
                                    let b_idx = (y_off * 16 + nz as usize) * 16 + nx as usize;
                                    if blocks[b_idx] == BlockKind::Air {
                                        blocks[b_idx] = leaves;
                                    }
                                }
                            }
                        }
                    }
                    col_surface_y[lz * 16 + lx] = col_surface_y[lz * 16 + lx].max(top + 2);
                }
            }
        }
    }

    // Encode Chunk NBT
    let mut nbt = NbtWriter::new();
    nbt.begin_root("");
    nbt.int("DataVersion", MC_DATA_VERSION);
    nbt.int("xPos", chunk_wx);
    nbt.int("zPos", chunk_wz);
    nbt.int("yPos", min_sec);
    nbt.string("Status", "minecraft:full");
    nbt.long("LastUpdate", 0);
    nbt.long("InhabitedTime", 0);
    nbt.byte("isLightOn", 0);

    // Heightmaps (WORLD_SURFACE & MOTION_BLOCKING, 9 bits per height for 384-block range, or dynamic bits)
    let hm_indices: Vec<u32> = col_surface_y
        .iter()
        .map(|&y| (y - world_min_y + 1).max(0) as u32)
        .collect();
    let hm_bits = ((total_height + 2) as f32).log2().ceil().max(9.0) as usize;
    let hm_longs = pack_palette_indices(&hm_indices, hm_bits, 1 << hm_bits);

    nbt.begin_compound("Heightmaps");
    nbt.long_array("WORLD_SURFACE", &hm_longs);
    nbt.long_array("MOTION_BLOCKING", &hm_longs);
    nbt.end_compound();

    let max_surface_y = col_surface_y.iter().copied().max().unwrap_or(world_min_y);

    // Sections
    nbt.begin_list("sections", 10, num_secs);
    for s_idx in 0..num_secs {
        let sec_y = min_sec + s_idx as i32;
        let sec_base_y = sec_y * 16;
        nbt.begin_list_compound_elem();
        nbt.byte("Y", sec_y as i8);

        if sec_base_y > max_surface_y {
            // Fast path: section is 100% air above highest block in chunk
            nbt.begin_compound("block_states");
            nbt.begin_list("palette", 10, 1);
            nbt.begin_list_compound_elem();
            nbt.string("Name", BlockKind::Air.mc_name());
            nbt.end_compound();
            nbt.end_compound();
        } else {
            // Build block palette for this 16x16x16 section with O(1) lookup table
            let mut palette: Vec<BlockKind> = Vec::with_capacity(8);
            let mut pal_lookup = [u32::MAX; 64];
            let mut sec_indices = Vec::with_capacity(4096);

            for ly in 0..16 {
                let y_off = (sec_base_y + ly - world_min_y) as usize;
                let base_off = y_off * 256;
                for i in 0..256 {
                    let b = blocks[base_off + i];
                    let b_id = b as usize;
                    let p_idx = if pal_lookup[b_id] != u32::MAX {
                        pal_lookup[b_id]
                    } else {
                        let id = palette.len() as u32;
                        palette.push(b);
                        pal_lookup[b_id] = id;
                        id
                    };
                    sec_indices.push(p_idx);
                }
            }

            nbt.begin_compound("block_states");
            nbt.begin_list("palette", 10, palette.len());
            for &b in &palette {
                nbt.begin_list_compound_elem();
                nbt.string("Name", b.mc_name());
                nbt.end_compound();
            }
            if palette.len() > 1 {
                let data = pack_palette_indices(&sec_indices, 4, palette.len());
                nbt.long_array("data", &data);
            }
            nbt.end_compound();
        }

        // Biomes 4x4x4 = 64 entries
        let mut b_palette: Vec<BiomeId> = Vec::new();
        let mut b_map: HashMap<u16, u32> = HashMap::new();
        let mut b_indices = Vec::with_capacity(64);
        for _by in 0..4 {
            for bz in 0..4 {
                for bx in 0..4 {
                    let biome = col_biome[(bz * 4) * 16 + (bx * 4)];
                    let key = biome as u16;
                    let idx = if let Some(&id) = b_map.get(&key) {
                        id
                    } else {
                        let id = b_palette.len() as u32;
                        b_palette.push(biome);
                        b_map.insert(key, id);
                        id
                    };
                    b_indices.push(idx);
                }
            }
        }

        nbt.begin_compound("biomes");
        nbt.begin_list("palette", 8, b_palette.len());
        for &b in &b_palette {
            nbt.list_string_elem(b.mc_id());
        }
        if b_palette.len() > 1 {
            let data = pack_palette_indices(&b_indices, 1, b_palette.len());
            nbt.long_array("data", &data);
        }
        nbt.end_compound();

        nbt.end_compound();
    }

    nbt.end_compound();
    nbt.into_bytes()
}

/// Build an entire 512x512 Anvil (.mca) region file in memory.
pub fn build_region_mca(
    tile: &TileData,
    world_min_y: i32,
    world_max_y: i32,
    seed: u64,
    include_vegetation: bool,
) -> Result<Vec<u8>> {
    let chunks_compressed: Vec<Vec<u8>> = (0..(CHUNKS_PER_TILE * CHUNKS_PER_TILE))
        .into_par_iter()
        .map(|idx| {
            let cz = idx / CHUNKS_PER_TILE;
            let cx = idx % CHUNKS_PER_TILE;
            let nbt_bytes = build_chunk_nbt(
                tile,
                cx,
                cz,
                world_min_y,
                world_max_y,
                seed,
                include_vegetation,
            );
            let mut encoder = ZlibEncoder::new(Vec::new(), Compression::fast());
            encoder.write_all(&nbt_bytes).unwrap();
            encoder.finish().unwrap()
        })
        .collect();

    let mut header_locations = [0_u32; 1024];
    let header_timestamps = [0_u32; 1024];
    let mut body = Vec::with_capacity(2 * 1024 * 1024);
    let mut current_sector = 2_u32;

    for (idx, compressed) in chunks_compressed.iter().enumerate() {
        let payload_len = compressed.len() + 1; // +1 for compression type byte (2 = zlib)
        let total_chunk_bytes = 4 + payload_len;
        let sectors = ((total_chunk_bytes + 4095) / 4096) as u32;
        let padded_len = sectors as usize * 4096;

        header_locations[idx] = (current_sector << 8) | (sectors & 0xFF);

        body.extend_from_slice(&(payload_len as u32).to_be_bytes());
        body.push(2); // zlib
        body.extend_from_slice(compressed);
        let pad = padded_len - total_chunk_bytes;
        if pad > 0 {
            body.resize(body.len() + pad, 0);
        }
        current_sector += sectors;
    }

    let mut out = Vec::with_capacity(8192 + body.len());
    for loc in header_locations {
        out.extend_from_slice(&loc.to_be_bytes());
    }
    for ts in header_timestamps {
        out.extend_from_slice(&ts.to_be_bytes());
    }
    out.extend_from_slice(&body);
    Ok(out)
}

/// Build gzipped `level.dat` for Minecraft Java 1.21+.
fn build_level_dat(
    world_name: &str,
    seed: u64,
    spawn_x: i32,
    spawn_y: i32,
    spawn_z: i32,
) -> Result<Vec<u8>> {
    let mut nbt = NbtWriter::new();
    nbt.begin_root("");
    nbt.begin_compound("Data");
    nbt.int("DataVersion", MC_DATA_VERSION);
    nbt.int("version", 19133);
    nbt.string("LevelName", world_name);
    nbt.int("GameType", 1); // Creative by default so admin can inspect immediately
    nbt.byte("allowCommands", 1);
    nbt.byte("initialized", 1);
    nbt.int("SpawnX", spawn_x);
    nbt.int("SpawnY", spawn_y);
    nbt.int("SpawnZ", spawn_z);
    nbt.long("Time", 6000);
    nbt.long("DayTime", 6000);
    nbt.begin_compound("Version");
    nbt.int("Id", MC_DATA_VERSION);
    nbt.string("Name", "1.21.1");
    nbt.byte("Snapshot", 0);
    nbt.end_compound();

    nbt.begin_compound("WorldGenSettings");
    nbt.long("seed", seed as i64);
    nbt.byte("generate_features", 0);
    nbt.begin_compound("dimensions");
    nbt.begin_compound("minecraft:overworld");
    nbt.string("type", "minecraft:overworld");
    nbt.begin_compound("generator");
    nbt.string("type", "minecraft:flat");
    nbt.begin_compound("settings");
    nbt.string("biome", "minecraft:plains");
    nbt.begin_list("layers", 10, 0);
    nbt.end_compound();
    nbt.end_compound();
    nbt.end_compound();
    nbt.end_compound();
    nbt.end_compound();

    nbt.end_compound();
    nbt.end_compound();

    let mut gz = GzEncoder::new(Vec::new(), Compression::default());
    gz.write_all(&nbt.into_bytes())?;
    Ok(gz.finish()?)
}

/// Export requested bounding box of regions to a Minecraft 1.21+ world `.zip`.
pub fn export_world_zip<F>(
    world: &mut WorldInstance,
    req: &ExportWorldRequest,
    out_zip_path: &Path,
    mut on_progress: F,
) -> Result<()>
where
    F: FnMut(usize, usize),
{
    let min_tx = req.min_x.div_euclid(TILE_SIZE as i32);
    let max_tx = req.max_x.div_euclid(TILE_SIZE as i32);
    let min_tz = req.min_z.div_euclid(TILE_SIZE as i32);
    let max_tz = req.max_z.div_euclid(TILE_SIZE as i32);

    let mut regions = Vec::new();
    for tz in min_tz..=max_tz {
        for tx in min_tx..=max_tx {
            regions.push((tx, tz));
        }
    }

    let total = regions.len();
    on_progress(0, total);

    let file = File::create(out_zip_path)?;
    let mut zip = ZipWriter::new(file);
    let opts = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);

    let cfg = world.config.clone();
    let spawn_x = (req.min_x + req.max_x) / 2;
    let spawn_z = (req.min_z + req.max_z) / 2;
    let (stx, slx) = block_to_tile_coord(spawn_x);
    let (stz, slz) = block_to_tile_coord(spawn_z);
    let spawn_tile = world.get_or_load_tile(stx, stz)?;
    let spawn_y = spawn_tile.heights[slz * TILE_SIZE + slx].ceil() as i32 + 2;

    let world_folder = cfg
        .name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect::<String>();
    let prefix = if world_folder.is_empty() {
        "terraforge_world".to_string()
    } else {
        world_folder
    };

    // Write level.dat
    let level_dat = build_level_dat(&cfg.name, cfg.seed, spawn_x, spawn_y, spawn_z)?;
    zip.start_file(format!("{}/level.dat", prefix), opts)?;
    zip.write_all(&level_dat)?;

    // Optional datapack for custom height limits (e.g. -64..384 or up to 1024)
    if req.include_datapack {
        let total_h = ((cfg.max_y - cfg.min_y + 15) / 16) * 16;
        zip.start_file(format!("{}/datapacks/terraforge_world/pack.mcmeta", prefix), opts)?;
        zip.write_all(
            br#"{
  "pack": {
    "pack_format": 48,
    "description": "TerraForge MC custom height & worldgen configuration (MC 1.21+)"
  }
}"#,
        )?;

        let dim_type = format!(
            r##"{{
  "ultrawarm": false,
  "natural": true,
  "piglin_safe": false,
  "respawn_anchor_works": true,
  "bed_works": true,
  "has_raids": true,
  "has_skylight": true,
  "has_ceiling": false,
  "coordinate_scale": 1.0,
  "ambient_light": 0.0,
  "logical_height": {total_h},
  "infiniburn": "#minecraft:infiniburn_overworld",
  "effects": "minecraft:overworld",
  "min_y": {min_y},
  "height": {total_h},
  "monster_spawn_light_level": {{
    "type": "minecraft:uniform",
    "min_inclusive": 0,
    "max_inclusive": 7
  }},
  "monster_spawn_block_light_limit": 0
}}"##,
            min_y = cfg.min_y,
            total_h = total_h
        );
        zip.start_file(
            format!(
                "{}/datapacks/terraforge_world/data/minecraft/dimension_type/overworld.json",
                prefix
            ),
            opts,
        )?;
        zip.write_all(dim_type.as_bytes())?;
    }

    // Stream each Anvil region (.mca)
    for (idx, &(tx, tz)) in regions.iter().enumerate() {
        let tile = world.get_or_load_tile(tx, tz)?;
        let mca_bytes = build_region_mca(
            &tile,
            cfg.min_y,
            cfg.max_y,
            cfg.seed,
            req.include_vegetation,
        )?;
        zip.start_file(format!("{}/region/r.{}.{}.mca", prefix, tx, tz), opts)?;
        zip.write_all(&mca_bytes)?;
        on_progress(idx + 1, total);
    }

    zip.finish()?;
    Ok(())
}
