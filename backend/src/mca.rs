use crate::noise::{hash2d, noise3, simplex2, splitmix64};
use crate::terrain::{TileData, WorldInstance, block_to_tile_coord};
use crate::types::{
    BiomeId, CHUNK_SIZE, CHUNKS_PER_TILE, ExportDatapackFile, ExportManifestResponse,
    ExportWorldRequest, MaterialId, TILE_SIZE, UndergroundConfig, encode_b64,
};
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
    Lava,
    Tuff,
    CoalOre,
    DeepslateCoalOre,
    CopperOre,
    DeepslateCopperOre,
    IronOre,
    DeepslateIronOre,
    GoldOre,
    DeepslateGoldOre,
    RedstoneOre,
    DeepslateRedstoneOre,
    LapisOre,
    DeepslateLapisOre,
    DiamondOre,
    DeepslateDiamondOre,
    EmeraldOre,
    DeepslateEmeraldOre,
    Basalt,
    Blackstone,
    MagmaBlock,
    Obsidian,
    YellowTerracotta,
    YellowConcretePowder,
    PaleMossBlock,
    PaleMossCarpet,
    PaleHangingMoss,
    PaleOakLog,
    PaleOakLeaves,
    ClosedEyeblossom,
    OrangeTerracotta,
    RedTerracotta,
    BrownTerracotta,
    WhiteTerracotta,
    LightGrayTerracotta,
    Sandstone,
    RedSandstone,
    RootedDirt,
    HangingRoots,
    SporeBlossom,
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
            Self::Lava => "minecraft:lava",
            Self::Tuff => "minecraft:tuff",
            Self::CoalOre => "minecraft:coal_ore",
            Self::DeepslateCoalOre => "minecraft:deepslate_coal_ore",
            Self::CopperOre => "minecraft:copper_ore",
            Self::DeepslateCopperOre => "minecraft:deepslate_copper_ore",
            Self::IronOre => "minecraft:iron_ore",
            Self::DeepslateIronOre => "minecraft:deepslate_iron_ore",
            Self::GoldOre => "minecraft:gold_ore",
            Self::DeepslateGoldOre => "minecraft:deepslate_gold_ore",
            Self::RedstoneOre => "minecraft:redstone_ore",
            Self::DeepslateRedstoneOre => "minecraft:deepslate_redstone_ore",
            Self::LapisOre => "minecraft:lapis_ore",
            Self::DeepslateLapisOre => "minecraft:deepslate_lapis_ore",
            Self::DiamondOre => "minecraft:diamond_ore",
            Self::DeepslateDiamondOre => "minecraft:deepslate_diamond_ore",
            Self::EmeraldOre => "minecraft:emerald_ore",
            Self::DeepslateEmeraldOre => "minecraft:deepslate_emerald_ore",
            Self::Basalt => "minecraft:basalt",
            Self::Blackstone => "minecraft:blackstone",
            Self::MagmaBlock => "minecraft:magma_block",
            Self::Obsidian => "minecraft:obsidian",
            Self::YellowTerracotta => "minecraft:yellow_terracotta",
            Self::YellowConcretePowder => "minecraft:yellow_concrete_powder",
            Self::PaleMossBlock => "minecraft:pale_moss_block",
            Self::PaleMossCarpet => "minecraft:pale_moss_carpet",
            Self::PaleHangingMoss => "minecraft:pale_hanging_moss",
            Self::PaleOakLog => "minecraft:pale_oak_log",
            Self::PaleOakLeaves => "minecraft:pale_oak_leaves",
            Self::ClosedEyeblossom => "minecraft:closed_eyeblossom",
            Self::OrangeTerracotta => "minecraft:orange_terracotta",
            Self::RedTerracotta => "minecraft:red_terracotta",
            Self::BrownTerracotta => "minecraft:brown_terracotta",
            Self::WhiteTerracotta => "minecraft:white_terracotta",
            Self::LightGrayTerracotta => "minecraft:light_gray_terracotta",
            Self::Sandstone => "minecraft:sandstone",
            Self::RedSandstone => "minecraft:red_sandstone",
            Self::RootedDirt => "minecraft:rooted_dirt",
            Self::HangingRoots => "minecraft:hanging_roots",
            Self::SporeBlossom => "minecraft:spore_blossom",
        }
    }
}

#[inline]
fn tile_height_at(tile: &TileData, x: i32, z: i32, world_min_y: i32, world_max_y: i32) -> i32 {
    let cx = x.clamp(0, TILE_SIZE as i32 - 1) as usize;
    let cz = z.clamp(0, TILE_SIZE as i32 - 1) as usize;
    tile.heights[cz * TILE_SIZE + cx]
        .round()
        .clamp((world_min_y + 1) as f32, (world_max_y - 10) as f32) as i32
}

