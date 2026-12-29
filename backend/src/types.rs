use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Arc;

pub const TILE_SIZE: usize = 512;
pub const CHUNK_SIZE: usize = 16;
pub const CHUNKS_PER_TILE: usize = 32; // 32 * 16 = 512

pub fn encode_b64(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(((input.len() + 2) / 3) * 4);
    let mut i = 0;
    while i < input.len() {
        let b0 = input[i] as u32;
        let b1 = if i + 1 < input.len() { input[i + 1] as u32 } else { 0 };
        let b2 = if i + 2 < input.len() { input[i + 2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((triple >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3F) as usize] as char);
        if i + 1 < input.len() {
            out.push(TABLE[((triple >> 6) & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
        if i + 2 < input.len() {
            out.push(TABLE[(triple & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
        i += 3;
    }
    out
}

pub fn decode_b64(input: &str) -> Option<Vec<u8>> {
    let bytes: Vec<u8> = input
        .bytes()
        .filter(|b| !b.is_ascii_whitespace())
        .collect();
    if bytes.is_empty() || bytes.len() % 4 != 0 {
        return None;
    }
    let val = |c: u8| -> Option<u32> {
        match c {
            b'A'..=b'Z' => Some((c - b'A') as u32),
            b'a'..=b'z' => Some((c - b'a' + 26) as u32),
            b'0'..=b'9' => Some((c - b'0' + 52) as u32),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    };
    let mut out = Vec::with_capacity((bytes.len() / 4) * 3);
    for chunk in bytes.chunks_exact(4) {
        let a = val(chunk[0])?;
        let b = val(chunk[1])?;
        let pad2 = chunk[2] == b'=';
        let pad3 = chunk[3] == b'=';
        let c = if pad2 { 0 } else { val(chunk[2])? };
        let d = if pad3 { 0 } else { val(chunk[3])? };
        let triple = (a << 18) | (b << 12) | (c << 6) | d;
        out.push(((triple >> 16) & 0xFF) as u8);
        if !pad2 {
            out.push(((triple >> 8) & 0xFF) as u8);
        }
        if !pad3 {
            out.push((triple & 0xFF) as u8);
        }
    }
    Some(out)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u16)]
pub enum BiomeId {
    Ocean = 0,
    DeepOcean = 1,
    FrozenOcean = 2,
    Beach = 3,
    SnowyBeach = 4,
    Plains = 5,
    SunflowerPlains = 6,
    Meadow = 7,
    Forest = 8,
    BirchForest = 9,
    DarkForest = 10,
    CherryGrove = 11,
    Taiga = 12,
    SnowyTaiga = 13,
    OldGrowthPineTaiga = 14,
    Desert = 15,
    Savanna = 16,
    Badlands = 17,
    Jungle = 18,
    BambooJungle = 19,
    Swamp = 20,
    MangroveSwamp = 21,
    StonyPeaks = 22,
    JaggedPeaks = 23,
    FrozenPeaks = 24,
    SnowySlopes = 25,
    River = 26,
    FrozenRiver = 27,
    VolcanicPeaks = 28,
    LavaRiver = 29,
    SulfurBasin = 30,
    PaleGarden = 31,
    TheEnd = 32,
    NetherWastes = 33,
    SnowyPlains = 34,
    OldGrowthBirchForest = 35,
    LushCaves = 36,
    FrozenCaves = 37,
}

impl BiomeId {
    pub fn from_u16(v: u16) -> Self {
        match v {
            0 => Self::Ocean,
            1 => Self::DeepOcean,
            2 => Self::FrozenOcean,
            3 => Self::Beach,
            4 => Self::SnowyBeach,
            5 => Self::Plains,
            6 => Self::SunflowerPlains,
            7 => Self::Meadow,
            8 => Self::Forest,
            9 => Self::BirchForest,
            10 => Self::DarkForest,
            11 => Self::CherryGrove,
            12 => Self::Taiga,
            13 => Self::SnowyTaiga,
            14 => Self::OldGrowthPineTaiga,
            15 => Self::Desert,
            16 => Self::Savanna,
            17 => Self::Badlands,
            18 => Self::Jungle,
            19 => Self::BambooJungle,
            20 => Self::Swamp,
            21 => Self::MangroveSwamp,
            22 => Self::StonyPeaks,
            23 => Self::JaggedPeaks,
            24 => Self::FrozenPeaks,
            25 => Self::SnowySlopes,
            26 => Self::River,
            27 => Self::FrozenRiver,
            28 => Self::VolcanicPeaks,
            29 => Self::LavaRiver,
            30 => Self::SulfurBasin,
            31 => Self::PaleGarden,
            32 => Self::TheEnd,
            33 => Self::NetherWastes,
            34 => Self::SnowyPlains,
            35 => Self::OldGrowthBirchForest,
            36 => Self::LushCaves,
            37 => Self::FrozenCaves,
            _ => Self::Plains,
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        let key = name.trim().trim_start_matches("minecraft:").to_lowercase();
        match key.as_str() {
            "ocean" => Some(Self::Ocean),
            "deep_ocean" => Some(Self::DeepOcean),
            "frozen_ocean" => Some(Self::FrozenOcean),
            "beach" => Some(Self::Beach),
            "snowy_beach" => Some(Self::SnowyBeach),
            "plains" => Some(Self::Plains),
            "sunflower_plains" => Some(Self::SunflowerPlains),
            "meadow" => Some(Self::Meadow),
            "forest" => Some(Self::Forest),
            "birch_forest" => Some(Self::BirchForest),
            "dark_forest" => Some(Self::DarkForest),
            "cherry_grove" => Some(Self::CherryGrove),
            "taiga" => Some(Self::Taiga),
            "snowy_taiga" => Some(Self::SnowyTaiga),
            "old_growth_pine_taiga" => Some(Self::OldGrowthPineTaiga),
            "desert" => Some(Self::Desert),
            "savanna" => Some(Self::Savanna),
            "badlands" => Some(Self::Badlands),
            "jungle" => Some(Self::Jungle),
            "bamboo_jungle" => Some(Self::BambooJungle),
            "swamp" => Some(Self::Swamp),
            "mangrove_swamp" => Some(Self::MangroveSwamp),
            "stony_peaks" => Some(Self::StonyPeaks),
            "jagged_peaks" => Some(Self::JaggedPeaks),
            "frozen_peaks" => Some(Self::FrozenPeaks),
            "snowy_slopes" => Some(Self::SnowySlopes),
            "river" => Some(Self::River),
            "frozen_river" => Some(Self::FrozenRiver),
            "volcanic_peaks" => Some(Self::VolcanicPeaks),
            "lava_river" => Some(Self::LavaRiver),
            "sulfur_basin" => Some(Self::SulfurBasin),
            "pale_garden" => Some(Self::PaleGarden),
            "the_end" => Some(Self::TheEnd),
            "nether_wastes" | "nether" => Some(Self::NetherWastes),
            "snowy_plains" => Some(Self::SnowyPlains),
            "old_growth_birch_forest" => Some(Self::OldGrowthBirchForest),
            "lush_caves" => Some(Self::LushCaves),
            "frozen_caves" | "ice_caves" => Some(Self::FrozenCaves),
            _ => None,
        }
    }

    pub fn mc_id(self) -> &'static str {
        match self {
            Self::Ocean => "minecraft:ocean",
            Self::DeepOcean => "minecraft:deep_ocean",
            Self::FrozenOcean => "minecraft:frozen_ocean",
            Self::Beach => "minecraft:beach",
            Self::SnowyBeach => "minecraft:snowy_beach",
            Self::Plains => "minecraft:plains",
            Self::SunflowerPlains => "minecraft:sunflower_plains",
            Self::Meadow => "minecraft:meadow",
            Self::Forest => "minecraft:forest",
            Self::BirchForest => "minecraft:birch_forest",
            Self::DarkForest => "minecraft:dark_forest",
            Self::CherryGrove => "minecraft:cherry_grove",
            Self::Taiga => "minecraft:taiga",
            Self::SnowyTaiga => "minecraft:snowy_taiga",
            Self::OldGrowthPineTaiga => "minecraft:old_growth_pine_taiga",
            Self::Desert => "minecraft:desert",
            Self::Savanna => "minecraft:savanna",
            Self::Badlands => "minecraft:badlands",
            Self::Jungle => "minecraft:jungle",
            Self::BambooJungle => "minecraft:bamboo_jungle",
            Self::Swamp => "minecraft:swamp",
            Self::MangroveSwamp => "minecraft:mangrove_swamp",
            Self::StonyPeaks => "minecraft:stony_peaks",
            Self::JaggedPeaks => "minecraft:jagged_peaks",
            Self::FrozenPeaks => "minecraft:frozen_peaks",
            Self::SnowySlopes => "minecraft:snowy_slopes",
            Self::River => "minecraft:river",
            Self::FrozenRiver => "minecraft:frozen_river",
            Self::VolcanicPeaks => "minecraft:jagged_peaks",
            Self::LavaRiver => "minecraft:stony_peaks",
            Self::SulfurBasin => "minecraft:swamp",
            Self::PaleGarden => "minecraft:pale_garden",
            Self::TheEnd => "minecraft:the_end",
            Self::NetherWastes => "minecraft:nether_wastes",
            Self::SnowyPlains => "minecraft:snowy_plains",
            Self::OldGrowthBirchForest => "minecraft:old_growth_birch_forest",
            Self::LushCaves => "minecraft:lush_caves",
            Self::FrozenCaves => "minecraft:snowy_slopes",
        }
    }

    pub fn rgb(self) -> [u8; 3] {
        match self {
            Self::Ocean => [29, 78, 158],
            Self::DeepOcean => [17, 47, 108],
            Self::FrozenOcean => [112, 148, 200],
            Self::Beach => [235, 217, 146],
            Self::SnowyBeach => [228, 232, 235],
            Self::Plains => [118, 179, 75],
            Self::SunflowerPlains => [149, 194, 72],
            Self::Meadow => [98, 173, 106],
            Self::Forest => [64, 134, 58],
            Self::BirchForest => [108, 159, 86],
            Self::DarkForest => [45, 92, 42],
            Self::CherryGrove => [226, 144, 178],
            Self::Taiga => [49, 103, 81],
            Self::SnowyTaiga => [168, 198, 189],
            Self::OldGrowthPineTaiga => [68, 96, 62],
            Self::Desert => [226, 194, 118],
            Self::Savanna => [169, 165, 81],
            Self::Badlands => [198, 104, 59],
            Self::Jungle => [47, 160, 48],
            Self::BambooJungle => [84, 184, 58],
            Self::Swamp => [74, 107, 68],
            Self::MangroveSwamp => [62, 118, 82],
            Self::StonyPeaks => [136, 141, 148],
            Self::JaggedPeaks => [186, 195, 204],
            Self::FrozenPeaks => [236, 244, 250],
            Self::SnowySlopes => [222, 232, 240],
            Self::River => [46, 115, 198],
            Self::FrozenRiver => [146, 189, 232],
            Self::VolcanicPeaks => [48, 42, 46],
            Self::LavaRiver => [242, 92, 18],
            Self::SulfurBasin => [218, 198, 56],
            Self::PaleGarden => [116, 126, 120],
            Self::TheEnd => [106, 76, 147],
            Self::NetherWastes => [164, 61, 43],
            Self::SnowyPlains => [218, 230, 241],
            Self::OldGrowthBirchForest => [55, 111, 62],
            Self::LushCaves => [52, 135, 92],
            Self::FrozenCaves => [154, 205, 232],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum MaterialId {
    GrassBlock = 0,
    Dirt = 1,
    CoarseDirt = 2,
    Podzol = 3,
    Mycelium = 4,
    Stone = 5,
    Deepslate = 6,
    Granite = 7,
    Andesite = 8,
    Diorite = 9,
    Sand = 10,
    RedSand = 11,
    Gravel = 12,
    Clay = 13,
    SnowBlock = 14,
    Ice = 15,
    PackedIce = 16,
    Terracotta = 17,
    MossBlock = 18,
    Mud = 19,
    Basalt = 20,
    Blackstone = 21,
    MagmaBlock = 22,
    Obsidian = 23,
    Lava = 24,
    SulfurCrust = 25,
    YellowTerracotta = 26,
    PaleMossBlock = 27,
    Tuff = 28,
}

impl MaterialId {
    pub fn from_u8(v: u8) -> Self {
        match v {
            0 => Self::GrassBlock,
            1 => Self::Dirt,
            2 => Self::CoarseDirt,
            3 => Self::Podzol,
            4 => Self::Mycelium,
            5 => Self::Stone,
            6 => Self::Deepslate,
            7 => Self::Granite,
            8 => Self::Andesite,
            9 => Self::Diorite,
            10 => Self::Sand,
            11 => Self::RedSand,
            12 => Self::Gravel,
            13 => Self::Clay,
            14 => Self::SnowBlock,
            15 => Self::Ice,
            16 => Self::PackedIce,
            17 => Self::Terracotta,
            18 => Self::MossBlock,
            19 => Self::Mud,
            20 => Self::Basalt,
            21 => Self::Blackstone,
            22 => Self::MagmaBlock,
            23 => Self::Obsidian,
            24 => Self::Lava,
            25 => Self::SulfurCrust,
            26 => Self::YellowTerracotta,
            27 => Self::PaleMossBlock,
            28 => Self::Tuff,
            _ => Self::GrassBlock,
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        let key = name.trim().trim_start_matches("minecraft:").to_lowercase();
        match key.as_str() {
            "grass_block" => Some(Self::GrassBlock),
            "dirt" => Some(Self::Dirt),
            "coarse_dirt" => Some(Self::CoarseDirt),
            "podzol" => Some(Self::Podzol),
            "mycelium" => Some(Self::Mycelium),
            "stone" => Some(Self::Stone),
            "deepslate" => Some(Self::Deepslate),
            "granite" => Some(Self::Granite),
            "andesite" => Some(Self::Andesite),
            "diorite" => Some(Self::Diorite),
            "sand" => Some(Self::Sand),
            "red_sand" => Some(Self::RedSand),
            "gravel" => Some(Self::Gravel),
            "clay" => Some(Self::Clay),
            "snow_block" => Some(Self::SnowBlock),
            "ice" => Some(Self::Ice),
            "packed_ice" => Some(Self::PackedIce),
            "terracotta" => Some(Self::Terracotta),
            "moss_block" => Some(Self::MossBlock),
            "mud" => Some(Self::Mud),
            "basalt" => Some(Self::Basalt),
            "blackstone" => Some(Self::Blackstone),
            "magma_block" => Some(Self::MagmaBlock),
            "obsidian" => Some(Self::Obsidian),
            "lava" => Some(Self::Lava),
            "sulfur_crust" | "yellow_concrete_powder" => Some(Self::SulfurCrust),
            "yellow_terracotta" => Some(Self::YellowTerracotta),
            "pale_moss_block" => Some(Self::PaleMossBlock),
            "tuff" => Some(Self::Tuff),
            _ => None,
        }
    }

    pub fn mc_id(self) -> &'static str {
        match self {
            Self::GrassBlock => "minecraft:grass_block",
            Self::Dirt => "minecraft:dirt",
            Self::CoarseDirt => "minecraft:coarse_dirt",
            Self::Podzol => "minecraft:podzol",
            Self::Mycelium => "minecraft:mycelium",
            Self::Stone => "minecraft:stone",
            Self::Deepslate => "minecraft:deepslate",
            Self::Granite => "minecraft:granite",
            Self::Andesite => "minecraft:andesite",
            Self::Diorite => "minecraft:diorite",
            Self::Sand => "minecraft:sand",
            Self::RedSand => "minecraft:red_sand",
            Self::Gravel => "minecraft:gravel",
            Self::Clay => "minecraft:clay",
            Self::SnowBlock => "minecraft:snow_block",
            Self::Ice => "minecraft:ice",
            Self::PackedIce => "minecraft:packed_ice",
            Self::Terracotta => "minecraft:terracotta",
            Self::MossBlock => "minecraft:moss_block",
            Self::Mud => "minecraft:mud",
            Self::Basalt => "minecraft:basalt",
            Self::Blackstone => "minecraft:blackstone",
            Self::MagmaBlock => "minecraft:magma_block",
            Self::Obsidian => "minecraft:obsidian",
            Self::Lava => "minecraft:lava",
            Self::SulfurCrust => "minecraft:yellow_concrete_powder",
            Self::YellowTerracotta => "minecraft:yellow_terracotta",
            Self::PaleMossBlock => "minecraft:pale_moss_block",
            Self::Tuff => "minecraft:tuff",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MacroClimateConfig {
    pub continent_scale: f32,
    pub mountain_scale: f32,
    pub temperature_scale: f32,
    pub moisture_scale: f32,
    pub base_amplitude: f32,
    pub temperature_bias: f32,
    pub moisture_bias: f32,
}

impl Default for MacroClimateConfig {
    fn default() -> Self {
        Self {
            continent_scale: 4200.0,
            mountain_scale: 950.0,
            temperature_scale: 5200.0,
            moisture_scale: 3800.0,
            base_amplitude: 145.0,
            temperature_bias: 0.0,
            moisture_bias: 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ContinentClimate {
    #[default]
    Auto,
    Temperate,
    Frozen,
    Desert,
    Tropical,
    Badlands,
    CherryHighlands,
    Volcanic,
    PaleValleys,
}

fn default_true() -> bool {
    true
}

fn default_one_f32() -> f32 {
    1.0
}

fn default_river_depth() -> f32 {
    5.0
}

#[derive(Debug, Clone)]
pub struct ContinentDesignBuffers {
    pub res: usize,
    pub mask: Vec<u8>,
    pub zones: Vec<u8>,
    pub rivers: Vec<u8>,
    pub valley_ext_dist: Vec<f32>,
    pub valley_int_dist: Vec<f32>,
    pub has_painted_valley: bool,
}

fn compute_chamfer_distance(res: usize, seed_zero: impl Fn(usize) -> bool) -> Vec<f32> {
    let n = res * res;
    let max_d = 16.0_f32;
    let mut dist = vec![max_d; n];
    for (i, d) in dist.iter_mut().enumerate() {
        if seed_zero(i) {
            *d = 0.0;
        }
    }
    let diag = std::f32::consts::SQRT_2;
    // Forward pass (top-left -> bottom-right)
    for z in 0..res {
        for x in 0..res {
            let i = z * res + x;
            let mut d = dist[i];
            if x > 0 {
                d = d.min(dist[i - 1] + 1.0);
            }
            if z > 0 {
                d = d.min(dist[i - res] + 1.0);
                if x > 0 {
                    d = d.min(dist[i - res - 1] + diag);
                }
                if x + 1 < res {
                    d = d.min(dist[i - res + 1] + diag);
                }
            }
            dist[i] = d.min(max_d);
        }
    }
    // Backward pass (bottom-right -> top-left)
    for z in (0..res).rev() {
        for x in (0..res).rev() {
            let i = z * res + x;
            let mut d = dist[i];
            if x + 1 < res {
                d = d.min(dist[i + 1] + 1.0);
            }
            if z + 1 < res {
                d = d.min(dist[i + res] + 1.0);
                if x + 1 < res {
                    d = d.min(dist[i + res + 1] + diag);
                }
                if x > 0 {
                    d = d.min(dist[i + res - 1] + diag);
                }
            }
            dist[i] = d.min(max_d);
        }
    }
    dist
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContinentRule {
    pub id: String,
    pub name: String,
    pub center_x: f32,
    pub center_z: f32,
    pub size_blocks: f32,
    pub aspect_ratio: f32,
    pub rotation_deg: f32,
    pub coastline_roughness: f32,
    pub max_elevation: f32,
    #[serde(default)]
    pub climate: ContinentClimate,
    #[serde(default = "default_true")]
    pub rivers_enabled: bool,
    #[serde(default = "default_one_f32")]
    pub river_density: f32,
    #[serde(default = "default_one_f32")]
    pub river_width: f32,
    #[serde(default = "default_river_depth")]
    pub river_depth: f32,
    #[serde(default)]
    pub design_res: u16,
    #[serde(default)]
    pub mask_b64: Option<String>,
    #[serde(default)]
    pub zones_b64: Option<String>,
    #[serde(default)]
    pub rivers_b64: Option<String>,
    #[serde(skip)]
    pub decoded: Option<Arc<ContinentDesignBuffers>>,
}

impl ContinentRule {
    pub fn hydrate(&mut self) {
        let res = self.design_res as usize;
        if (16..=256).contains(&res) {
            let expected = res * res;
            if let Some(m_b64) = &self.mask_b64 {
                if let Some(mask) = decode_b64(m_b64) {
                    if mask.len() == expected {
                        let zones = self
                            .zones_b64
                            .as_deref()
                            .and_then(decode_b64)
                            .filter(|z| z.len() == expected)
                            .unwrap_or_else(|| vec![0_u8; expected]);
                        let rivers = self
                            .rivers_b64
                            .as_deref()
                            .and_then(decode_b64)
                            .filter(|r| r.len() == expected)
                            .unwrap_or_else(|| vec![0_u8; expected]);
                        let has_painted_valley = (0..expected)
                            .any(|i| mask[i] > 10 && (zones[i] == 7 || zones[i] == 8));
                        let (valley_ext_dist, valley_int_dist) = if has_painted_valley {
                            let ext = compute_chamfer_distance(res, |i| {
                                mask[i] > 10 && (zones[i] == 7 || zones[i] == 8)
                            });
                            let int = compute_chamfer_distance(res, |i| {
                                !(mask[i] > 10 && (zones[i] == 7 || zones[i] == 8))
                            });
                            (ext, int)
                        } else {
                            (Vec::new(), Vec::new())
                        };
                        self.decoded = Some(Arc::new(ContinentDesignBuffers {
                            res,
                            mask,
                            zones,
                            rivers,
                            valley_ext_dist,
                            valley_int_dist,
                            has_painted_valley,
                        }));
                        return;
                    }
                }
            }
        }
        self.decoded = None;
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContinentalRulesConfig {
    pub enabled: bool,
    pub ocean_margin: f32,
    pub continents: Vec<ContinentRule>,
}

impl ContinentalRulesConfig {
    pub fn hydrate(&mut self) {
        for c in &mut self.continents {
            c.hydrate();
        }
    }
}

impl Default for ContinentalRulesConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            ocean_margin: 1800.0,
            continents: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateContinentsRequest {
    pub continental_rules: ContinentalRulesConfig,
    pub clear_edited_tiles: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BiomeGenerationRule {
    pub noise_scale: f32,
    pub noise_intensity: f32,
    pub river_frequency: f32,
    pub river_width: f32,
    pub river_depth: f32,
    pub river_intensity: f32,
}

impl Default for BiomeGenerationRule {
    fn default() -> Self {
        Self {
            noise_scale: 1200.0,
            noise_intensity: 0.0,
            river_frequency: 1.0,
            river_width: 1.0,
            river_depth: 1.0,
            river_intensity: 1.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateBiomeRulesRequest {
    pub biome_rules: BTreeMap<u16, BiomeGenerationRule>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorldConfig {
    pub id: String,
    pub name: String,
    pub seed: u64,
    /// Total world width/length in blocks (e.g. 50000 for 50k x 50k).
    pub size_blocks: i32,
    /// Minimum Y coordinate (Minecraft 1.21+ standard -64).
    pub min_y: i32,
    /// Maximum Y coordinate (320 standard, or up to 1024 via generated datapack).
    pub max_y: i32,
    pub sea_level: i32,
    pub macro_climate: MacroClimateConfig,
    #[serde(default)]
    pub continental_rules: ContinentalRulesConfig,
    #[serde(default)]
    pub biome_rules: BTreeMap<u16, BiomeGenerationRule>,
    pub edited_tiles_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateWorldRequest {
    pub name: String,
    pub seed: Option<u64>,
    pub size_blocks: Option<i32>,
    pub min_y: Option<i32>,
    pub max_y: Option<i32>,
    pub sea_level: Option<i32>,
    pub macro_climate: Option<MacroClimateConfig>,
    pub continental_rules: Option<ContinentalRulesConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SelectionShape {
    Rect {
        min_x: f64,
        min_z: f64,
        max_x: f64,
        max_z: f64,
    },
    Circle {
        cx: f64,
        cz: f64,
        radius: f64,
    },
    Polygon {
        points: Vec<[f64; 2]>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SelectionMaskSpec {
    pub shape: SelectionShape,
    /// Optional elevation filter: only select columns within [min_height, max_height]
    pub filter_min_height: Option<f32>,
    pub filter_max_height: Option<f32>,
    /// Optional slope filter in degrees/blocks (rise per block)
    pub filter_max_slope: Option<f32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NoiseType {
    Perlin,
    Simplex,
    Ridged,
    Billow,
    Voronoi,
    Swiss,
    Terrace,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BlendMode {
    Add,
    Replace,
    Max,
    Min,
    Multiply,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HeightClampMode {
    Hard,
    SoftKnee,
    FitBelowMax,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NoiseOpSpec {
    pub noise_type: NoiseType,
    pub seed: u64,
    pub scale: f32,
    pub octaves: u8,
    pub lacunarity: f32,
    pub persistence: f32,
    pub amplitude: f32,
    pub offset: f32,
    pub domain_warp: f32,
    pub blend_mode: BlendMode,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClimateOverrideSpec {
    pub temperature: Option<f32>,
    pub moisture: Option<f32>,
    pub vegetation_density: Option<u8>,
    pub biome: Option<String>,
    pub material: Option<String>,
    pub auto_reclassify_biome: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AreaOperationRequest {
    pub selection: SelectionMaskSpec,
    /// Define a altura máxima da terra firme nessa área
    pub max_solid_height: Option<f32>,
    pub min_solid_height: Option<f32>,
    pub clamp_mode: Option<HeightClampMode>,
    /// Opcional: nivelar base antes do ruído (0.0 a 1.0)
    pub base_flatten_height: Option<f32>,
    pub base_flatten_strength: Option<f32>,
    /// Ruído personalizado aplicado dentro da seleção
    pub noise: Option<NoiseOpSpec>,
    /// Raio de suavização / harmonização das bordas com o território ao redor (em blocos)
    pub edge_smooth_radius: f32,
    pub edge_smooth_iterations: u8,
    /// Distorção orgânica da borda da seleção (0.0 a 1.0)
    #[serde(default)]
    pub organic_edge_noise: Option<f32>,
    /// Passadas de erosão térmica pós-ruído (0 a 12)
    #[serde(default)]
    pub erosion_passes: Option<u8>,
    /// Opcional: clima, bioma e vegetação dentro da seleção
    pub climate: Option<ClimateOverrideSpec>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BrushTool {
    Raise,
    Lower,
    Flatten,
    Smooth,
    Noise,
    Erode,
    PaintTemp,
    PaintMoisture,
    PaintVegetation,
    PaintBiome,
    PaintMaterial,
    Water,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FalloffCurve {
    Smooth,
    Linear,
    Plateau,
    Sharp,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BrushStrokeRequest {
    pub tool: BrushTool,
    pub x: f64,
    pub z: f64,
    pub radius: f32,
    pub strength: f32,
    pub falloff: FalloffCurve,
    pub target_height: Option<f32>,
    pub max_height_limit: Option<f32>,
    pub min_height_limit: Option<f32>,
    pub value: Option<f32>,
    pub biome: Option<String>,
    pub material: Option<String>,
    pub noise: Option<NoiseOpSpec>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ViewportQuery {
    pub center_x: i32,
    pub center_z: i32,
    /// Half-width in blocks (e.g. 128, 256, 512, 1024, 2048)
    pub radius: i32,
    /// Sampling step in blocks (1 = full block detail, 2, 4, 8, 16 for wide LOD)
    pub step: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ViewportGridResponse {
    pub origin_x: i32,
    pub origin_z: i32,
    pub step: i32,
    pub width: usize,
    pub depth: usize,
    pub min_y: i32,
    pub max_y: i32,
    pub sea_level: i32,
    pub heights: Vec<f32>,
    pub temperatures: Vec<f32>,
    pub moistures: Vec<f32>,
    pub vegetation: Vec<u8>,
    pub biomes: Vec<u16>,
    pub materials: Vec<u8>,
    pub water_levels: Vec<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OverviewResponse {
    pub size_blocks: i32,
    pub grid_size: usize,
    pub blocks_per_cell: f32,
    pub sea_level: i32,
    pub heights: Vec<f32>,
    pub temperatures: Vec<f32>,
    pub moistures: Vec<f32>,
    pub biomes: Vec<u16>,
    pub vegetation: Vec<u8>,
    pub edited_tiles: Vec<[i32; 2]>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct OreDistributionConfig {
    pub coal: f32,
    pub copper: f32,
    pub iron: f32,
    pub gold: f32,
    pub redstone: f32,
    pub lapis: f32,
    pub diamond: f32,
    pub emerald: f32,
}

impl Default for OreDistributionConfig {
    fn default() -> Self {
        Self {
            coal: 1.0,
            copper: 1.0,
            iron: 1.0,
            gold: 1.0,
            redstone: 1.0,
            lapis: 1.0,
            diamond: 1.0,
            emerald: 1.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct UndergroundConfig {
    pub caves_enabled: bool,
    pub cave_density: f32,
    pub surface_openings: bool,
    pub lava_level: i32,
    pub ores_enabled: bool,
    pub ores: OreDistributionConfig,
}

impl Default for UndergroundConfig {
    fn default() -> Self {
        Self {
            caves_enabled: true,
            cave_density: 0.45,
            surface_openings: true,
            lava_level: -54,
            ores_enabled: true,
            ores: OreDistributionConfig::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportWorldRequest {
    /// Bounding box in block coordinates to export into Minecraft Anvil (.mca).
    /// Can cover an edited zone (e.g. -1024..1024) or full 50k x 50k world.
    pub min_x: i32,
    pub min_z: i32,
    pub max_x: i32,
    pub max_z: i32,
    pub include_vegetation: bool,
    pub include_datapack: bool,
    #[serde(default)]
    pub underground: UndergroundConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportJobStatus {
    pub job_id: String,
    pub status: String, // "running" | "completed" | "failed"
    pub progress: f32,
    pub total_regions: usize,
    pub completed_regions: usize,
    pub download_url: Option<String>,
    pub error: Option<String>,
    pub file_size_bytes: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportRegionRequest {
    pub tx: i32,
    pub tz: i32,
    pub include_vegetation: bool,
    #[serde(default)]
    pub underground: UndergroundConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportDatapackFile {
    pub path: String,
    pub content: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportManifestResponse {
    pub world_folder: String,
    pub regions: Vec<[i32; 2]>,
    pub level_dat_b64: String,
    pub datapack_files: Vec<ExportDatapackFile>,
}
