use serde::{Deserialize, Serialize};

pub const TILE_SIZE: usize = 512;
pub const CHUNK_SIZE: usize = 16;
pub const CHUNKS_PER_TILE: usize = 32; // 32 * 16 = 512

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
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContinentalRulesConfig {
    pub enabled: bool,
    pub ocean_margin: f32,
    pub continents: Vec<ContinentRule>,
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
pub struct ExportWorldRequest {
    /// Bounding box in block coordinates to export into Minecraft Anvil (.mca).
    /// Can cover an edited zone (e.g. -1024..1024) or full 50k x 50k world.
    pub min_x: i32,
    pub min_z: i32,
    pub max_x: i32,
    pub max_z: i32,
    pub include_vegetation: bool,
    pub include_datapack: bool,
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