/// Horizontal sedimentary strata bands for Badlands / Canyons walls (with gentle geological undulation).
fn badlands_strata_block(wx: i32, y: i32, wz: i32, seed: u64) -> BlockKind {
    let wave = (simplex2(wx as f32 / 140.0, wz as f32 / 140.0, seed ^ 0xBADA) * 3.0).round() as i32;
    let band = (y + wave).rem_euclid(18);
    match band {
        0 | 1 | 2 => BlockKind::Terracotta,
        3 | 4 => BlockKind::OrangeTerracotta,
        5 => BlockKind::RedTerracotta,
        6 | 7 => BlockKind::Terracotta,
        8 | 9 => BlockKind::BrownTerracotta,
        10 => BlockKind::YellowTerracotta,
        11 | 12 => BlockKind::Terracotta,
        13 => BlockKind::WhiteTerracotta,
        14 => BlockKind::LightGrayTerracotta,
        15 | 16 => BlockKind::OrangeTerracotta,
        _ => BlockKind::BrownTerracotta,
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
        MaterialId::Basalt => BlockKind::Basalt,
        MaterialId::Blackstone => BlockKind::Blackstone,
        MaterialId::MagmaBlock => BlockKind::MagmaBlock,
        MaterialId::Obsidian => BlockKind::Obsidian,
        MaterialId::Lava => BlockKind::Lava,
        MaterialId::SulfurCrust => BlockKind::YellowConcretePowder,
        MaterialId::YellowTerracotta => BlockKind::YellowTerracotta,
        MaterialId::PaleMossBlock => BlockKind::PaleMossBlock,
        MaterialId::Tuff => BlockKind::Tuff,
    }
}

fn tree_blocks_for_biome(biome: BiomeId) -> (BlockKind, BlockKind, i32) {
    match biome {
        BiomeId::BirchForest | BiomeId::OldGrowthBirchForest => {
            (BlockKind::BirchLog, BlockKind::BirchLeaves, 9)
        }
        BiomeId::Taiga | BiomeId::SnowyTaiga | BiomeId::OldGrowthPineTaiga => {
            (BlockKind::SpruceLog, BlockKind::SpruceLeaves, 10)
        }
        BiomeId::SnowyPlains => (BlockKind::SpruceLog, BlockKind::SpruceLeaves, 8),
        BiomeId::CherryGrove => (BlockKind::CherryLog, BlockKind::CherryLeaves, 8),
        BiomeId::Jungle | BiomeId::BambooJungle => (BlockKind::JungleLog, BlockKind::JungleLeaves, 12),
        BiomeId::Savanna => (BlockKind::AcaciaLog, BlockKind::AcaciaLeaves, 8),
        BiomeId::DarkForest => (BlockKind::DarkOakLog, BlockKind::DarkOakLeaves, 8),
        BiomeId::PaleGarden => (BlockKind::PaleOakLog, BlockKind::PaleOakLeaves, 9),
        _ => (BlockKind::OakLog, BlockKind::OakLeaves, 7),
    }
}

fn place_ore_vein(
    blocks: &mut [BlockKind],
    world_min_y: i32,
    world_max_y: i32,
    cx: i32,
    cy: i32,
    cz: i32,
    vein_size: usize,
    normal_ore: BlockKind,
    deepslate_ore: BlockKind,
    rng: &mut u64,
) {
    let mut x = cx;
    let mut y = cy;
    let mut z = cz;
    for _ in 0..vein_size {
        if x >= 0 && x < 16 && z >= 0 && z < 16 && y > world_min_y && y < world_max_y {
            let y_off = (y - world_min_y) as usize;
            let idx = (y_off * 16 + z as usize) * 16 + x as usize;
            match blocks[idx] {
                BlockKind::Stone => blocks[idx] = normal_ore,
                BlockKind::Deepslate => blocks[idx] = deepslate_ore,
                _ => {}
            }
        }
        *rng = splitmix64(*rng);
        match *rng % 6 {
            0 => x += 1,
            1 => x -= 1,
            2 => y += 1,
            3 => y -= 1,
            4 => z += 1,
            _ => z -= 1,
        }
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
    underground: &UndergroundConfig,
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
    let mut col_solid_y = vec![world_min_y; 256];
    let mut col_water_y = vec![world_min_y; 256];
    let mut col_biome = vec![BiomeId::Plains; 256];
    let mut col_drop = [0_i32; 256];
    let mut col_min_rad4_y = vec![world_min_y; 256];

    const RAD4_OFFSETS: [(i32, i32); 12] = [
        (2, 0),
        (-2, 0),
        (0, 2),
        (0, -2),
        (4, 0),
        (-4, 0),
        (0, 4),
        (0, -4),
        (3, 3),
        (3, -3),
        (-3, 3),
        (-3, -3),
    ];

    for lz in 0..CHUNK_SIZE {
        for lx in 0..CHUNK_SIZE {
            let col_idx = lz * 16 + lx;
            let tx_x = base_bx + lx;
            let tz_z = base_bz + lz;
            let tx_i = tx_x as i32;
            let tz_i = tz_z as i32;
            let tidx = tz_z * TILE_SIZE + tx_x;
            let surf_y = tile.heights[tidx]
                .round()
                .clamp((world_min_y + 1) as f32, (world_max_y - 10) as f32) as i32;
            let water_y = tile.water_levels[tidx].round() as i32;
            let mat = MaterialId::from_u8(tile.materials[tidx]);
            let biome = BiomeId::from_u16(tile.biomes[tidx]);
            let top_block = material_to_block(mat);

            let h_xm = tile_height_at(tile, tx_i - 1, tz_i, world_min_y, world_max_y);
            let h_xp = tile_height_at(tile, tx_i + 1, tz_i, world_min_y, world_max_y);
            let h_zm = tile_height_at(tile, tx_i, tz_i - 1, world_min_y, world_max_y);
            let h_zp = tile_height_at(tile, tx_i, tz_i + 1, world_min_y, world_max_y);
            let min_nbr1_y = h_xm.min(h_xp).min(h_zm).min(h_zp);
            let drop = (surf_y - min_nbr1_y).max(0);

            let mut min_rad4_y = min_nbr1_y;
            for &(ox, oz) in &RAD4_OFFSETS {
                min_rad4_y = min_rad4_y.min(tile_height_at(tile, tx_i + ox, tz_i + oz, world_min_y, world_max_y));
            }

            col_surface_y[col_idx] = surf_y.max(water_y);
            col_solid_y[col_idx] = surf_y;
            col_water_y[col_idx] = water_y;
            col_biome[col_idx] = biome;
            col_drop[col_idx] = drop;
            col_min_rad4_y[col_idx] = min_rad4_y;

            let wx = tile.tx * TILE_SIZE as i32 + tx_i;
            let wz = tile.tz * TILE_SIZE as i32 + tz_i;

            let sub_block = match mat {
                MaterialId::Sand => BlockKind::Sandstone,
                MaterialId::RedSand => BlockKind::RedSandstone,
                MaterialId::Terracotta => BlockKind::Terracotta,
                MaterialId::SulfurCrust | MaterialId::YellowTerracotta => BlockKind::YellowTerracotta,
                MaterialId::Tuff => BlockKind::Tuff,
                MaterialId::Basalt
                | MaterialId::Blackstone
                | MaterialId::Obsidian
                | MaterialId::MagmaBlock
                | MaterialId::Lava => BlockKind::Basalt,
                MaterialId::Stone | MaterialId::Granite | MaterialId::Andesite | MaterialId::Diorite => {
                    BlockKind::Stone
                }
                _ => BlockKind::Dirt,
            };

            let cliff_rock = match biome {
                BiomeId::VolcanicPeaks | BiomeId::LavaRiver => BlockKind::Basalt,
                BiomeId::SulfurBasin | BiomeId::PaleGarden => BlockKind::Tuff,
                _ => BlockKind::Stone,
            };

            let top_consolidated = if drop >= 2 {
                match top_block {
                    BlockKind::Sand => BlockKind::Sandstone,
                    BlockKind::RedSand => BlockKind::RedSandstone,
                    BlockKind::YellowConcretePowder => BlockKind::YellowTerracotta,
                    other => other,
                }
            } else {
                top_block
            };

            let exposed_floor_y = (min_nbr1_y - 2).max(world_min_y + 1);

            for y in world_min_y..=surf_y {
                let mut b = if y == world_min_y {
                    BlockKind::Bedrock
                } else if y < 0 {
                    BlockKind::Deepslate
                } else if biome == BiomeId::Badlands && y >= exposed_floor_y {
                    if mat == MaterialId::RedSand && drop <= 1 {
                        if y == surf_y {
                            BlockKind::RedSand
                        } else if y >= surf_y - 3 {
                            BlockKind::RedSandstone
                        } else {
                            badlands_strata_block(wx, y, wz, seed)
                        }
                    } else {
                        badlands_strata_block(wx, y, wz, seed)
                    }
                } else if y < surf_y - 3 {
                    BlockKind::Stone
                } else if y < surf_y {
                    sub_block
                } else {
                    top_consolidated
                };

                // Replace soft topsoil / loose blocks on exposed steep cliff faces with solid bedrock cliff stone
                if biome != BiomeId::Badlands && drop >= 3 && y >= exposed_floor_y {
                    if matches!(
                        b,
                        BlockKind::GrassBlock
                            | BlockKind::Dirt
                            | BlockKind::CoarseDirt
                            | BlockKind::Podzol
                            | BlockKind::Sand
                            | BlockKind::RedSand
                            | BlockKind::PaleMossBlock
                            | BlockKind::YellowConcretePowder
                    ) {
                        b = cliff_rock;
                    }
                }

                let y_off = (y - world_min_y) as usize;
                blocks[(y_off * 16 + lz) * 16 + lx] = b;
            }

            if water_y > surf_y {
                let is_lava_fluid = biome == BiomeId::LavaRiver || mat == MaterialId::Lava;
                let freeze = !is_lava_fluid && tile.temperatures[tidx] < 0.05;
                for y in (surf_y + 1)..=water_y.min(world_max_y - 1) {
                    let y_off = (y - world_min_y) as usize;
                    let b = if is_lava_fluid {
                        BlockKind::Lava
                    } else if freeze && y == water_y {
                        BlockKind::Ice
                    } else {
                        BlockKind::Water
                    };
                    blocks[(y_off * 16 + lz) * 16 + lx] = b;
                }
            } else if include_vegetation && drop < 2 {
                let veg = tile.vegetation[tidx];
                let h = hash2d(wx as i64, wz as i64, seed ^ 0xBEEF);

                if biome == BiomeId::Desert && veg > 4 && (h % 290 == 0) && surf_y + 3 < world_max_y {
                    for dy in 1..=3 {
                        let y_off = (surf_y + dy - world_min_y) as usize;
                        blocks[(y_off * 16 + lz) * 16 + lx] = BlockKind::Cactus;
                    }
                } else if biome == BiomeId::PaleGarden
                    && matches!(mat, MaterialId::PaleMossBlock | MaterialId::GrassBlock)
                    && surf_y + 1 < world_max_y
                {
                    let y_off = (surf_y + 1 - world_min_y) as usize;
                    if h % 47 == 0 {
                        blocks[(y_off * 16 + lz) * 16 + lx] = BlockKind::ClosedEyeblossom;
                    } else if h % 9 == 0 {
                        blocks[(y_off * 16 + lz) * 16 + lx] = BlockKind::PaleMossCarpet;
                    }
                } else if biome == BiomeId::SulfurBasin
                    && (h % 180 == 0)
                    && surf_y + 2 < world_max_y
                {
                    // Small steaming sulfur/basalt fumarole chimney
                    let y1 = (surf_y + 1 - world_min_y) as usize;
                    let y2 = (surf_y + 2 - world_min_y) as usize;
                    blocks[(y1 * 16 + lz) * 16 + lx] = BlockKind::Basalt;
                    blocks[(y2 * 16 + lz) * 16 + lx] = BlockKind::MagmaBlock;
                } else if veg > 25 && mat == MaterialId::GrassBlock && (h % 24 == 0) && surf_y + 1 < world_max_y {
                    let y_off = (surf_y + 1 - world_min_y) as usize;
                    blocks[(y_off * 16 + lz) * 16 + lx] = BlockKind::ShortGrass;
                }
            }
        }
    }

    // Keep full crowns inside each chunk so neighboring chunk generation stays deterministic.
    if include_vegetation {
        for lz in 3..13 {
            for lx in 3..13 {
                let tx_x = base_bx + lx;
                let tz_z = base_bz + lz;
                let tidx = tz_z * TILE_SIZE + tx_x;
                let surf_y = tile.heights[tidx].round() as i32;
                let water_y = tile.water_levels[tidx].round() as i32;
                if water_y > surf_y || surf_y + 28 >= world_max_y || col_drop[lz * 16 + lx] >= 2 {
                    continue;
                }
                let mat = MaterialId::from_u8(tile.materials[tidx]);
                if !matches!(
                    mat,
                    MaterialId::GrassBlock
                        | MaterialId::Podzol
                        | MaterialId::SnowBlock
                        | MaterialId::Mud
                        | MaterialId::PaleMossBlock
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
                let biome = BiomeId::from_u16(tile.biomes[tidx]);
                let is_giant = biome == BiomeId::OldGrowthBirchForest;
                if is_giant && (lx > 10 || lz > 10) {
                    continue;
                }
                let threshold = (veg * 110) / 255;
                if (h % 2400) < threshold {
                    if blocks[((surf_y + 1 - world_min_y) as usize * 16 + lz) * 16 + lx]
                        != BlockKind::Air
                    {
                        continue;
                    }
                    let (log, leaves, base_h) = tree_blocks_for_biome(biome);
                    let trunk_h = if is_giant {
                        15 + ((h >> 8) % 8) as i32
                    } else {
                        base_h + ((h >> 8) % 4) as i32
                    };

                    if is_giant {
                        for dy in 1..=trunk_h {
                            let y_off = (surf_y + dy - world_min_y) as usize;
                            for dz in 0..2 {
                                for dx in 0..2 {
                                    blocks[(y_off * 16 + lz + dz) * 16 + lx + dx] = log;
                                }
                            }
                        }
                    } else {
                        for dy in 1..=trunk_h {
                            let y_off = (surf_y + dy - world_min_y) as usize;
                            blocks[(y_off * 16 + lz) * 16 + lx] = log;
                        }
                    }
                    let top = surf_y + trunk_h;
                    let crown_layers: &[(i32, i32)] = if is_giant {
                        &[(-5, 1), (-4, 2), (-3, 3), (-2, 4), (-1, 4), (0, 3), (1, 2), (2, 1)]
                    } else {
                        &[(-3, 1), (-2, 2), (-1, 3), (0, 3), (1, 2), (2, 1)]
                    };
                    let trunk_offset = if is_giant { 1 } else { 0 };
                    for &(dy, r) in crown_layers {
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
                                let nx = lx as i32 + dx + trunk_offset;
                                let nz = lz as i32 + dz + trunk_offset;
                                if nx >= 0 && nx < 16 && nz >= 0 && nz < 16 {
                                    let b_idx = (y_off * 16 + nz as usize) * 16 + nx as usize;
                                    if blocks[b_idx] == BlockKind::Air {
                                        blocks[b_idx] = leaves;
                                    }
                                    if biome == BiomeId::PaleGarden && dy == -2 && (dx.abs() == 2 || dz.abs() == 2) {
                                        let hang_len = 1 + ((h.wrapping_add((dx + dz + 9) as u64)) % 2) as i32;
                                        for hy in 1..=hang_len {
                                            let py = cy - hy;
                                            if py > surf_y + 1 && py >= world_min_y {
                                                let p_off = (py - world_min_y) as usize;
                                                let h_idx = (p_off * 16 + nz as usize) * 16 + nx as usize;
                                                if blocks[h_idx] == BlockKind::Air {
                                                    blocks[h_idx] = BlockKind::PaleHangingMoss;
                                                }
                                            }
                                        }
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

    // 1.5 Underground: 4x4x4 Trilinear 3D Caves + Deterministic Ore Veins
    let max_solid_y = col_solid_y.iter().copied().max().unwrap_or(world_min_y);
    if underground.caves_enabled && underground.cave_density > 0.01 && max_solid_y > world_min_y + 6 {
        let cave_top_y = (max_solid_y - 1).min(world_max_y - 2);
        let ny_coarse = ((cave_top_y - world_min_y) / 4 + 2).max(2) as usize;
        let mut grid = vec![0.0_f32; 5 * 5 * ny_coarse];

        let base_wx = chunk_wx * 16;
        let base_wz = chunk_wz * 16;

        for cy in 0..ny_coarse {
            let wy = (world_min_y + (cy as i32) * 4) as f32;
            let deep_bias = if wy < 28.0 { 0.14 } else { -0.08 * ((wy - 28.0) / 80.0).clamp(0.0, 1.5) };
            for cz_c in 0..5 {
                let wz = (base_wz + (cz_c as i32) * 4) as f32;
                for cx_c in 0..5 {
                    let wx = (base_wx + (cx_c as i32) * 4) as f32;
                    let cheese = noise3(wx / 46.0, wy / 26.0, wz / 46.0, seed ^ 0xCA01) + deep_bias;
                    let sp1 = noise3(wx / 32.0, wy / 22.0, wz / 32.0, seed ^ 0xCA02);
                    let sp2 = noise3(wx / 32.0 + 73.1, wy / 22.0 - 41.7, wz / 32.0 + 19.4, seed ^ 0xCA03);
                    let spaghetti = 1.0 - (sp1.abs() + sp2.abs()) * 1.15;
                    grid[(cy * 5 + cz_c) * 5 + cx_c] = cheese.max(spaghetti);
                }
            }
        }

        let density = underground.cave_density.clamp(0.0, 1.0);
        let threshold = 0.92 + (0.44 - 0.92) * density;

        for lz in 0..CHUNK_SIZE {
            let cz_c = lz / 4;
            let fz = (lz % 4) as f32 * 0.25;
            for lx in 0..CHUNK_SIZE {
                let cx_c = lx / 4;
                let fx = (lx % 4) as f32 * 0.25;
                let col_idx = lz * 16 + lx;
                let surf_y = col_solid_y[col_idx];
                let water_y = col_water_y[col_idx];
                let min_rad4_y = col_min_rad4_y[col_idx];
                let local_relief = (surf_y - min_rad4_y).max(0);

                // Protect ocean/lake beds, exposed cliffs/canyon walls, and optional surface seal
                let max_carve_y = if water_y > surf_y {
                    surf_y - 6
                } else if local_relief >= 5 {
                    min_rad4_y - 5
                } else if underground.surface_openings {
                    surf_y - 2
                } else {
                    surf_y - 9
                };

                if max_carve_y <= world_min_y + 2 {
                    continue;
                }

                for y in (world_min_y + 2)..=max_carve_y {
                    let y_off = (y - world_min_y) as usize;
                    let cy = y_off / 4;
                    if cy + 1 >= ny_coarse {
                        continue;
                    }
                    let fy = (y_off % 4) as f32 * 0.25;

                    let idx000 = (cy * 5 + cz_c) * 5 + cx_c;
                    let idx100 = idx000 + 1;
                    let idx010 = idx000 + 5;
                    let idx110 = idx010 + 1;
                    let idx001 = idx000 + 25;
                    let idx101 = idx001 + 1;
                    let idx011 = idx001 + 5;
                    let idx111 = idx011 + 1;

                    let c00 = grid[idx000] + (grid[idx100] - grid[idx000]) * fx;
                    let c10 = grid[idx010] + (grid[idx110] - grid[idx010]) * fx;
                    let c01 = grid[idx001] + (grid[idx101] - grid[idx001]) * fx;
                    let c11 = grid[idx011] + (grid[idx111] - grid[idx011]) * fx;

                    let c0 = c00 + (c10 - c00) * fz;
                    let c1 = c01 + (c11 - c01) * fz;
                    let val = c0 + (c1 - c0) * fy;

                    if val > threshold {
                        let b_idx = (y_off * 16 + lz) * 16 + lx;
                        blocks[b_idx] = if y <= underground.lava_level {
                            BlockKind::Lava
                        } else {
                            BlockKind::Air
                        };
                    }
                }
            }
        }

        // Prevent loose gravity blocks from hovering directly over carved cave openings
        for lz in 0..CHUNK_SIZE {
            for lx in 0..CHUNK_SIZE {
                let col_idx = lz * 16 + lx;
                let surf_y = col_solid_y[col_idx];
                if surf_y <= world_min_y + 2 {
                    continue;
                }
                for y in (world_min_y + 2)..=surf_y {
                    let y_off = (y - world_min_y) as usize;
                    let b_idx = (y_off * 16 + lz) * 16 + lx;
                    let below_idx = ((y_off - 1) * 16 + lz) * 16 + lx;
                    if matches!(blocks[below_idx], BlockKind::Air | BlockKind::Lava | BlockKind::Water) {
                        blocks[b_idx] = match blocks[b_idx] {
                            BlockKind::Sand => BlockKind::Sandstone,
                            BlockKind::RedSand => BlockKind::RedSandstone,
                            BlockKind::Gravel => BlockKind::Stone,
                            BlockKind::YellowConcretePowder => BlockKind::YellowTerracotta,
                            other => other,
                        };
                    }
                }

                // Add cave-specific floor and ceiling details after carving.
                for lz in 0..CHUNK_SIZE {
                    for lx in 0..CHUNK_SIZE {
                        let col_idx = lz * 16 + lx;
                        let tx_x = base_bx + lx;
                        let tz_z = base_bz + lz;
                        let tidx = tz_z * TILE_SIZE + tx_x;
                        let temperature = tile.temperatures[tidx];
                        let moisture = tile.moistures[tidx];
                        let lush = temperature > 0.05 && moisture > 0.68;
                        let frozen = temperature < 0.05;
                        if (!lush && !frozen) || col_water_y[col_idx] > col_solid_y[col_idx] {
                            continue;
                        }

                        let wx = tile.tx * TILE_SIZE as i32 + tx_x as i32;
                        let wz = tile.tz * TILE_SIZE as i32 + tz_z as i32;
                        let max_carve_y = (col_solid_y[col_idx] - if underground.surface_openings { 2 } else { 9 })
                            .min(world_max_y - 2);
                        for y in (world_min_y + 3)..=max_carve_y {
                            let y_off = (y - world_min_y) as usize;
                            let cave_idx = (y_off * 16 + lz) * 16 + lx;
                            if blocks[cave_idx] != BlockKind::Air {
                                continue;
                            }
                            let below_idx = ((y_off - 1) * 16 + lz) * 16 + lx;
                            let above_idx = ((y_off + 1) * 16 + lz) * 16 + lx;
                            let detail_hash = hash2d(wx as i64, (wz as i64).wrapping_add(y as i64), seed ^ 0xCAFE);

                            if lush {
                                if matches!(blocks[below_idx], BlockKind::Stone | BlockKind::Deepslate)
                                    && detail_hash % 5 == 0
                                {
                                    blocks[below_idx] = if detail_hash % 15 == 0 {
                                        BlockKind::Clay
                                    } else {
                                        BlockKind::MossBlock
                                    };
                                }
                                if matches!(blocks[above_idx], BlockKind::Stone | BlockKind::Deepslate)
                                    && detail_hash % 41 == 0
                                {
                                    blocks[cave_idx] = if detail_hash % 82 == 0 {
                                        BlockKind::SporeBlossom
                                    } else {
                                        BlockKind::HangingRoots
                                    };
                                }
                            } else if matches!(blocks[below_idx], BlockKind::Stone | BlockKind::Deepslate)
                                && detail_hash % 4 == 0
                            {
                                blocks[below_idx] = if detail_hash % 20 == 0 {
                                    BlockKind::PackedIce
                                } else {
                                    BlockKind::Ice
                                };
                                if detail_hash % 29 == 0 {
                                    let spike_height = 1 + ((detail_hash >> 8) % 3) as usize;
                                    for rise in 0..spike_height {
                                        let spike_idx = cave_idx + rise * 256;
                                        if y + rise as i32 <= max_carve_y && blocks[spike_idx] == BlockKind::Air {
                                            blocks[spike_idx] = BlockKind::PackedIce;
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    if underground.ores_enabled && max_solid_y > world_min_y + 8 {
        let mut rng = hash2d(chunk_wx as i64, chunk_wz as i64, seed ^ 0x99FE);
        fn next_range(rng: &mut u64, lo: i32, hi: i32) -> i32 {
            *rng = splitmix64(*rng);
            if hi <= lo {
                lo
            } else {
                lo + (*rng % ((hi - lo) as u64)) as i32
            }
        }

        let center_biome = col_biome[8 * 16 + 8];
        let gold_mult = if center_biome == BiomeId::Badlands { 2.4 } else { 1.0 };
        let em_mult = if matches!(
            center_biome,
            BiomeId::StonyPeaks | BiomeId::JaggedPeaks | BiomeId::FrozenPeaks | BiomeId::SnowySlopes | BiomeId::Meadow
        ) {
            2.2
        } else {
            0.35
        };

        let ore_specs: [(f32, i32, i32, usize, BlockKind, BlockKind); 9] = [
            (underground.ores.coal * 14.0, 0, 220, 12, BlockKind::CoalOre, BlockKind::DeepslateCoalOre),
            (underground.ores.copper * 11.0, -16, 112, 8, BlockKind::CopperOre, BlockKind::DeepslateCopperOre),
            (underground.ores.iron * 13.0, -56, 180, 7, BlockKind::IronOre, BlockKind::DeepslateIronOre),
            (underground.ores.gold * gold_mult * 5.0, -58, 48, 7, BlockKind::GoldOre, BlockKind::DeepslateGoldOre),
            (underground.ores.redstone * 6.0, -60, 16, 6, BlockKind::RedstoneOre, BlockKind::DeepslateRedstoneOre),
            (underground.ores.lapis * 3.5, -56, 40, 6, BlockKind::LapisOre, BlockKind::DeepslateLapisOre),
            (underground.ores.diamond * 4.5, world_min_y + 3, 14, 5, BlockKind::DiamondOre, BlockKind::DeepslateDiamondOre),
            (underground.ores.emerald * em_mult * 4.0, 20, 260, 2, BlockKind::EmeraldOre, BlockKind::DeepslateEmeraldOre),
            (3.0, world_min_y + 4, 24, 14, BlockKind::Tuff, BlockKind::Tuff),
        ];

        for (count_f, min_oy, max_oy, size, norm_b, deep_b) in ore_specs {
            let count = count_f.clamp(0.0, 60.0).round() as usize;
            let y_lo = min_oy.max(world_min_y + 2);
            let y_hi = max_oy.min(max_solid_y - 2);
            if y_hi <= y_lo {
                continue;
            }
            for _ in 0..count {
                let ox = next_range(&mut rng, 0, 16);
                let oz = next_range(&mut rng, 0, 16);
                let oy = next_range(&mut rng, y_lo, y_hi + 1);
                place_ore_vein(
                    &mut blocks,
                    world_min_y,
                    world_max_y,
                    ox,
                    oy,
                    oz,
                    size,
                    norm_b,
                    deep_b,
                    &mut rng,
                );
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
            let mut palette: Vec<BlockKind> = Vec::with_capacity(12);
            let mut pal_lookup = [u32::MAX; 128];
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
                    let sample_x = bx * 4 + 2;
                    let sample_z = bz * 4 + 2;
                    let col_idx = sample_z * 16 + sample_x;
                    let tidx = (base_bz + sample_z) * TILE_SIZE + base_bx + sample_x;
                    let y = sec_base_y + (by * 4) as i32 + 2;
                    let cave_idx = if y >= world_min_y && y < world_max_y {
                        Some((((y - world_min_y) as usize * 16 + sample_z) * 16) + sample_x)
                    } else {
                        None
                    };
                    let is_cave = y < col_solid_y[col_idx] - 4
                        && cave_idx.is_some_and(|idx| {
                            matches!(
                                blocks[idx],
                                BlockKind::Air | BlockKind::HangingRoots | BlockKind::SporeBlossom
                            )
                        });
                    let biome = if is_cave && tile.temperatures[tidx] < 0.05 {
                        BiomeId::FrozenCaves
                    } else if is_cave
                        && tile.temperatures[tidx] > 0.05
                        && tile.moistures[tidx] > 0.68
                    {
                        BiomeId::LushCaves
                    } else {
                        col_biome[col_idx]
                    };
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
    underground: &UndergroundConfig,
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
                underground,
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

pub fn sanitize_world_folder(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    if cleaned.is_empty() {
        "terraforge_world".to_string()
    } else {
        cleaned
    }
}

pub fn build_datapack_files(min_y: i32, max_y: i32) -> Vec<ExportDatapackFile> {
    let total_h = ((max_y - min_y + 15) / 16) * 16;
    let pack_mcmeta = r#"{
  "pack": {
    "pack_format": 48,
    "description": "TerraForge MC custom height & worldgen configuration (MC 1.21+)"
  }
}"#
    .to_string();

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
        min_y = min_y,
        total_h = total_h
    );

    vec![
        ExportDatapackFile {
            path: "datapacks/terraforge_world/pack.mcmeta".to_string(),
            content: pack_mcmeta,
        },
        ExportDatapackFile {
            path: "datapacks/terraforge_world/data/minecraft/dimension_type/overworld.json"
                .to_string(),
            content: dim_type,
        },
    ]
}

fn compute_export_regions(req: &ExportWorldRequest) -> Vec<[i32; 2]> {
    let min_tx = req.min_x.div_euclid(TILE_SIZE as i32);
    let max_tx = req.max_x.div_euclid(TILE_SIZE as i32);
    let min_tz = req.min_z.div_euclid(TILE_SIZE as i32);
    let max_tz = req.max_z.div_euclid(TILE_SIZE as i32);

    let mut regions = Vec::new();
    for tz in min_tz..=max_tz {
        for tx in min_tx..=max_tx {
            regions.push([tx, tz]);
        }
    }
    regions
}

/// Build an in-memory export manifest (region list, level.dat, datapack files) with zero VPS disk writes.
pub fn build_export_manifest(
    world: &mut WorldInstance,
    req: &ExportWorldRequest,
) -> Result<ExportManifestResponse> {
    let cfg = world.config.clone();
    let regions = compute_export_regions(req);
    let spawn_x = (req.min_x + req.max_x) / 2;
    let spawn_z = (req.min_z + req.max_z) / 2;
    let (stx, slx) = block_to_tile_coord(spawn_x);
    let (stz, slz) = block_to_tile_coord(spawn_z);
    let spawn_tile = world.get_or_load_tile(stx, stz)?;
    let spawn_y = spawn_tile.heights[slz * TILE_SIZE + slx].ceil() as i32 + 2;

    let world_folder = sanitize_world_folder(&cfg.name);
    let level_dat = build_level_dat(&cfg.name, cfg.seed, spawn_x, spawn_y, spawn_z)?;
    let datapack_files = if req.include_datapack {
        build_datapack_files(cfg.min_y, cfg.max_y)
    } else {
        Vec::new()
    };

    Ok(ExportManifestResponse {
        world_folder,
        regions,
        level_dat_b64: encode_b64(&level_dat),
        datapack_files,
    })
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
    let res = (|| -> Result<()> {
        let regions = compute_export_regions(req);
        let total = regions.len();
        on_progress(0, total);

        let file = File::create(out_zip_path)?;
        let mut zip = ZipWriter::new(file);
        let deflated_opts =
            SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        // Anvil .mca chunks are already zlib-compressed; Stored avoids wasted CPU & temp overhead
        let stored_opts =
            SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);

        let cfg = world.config.clone();
        let spawn_x = (req.min_x + req.max_x) / 2;
        let spawn_z = (req.min_z + req.max_z) / 2;
        let (stx, slx) = block_to_tile_coord(spawn_x);
        let (stz, slz) = block_to_tile_coord(spawn_z);
        let spawn_tile = world.get_or_load_tile(stx, stz)?;
        let spawn_y = spawn_tile.heights[slz * TILE_SIZE + slx].ceil() as i32 + 2;

        let prefix = sanitize_world_folder(&cfg.name);

        // Write level.dat
        let level_dat = build_level_dat(&cfg.name, cfg.seed, spawn_x, spawn_y, spawn_z)?;
        zip.start_file(format!("{}/level.dat", prefix), deflated_opts)?;
        zip.write_all(&level_dat)?;

        // Optional datapack for custom height limits (e.g. -64..384 or up to 1024)
        if req.include_datapack {
            for dp in build_datapack_files(cfg.min_y, cfg.max_y) {
                zip.start_file(format!("{}/{}", prefix, dp.path), deflated_opts)?;
                zip.write_all(dp.content.as_bytes())?;
            }
        }

        // Stream each Anvil region (.mca)
        for (idx, &[tx, tz]) in regions.iter().enumerate() {
            let tile = world.get_or_load_tile(tx, tz)?;
            let mca_bytes = build_region_mca(
                &tile,
                cfg.min_y,
                cfg.max_y,
                cfg.seed,
                req.include_vegetation,
                &req.underground,
            )?;
            zip.start_file(format!("{}/region/r.{}.{}.mca", prefix, tx, tz), stored_opts)?;
            zip.write_all(&mca_bytes)?;
            on_progress(idx + 1, total);
        }

        zip.finish()?;
        Ok(())
    })();

    if res.is_err() {
        let _ = std::fs::remove_file(out_zip_path);
    }
    res
}
