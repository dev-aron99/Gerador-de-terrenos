use crate::api::cleanup_exports_dir;
use crate::mca::{build_export_manifest, build_region_mca, export_world_zip};
use crate::noise::{
    sample_macro_column, sample_macro_column_with_biome_rules, sample_noise_spec,
};
use crate::terrain::{
    TileData, WorldManager, apply_area_operation, apply_brush_stroke, encode_viewport_bin_gz,
    query_viewport_grid,
};
use crate::types::{
    AreaOperationRequest, BiomeGenerationRule, BiomeId, BlendMode, BrushStrokeRequest, BrushTool,
    ContinentClimate, ContinentRule, ContinentalRulesConfig, CreateWorldRequest,
    ExportWorldRequest, FalloffCurve, HeightClampMode, MacroClimateConfig, MaterialId, NoiseOpSpec,
    NoiseType, SelectionMaskSpec, SelectionShape, UndergroundConfig, ViewportQuery, decode_b64,
    encode_b64,
};
use flate2::read::{GzDecoder, ZlibDecoder};
use std::collections::BTreeMap;
use std::io::Read;
use std::path::PathBuf;

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("terraforge_test_{}_{}", name, std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn test_end_and_nether_biome_ids_round_trip() {
    for (name, biome) in [
        ("the_end", BiomeId::TheEnd),
        ("nether", BiomeId::NetherWastes),
        ("nether_wastes", BiomeId::NetherWastes),
    ] {
        assert_eq!(BiomeId::from_name(name), Some(biome));
        assert_eq!(BiomeId::from_u16(biome as u16), biome);
    }
    assert_eq!(BiomeId::TheEnd.mc_id(), "minecraft:the_end");
    assert_eq!(BiomeId::NetherWastes.mc_id(), "minecraft:nether_wastes");
}

#[test]
fn test_new_snow_and_giant_forest_biomes_are_classified_and_exportable() {
    for (name, biome, mc_id) in [
        ("snowy_plains", BiomeId::SnowyPlains, "minecraft:snowy_plains"),
        (
            "old_growth_birch_forest",
            BiomeId::OldGrowthBirchForest,
            "minecraft:old_growth_birch_forest",
        ),
        ("lush_caves", BiomeId::LushCaves, "minecraft:lush_caves"),
        ("frozen_caves", BiomeId::FrozenCaves, "minecraft:snowy_slopes"),
    ] {
        assert_eq!(BiomeId::from_name(name), Some(biome));
        assert_eq!(BiomeId::from_u16(biome as u16), biome);
        assert_eq!(biome.mc_id(), mc_id);
    }

    assert_eq!(
        crate::noise::classify_column(70.0, 62.0, 0.02, 0.6, false, 0.0).0,
        BiomeId::SnowyPlains
    );
    assert_eq!(
        crate::noise::classify_column(70.0, 62.0, 0.6, 0.85, false, 0.6).0,
        BiomeId::OldGrowthBirchForest
    );
}

#[test]
fn test_erosion_brush_transfers_sediment_without_raising_the_peak() {
    let dir = temp_dir("erosion_brush");
    let mgr = WorldManager::new(dir.clone()).unwrap();
    let cfg = mgr
        .create_world(CreateWorldRequest {
            name: "Erosion".to_string(),
            seed: Some(42),
            size_blocks: Some(50_000),
            min_y: Some(-64),
            max_y: Some(384),
            sea_level: Some(62),
            macro_climate: None,
            continental_rules: None,
        })
        .unwrap();
    let world_arc = mgr.get_world(&cfg.id).unwrap();
    let mut world = world_arc.lock().unwrap();
    let mut tile = world.clone_tile(0, 0).unwrap();
    tile.heights.fill(64.0);
    let center = 256 * 512 + 256;
    tile.heights[center] = 100.0;
    world.commit_tile(tile).unwrap();

    apply_brush_stroke(
        &mut world,
        &BrushStrokeRequest {
            tool: BrushTool::Erode,
            x: 256.0,
            z: 256.0,
            radius: 3.0,
            strength: 4.0,
            falloff: FalloffCurve::Smooth,
            target_height: None,
            max_height_limit: None,
            min_height_limit: None,
            value: None,
            biome: None,
            material: None,
            noise: None,
        },
    )
    .unwrap();

    let result = world.clone_tile(0, 0).unwrap();
    assert!(result.heights[center] < 100.0);
    assert!(result.heights[center - 1] > 64.0);
    assert!(result.heights[center + 1] > 64.0);
    let before = 100.0 + 4.0 * 64.0;
    let after = result.heights[center]
        + result.heights[center - 1]
        + result.heights[center + 1]
        + result.heights[center - 512]
        + result.heights[center + 512];
    assert!((after - before).abs() < 0.001);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn test_biome_generation_rule_changes_procedural_terrain() {
    let macro_climate = MacroClimateConfig::default();
    let continents = ContinentalRulesConfig::default();
    let mut changed_terrain = false;

    'search: for z in (-1800..=1800).step_by(240) {
        for x in (-1800..=1800).step_by(240) {
            let base = sample_macro_column(
                x,
                z,
                8317,
                62,
                -64,
                384,
                &macro_climate,
                &continents,
            );
            if base.biome as u16 > BiomeId::SnowySlopes as u16 {
                continue;
            }

            let mut rules = BTreeMap::new();
            rules.insert(
                base.biome as u16,
                BiomeGenerationRule {
                    noise_scale: 360.0,
                    noise_intensity: 48.0,
                    ..BiomeGenerationRule::default()
                },
            );
            let modified = sample_macro_column_with_biome_rules(
                x,
                z,
                8317,
                62,
                -64,
                384,
                &macro_climate,
                &continents,
                &rules,
            );
            if (modified.height - base.height).abs() > 0.1 {
                changed_terrain = true;
                break 'search;
            }
        }
    }

    assert!(changed_terrain, "Expected a biome-specific noise rule to alter terrain");
}

#[test]
fn test_biome_generation_rules_persist_with_world_config() {
    let dir = temp_dir("biome_rules");
    let mgr = WorldManager::new(dir.clone()).unwrap();
    let cfg = mgr
        .create_world(CreateWorldRequest {
            name: "BiomeRules".to_string(),
            seed: Some(42),
            size_blocks: Some(50_000),
            min_y: Some(-64),
            max_y: Some(384),
            sea_level: Some(62),
            macro_climate: None,
            continental_rules: None,
        })
        .unwrap();
    let mut rules = BTreeMap::new();
    rules.insert(
        BiomeId::Plains as u16,
        BiomeGenerationRule {
            noise_scale: 640.0,
            noise_intensity: 18.0,
            river_frequency: 1.5,
            river_width: 1.2,
            river_depth: 0.8,
            river_intensity: 1.4,
        },
    );
    let world_arc = mgr.get_world(&cfg.id).unwrap();
    world_arc
        .lock()
        .unwrap()
        .update_biome_rules(rules)
        .unwrap();

    let reopened = WorldManager::new(dir.clone()).unwrap();
    let reopened_world = reopened.get_world(&cfg.id).unwrap();
    let restored = reopened_world
        .lock()
        .unwrap()
        .config
        .biome_rules[&(BiomeId::Plains as u16)]
        .clone();
    assert_eq!(restored.noise_scale, 640.0);
    assert_eq!(restored.river_frequency, 1.5);
    assert_eq!(restored.river_intensity, 1.4);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn test_50k_sparse_tiles_and_area_op_height_clamp_and_edge_smooth() {
    let dir = temp_dir("area_op");
    let mgr = WorldManager::new(dir.clone()).unwrap();
    let cfg = mgr
        .create_world(CreateWorldRequest {
            name: "Test50k".to_string(),
            seed: Some(12345),
            size_blocks: Some(50_000),
            min_y: Some(-64),
            max_y: Some(384),
            sea_level: Some(62),
            macro_climate: None,
            continental_rules: None,
        })
        .unwrap();

    assert_eq!(cfg.size_blocks, 50_000);
    let world_arc = mgr.get_world(&cfg.id).unwrap();
    let mut world = world_arc.lock().unwrap();

    // Apply user's exact workflow: select area, set max solid ground height, apply noise, smooth edges
    let max_solid = 95.0_f32;
    let op = AreaOperationRequest {
        selection: SelectionMaskSpec {
            shape: SelectionShape::Circle {
                cx: 0.0,
                cz: 0.0,
                radius: 80.0,
            },
            filter_min_height: None,
            filter_max_height: None,
            filter_max_slope: None,
        },
        max_solid_height: Some(max_solid),
        min_solid_height: Some(64.0),
        clamp_mode: Some(HeightClampMode::Hard),
        base_flatten_height: Some(80.0),
        base_flatten_strength: Some(1.0),
        noise: Some(NoiseOpSpec {
            noise_type: NoiseType::Ridged,
            seed: 999,
            scale: 40.0,
            octaves: 4,
            lacunarity: 2.0,
            persistence: 0.5,
            amplitude: 50.0,
            offset: 10.0,
            domain_warp: 12.0,
            blend_mode: BlendMode::Add,
        }),
        edge_smooth_radius: 20.0,
        edge_smooth_iterations: 5,
        organic_edge_noise: Some(0.5),
        erosion_passes: Some(3),
        climate: None,
    };

    let modified = apply_area_operation(&mut world, &op).unwrap();
    assert!(modified >= 1);

    // Inspect center area: height must stay <= max_solid
    let vp = query_viewport_grid(
        &mut world,
        &ViewportQuery {
            center_x: 0,
            center_z: 0,
            radius: 40,
            step: 1,
        },
    )
    .unwrap();

    for &h in &vp.heights {
        assert!(
            h <= max_solid + 0.01,
            "Height {} exceeded max_solid_height {}",
            h,
            max_solid
        );
    }

    // Undo restores previous state cleanly
    assert!(world.undo().unwrap());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn test_anvil_mca_generation_valid_header() {
    let dir = temp_dir("mca");
    let mgr = WorldManager::new(dir.clone()).unwrap();
    let cfg = mgr
        .create_world(CreateWorldRequest {
            name: "AnvilTest".to_string(),
            seed: Some(777),
            size_blocks: Some(50_000),
            min_y: Some(-64),
            max_y: Some(320),
            sea_level: Some(62),
            macro_climate: None,
            continental_rules: None,
        })
        .unwrap();

    let tile = TileData::generate_procedural(0, 0, &cfg);
    let mca = build_region_mca(&tile, cfg.min_y, cfg.max_y, cfg.seed, true, &UndergroundConfig::default()).unwrap();
    // Anvil files always have 8192-byte header (4096 locations + 4096 timestamps) + sector-aligned chunks
    assert!(mca.len() > 8192);
    assert_eq!(mca.len() % 4096, 0);
    // Chunk (0,0) starts at sector 2 -> location word >> 8 == 2
    let loc0 = u32::from_be_bytes(mca[0..4].try_into().unwrap());
    assert_eq!(loc0 >> 8, 2);
    assert!((loc0 & 0xFF) >= 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn test_custom_8_continents_and_binary_viewport() {
    let dir = temp_dir("continents8");
    let mgr = WorldManager::new(dir.clone()).unwrap();

    let mut continents = Vec::new();
    for i in 0..8 {
        let angle = (i as f32) * std::f32::consts::TAU / 8.0;
        let dist = 14_000.0;
        continents.push(ContinentRule {
            id: format!("c{}", i + 1),
            name: format!("Continente {}", i + 1),
            center_x: angle.cos() * dist,
            center_z: angle.sin() * dist,
            size_blocks: 6_500.0 + (i as f32) * 400.0,
            aspect_ratio: 1.0,
            rotation_deg: (i as f32) * 20.0,
            coastline_roughness: 0.35,
            max_elevation: 180.0,
            climate: if i == 0 {
                ContinentClimate::Frozen
            } else if i == 1 {
                ContinentClimate::Desert
            } else {
                ContinentClimate::Temperate
            },
            rivers_enabled: true,
            river_density: 1.0,
            river_width: 1.0,
            river_depth: 5.0,
            design_res: 0,
            mask_b64: None,
            zones_b64: None,
            rivers_b64: None,
            decoded: None,
        });
    }

    let rules = ContinentalRulesConfig {
        enabled: true,
        ocean_margin: 1800.0,
        continents: continents.clone(),
    };

    let cfg = mgr
        .create_world(CreateWorldRequest {
            name: "8Continentes".to_string(),
            seed: Some(2026),
            size_blocks: Some(50_000),
            min_y: Some(-64),
            max_y: Some(384),
            sea_level: Some(62),
            macro_climate: None,
            continental_rules: Some(rules.clone()),
        })
        .unwrap();

    // Every continent center must be solid land above sea_level
    for c in &continents {
        let col = sample_macro_column(
            c.center_x.round() as i32,
            c.center_z.round() as i32,
            cfg.seed,
            cfg.sea_level,
            cfg.min_y,
            cfg.max_y,
            &cfg.macro_climate,
            &cfg.continental_rules,
        );
        assert!(
            col.height > cfg.sea_level as f32,
            "Continent {} center height {} should be above sea {}",
            c.name,
            col.height,
            cfg.sea_level
        );
    }

    // Center (0, 0) is open ocean between the ring of 8 continents
    let ocean_col = sample_macro_column(
        0,
        0,
        cfg.seed,
        cfg.sea_level,
        cfg.min_y,
        cfg.max_y,
        &cfg.macro_climate,
        &cfg.continental_rules,
    );
    assert!(
        ocean_col.height < cfg.sea_level as f32,
        "Open ocean at (0,0) had height {} >= sea {}",
        ocean_col.height,
        cfg.sea_level
    );

    // Binary viewport encoding produces valid gzipped payload of exact expected uncompressed size
    let world_arc = mgr.get_world(&cfg.id).unwrap();
    let mut world = world_arc.lock().unwrap();
    let vp = query_viewport_grid(
        &mut world,
        &ViewportQuery {
            center_x: 14_000,
            center_z: 0,
            radius: 128,
            step: 2,
        },
    )
    .unwrap();
    let gz = encode_viewport_bin_gz(&vp).unwrap();
    let mut dec = GzDecoder::new(&gz[..]);
    let mut raw = Vec::new();
    dec.read_to_end(&mut raw).unwrap();
    let expected = 32 + vp.width * vp.depth * 7;
    assert_eq!(raw.len(), expected);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn test_organic_noise_variants_and_erosion() {
    for nt in [NoiseType::Ridged, NoiseType::Swiss, NoiseType::Terrace] {
        let spec = NoiseOpSpec {
            noise_type: nt,
            seed: 4242,
            scale: 80.0,
            octaves: 5,
            lacunarity: 2.05,
            persistence: 0.5,
            amplitude: 50.0,
            offset: 0.0,
            domain_warp: 24.0,
            blend_mode: BlendMode::Add,
        };
        let v = sample_noise_spec(123.4, -456.7, &spec);
        assert!(v.is_finite() && v.abs() <= 120.0);
    }

    let dir = temp_dir("organic");
    let mgr = WorldManager::new(dir.clone()).unwrap();
    let cfg = mgr
        .create_world(CreateWorldRequest {
            name: "OrganicTest".to_string(),
            seed: Some(99),
            size_blocks: Some(50_000),
            min_y: Some(-64),
            max_y: Some(384),
            sea_level: Some(62),
            macro_climate: None,
            continental_rules: None,
        })
        .unwrap();
    let world_arc = mgr.get_world(&cfg.id).unwrap();
    let mut world = world_arc.lock().unwrap();
    let modified = apply_area_operation(
        &mut world,
        &AreaOperationRequest {
            selection: SelectionMaskSpec {
                shape: SelectionShape::Rect {
                    min_x: -60.0,
                    min_z: -60.0,
                    max_x: 60.0,
                    max_z: 60.0,
                },
                filter_min_height: None,
                filter_max_height: None,
                filter_max_slope: None,
            },
            max_solid_height: Some(115.0),
            min_solid_height: None,
            clamp_mode: Some(HeightClampMode::SoftKnee),
            base_flatten_height: None,
            base_flatten_strength: None,
            noise: Some(NoiseOpSpec {
                noise_type: NoiseType::Swiss,
                seed: 888,
                scale: 55.0,
                octaves: 5,
                lacunarity: 2.05,
                persistence: 0.5,
                amplitude: 45.0,
                offset: 5.0,
                domain_warp: 22.0,
                blend_mode: BlendMode::Add,
            }),
            edge_smooth_radius: 24.0,
            edge_smooth_iterations: 6,
            organic_edge_noise: Some(0.65),
            erosion_passes: Some(4),
            climate: None,
        },
    )
    .unwrap();
    assert!(modified >= 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn test_custom_drawn_continent_and_lencois_canyons_zones() {
    let res = 96_usize;
    let mut mask = vec![0_u8; res * res];
    let mut zones = vec![0_u8; res * res];

    // Draw custom island silhouette: land in inner circle (dist < 0.72), Lençóis (4) on west half, Canyons (3) on east half
    for z in 0..res {
        for x in 0..res {
            let nx = (x as f32 / (res - 1) as f32) * 2.0 - 1.0;
            let nz = (z as f32 / (res - 1) as f32) * 2.0 - 1.0;
            let d = (nx * nx + nz * nz).sqrt();
            if d < 0.72 {
                let w = ((0.72 - d) / 0.25).clamp(0.0, 1.0);
                mask[z * res + x] = (w * 255.0).round() as u8;
                zones[z * res + x] = if nx < 0.0 { 4 } else { 3 };
            }
        }
    }

    let mut rule = ContinentRule {
        id: "drawn1".to_string(),
        name: "Ilha Lençóis & Cânions".to_string(),
        center_x: 2000.0,
        center_z: -1500.0,
        size_blocks: 6000.0,
        aspect_ratio: 1.0,
        rotation_deg: 0.0,
        coastline_roughness: 0.1,
        max_elevation: 180.0,
        climate: ContinentClimate::Auto,
        rivers_enabled: true,
        river_density: 1.0,
        river_width: 1.0,
        river_depth: 5.0,
        design_res: res as u16,
        mask_b64: Some(encode_b64(&mask)),
        zones_b64: Some(encode_b64(&zones)),
        rivers_b64: None,
        decoded: None,
    };
    rule.hydrate();
    assert!(rule.decoded.is_some());

    let dir = temp_dir("drawn_continent");
    let mgr = WorldManager::new(dir.clone()).unwrap();
    let cfg = mgr
        .create_world(CreateWorldRequest {
            name: "DrawnTest".to_string(),
            seed: Some(4242),
            size_blocks: Some(50_000),
            min_y: Some(-64),
            max_y: Some(384),
            sea_level: Some(62),
            macro_climate: None,
            continental_rules: Some(ContinentalRulesConfig {
                enabled: true,
                ocean_margin: 1800.0,
                continents: vec![rule],
            }),
        })
        .unwrap();

    // West side (Lençóis zone): verify sand dunes + interdune lagoon water_level exists
    let mut found_sand_crest = false;
    let mut found_lagoon = false;
    for dx in (-1500..=-300).step_by(12) {
        let col = sample_macro_column(
            2000 + dx,
            -1500,
            cfg.seed,
            cfg.sea_level,
            cfg.min_y,
            cfg.max_y,
            &cfg.macro_climate,
            &cfg.continental_rules,
        );
        if col.material == MaterialId::Sand && col.height > cfg.sea_level as f32 + 4.0 {
            found_sand_crest = true;
        }
        if col.material == MaterialId::Sand && col.height < cfg.sea_level as f32 && col.water_level >= cfg.sea_level as f32 {
            found_lagoon = true;
        }
    }
    assert!(found_sand_crest, "Expected Lençóis sand dune crests");
    assert!(found_lagoon, "Expected Lençóis interdune lagoons");

    // Outside drawn continent must be ocean
    let ocean = sample_macro_column(
        2000 + 3800,
        -1500,
        cfg.seed,
        cfg.sea_level,
        cfg.min_y,
        cfg.max_y,
        &cfg.macro_climate,
        &cfg.continental_rules,
    );
    assert!(ocean.height < cfg.sea_level as f32);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn test_caves_and_ores_in_mca_export() {
    let dir = temp_dir("caves_ores");
    let mgr = WorldManager::new(dir.clone()).unwrap();
    let cfg = mgr
        .create_world(CreateWorldRequest {
            name: "CavesOres".to_string(),
            seed: Some(9090),
            size_blocks: Some(50_000),
            min_y: Some(-64),
            max_y: Some(320),
            sea_level: Some(62),
            macro_climate: None,
            continental_rules: None,
        })
        .unwrap();

    let mut tile = TileData::generate_procedural(0, 0, &cfg);
    for z in 0..512 {
        for x in 0..512 {
            let idx = z * 512 + x;
            tile.heights[idx] = 100.0;
            tile.water_levels[idx] = cfg.min_y as f32;
            tile.temperatures[idx] = if x < 256 { 0.5 } else { -0.2 };
            tile.moistures[idx] = 0.9;
            tile.biomes[idx] = if x < 256 {
                BiomeId::Forest as u16
            } else {
                BiomeId::SnowyPlains as u16
            };
            tile.materials[idx] = MaterialId::Stone as u8;
            tile.vegetation[idx] = 0;
        }
    }
    let mut ug = UndergroundConfig::default();
    ug.caves_enabled = true;
    ug.cave_density = 1.0;
    ug.ores_enabled = true;
    ug.ores.diamond = 2.5;
    let mca = build_region_mca(&tile, cfg.min_y, cfg.max_y, cfg.seed, true, &ug).unwrap();
    assert!(mca.len() > 8192);
    assert_eq!(mca.len() % 4096, 0);
    assert!(mca_contains_text(&mca, b"minecraft:lush_caves"));
    assert!(mca_contains_text(&mca, b"minecraft:snowy_slopes"));
    assert!(mca_contains_text(&mca, b"minecraft:packed_ice"));
    assert!(mca_contains_text(&mca, b"minecraft:moss_block"));
    let _ = std::fs::remove_dir_all(&dir);
}

fn mca_contains_text(mca: &[u8], needle: &[u8]) -> bool {
    for idx in 0..1024 {
        let loc = u32::from_be_bytes(mca[idx * 4..idx * 4 + 4].try_into().unwrap());
        let sector = (loc >> 8) as usize;
        if sector < 2 {
            continue;
        }
        let off = sector * 4096;
        if off + 5 > mca.len() {
            continue;
        }
        let len = u32::from_be_bytes(mca[off..off + 4].try_into().unwrap()) as usize;
        if len <= 1 || off + 4 + len > mca.len() || mca[off + 4] != 2 {
            continue;
        }
        let mut dec = ZlibDecoder::new(&mca[off + 5..off + 4 + len]);
        let mut raw = Vec::new();
        if dec.read_to_end(&mut raw).is_ok()
            && raw.windows(needle.len()).any(|w| w == needle)
        {
            return true;
        }
    }
    false
}

#[test]
fn test_per_continent_rivers_volcanic_lava_and_deep_valleys() {
    let res = 96_usize;

    // Helper to build a circular landmass mask
    let make_circle_mask = || {
        let mut m = vec![0_u8; res * res];
        for z in 0..res {
            for x in 0..res {
                let nx = (x as f32 / (res - 1) as f32) * 2.0 - 1.0;
                let nz = (z as f32 / (res - 1) as f32) * 2.0 - 1.0;
                let d = (nx * nx + nz * nz).sqrt();
                if d < 0.85 {
                    let w = ((0.85 - d) / 0.25).clamp(0.0, 1.0);
                    m[z * res + x] = (w * 255.0).round() as u8;
                }
            }
        }
        m
    };

    // Continent A: rivers disabled
    let cont_a = ContinentRule {
        id: "cont_no_rivers".to_string(),
        name: "Sem Rios".to_string(),
        center_x: -10_000.0,
        center_z: 0.0,
        size_blocks: 3500.0,
        aspect_ratio: 1.0,
        rotation_deg: 0.0,
        coastline_roughness: 0.1,
        max_elevation: 160.0,
        climate: ContinentClimate::Temperate,
        rivers_enabled: false,
        river_density: 1.0,
        river_width: 1.0,
        river_depth: 5.0,
        design_res: 0,
        mask_b64: None,
        zones_b64: None,
        rivers_b64: None,
        decoded: None,
    };

    // Continent B: custom painted river channel across equator
    let mask_b = make_circle_mask();
    let zones_b = vec![1_u8; res * res]; // Plains
    let mut rivers_b = vec![0_u8; res * res];
    for z in 45..=50 {
        for x in 18..(res - 18) {
            if mask_b[z * res + x] > 10 {
                rivers_b[z * res + x] = 255;
            }
        }
    }
    let mut cont_b = ContinentRule {
        id: "cont_manual_river".to_string(),
        name: "Com Rio Manual".to_string(),
        center_x: 0.0,
        center_z: 0.0,
        size_blocks: 3200.0,
        aspect_ratio: 1.0,
        rotation_deg: 0.0,
        coastline_roughness: 0.05,
        max_elevation: 160.0,
        climate: ContinentClimate::Temperate,
        rivers_enabled: true,
        river_density: 1.0,
        river_width: 1.2,
        river_depth: 6.0,
        design_res: res as u16,
        mask_b64: Some(encode_b64(&mask_b)),
        zones_b64: Some(encode_b64(&zones_b)),
        rivers_b64: Some(encode_b64(&rivers_b)),
        decoded: None,
    };
    cont_b.hydrate();

    // Continent C: Volcanic at tile (1, 0) center (x in [512..1023], z in [0..511])
    let mask_c = make_circle_mask();
    let zones_c = vec![6_u8; res * res];
    let mut cont_c = ContinentRule {
        id: "cont_volc".to_string(),
        name: "Vulcânia".to_string(),
        center_x: 768.0,
        center_z: 256.0,
        size_blocks: 2600.0,
        aspect_ratio: 1.0,
        rotation_deg: 0.0,
        coastline_roughness: 0.1,
        max_elevation: 230.0,
        climate: ContinentClimate::Volcanic,
        rivers_enabled: true,
        river_density: 1.4,
        river_width: 1.4,
        river_depth: 6.0,
        design_res: res as u16,
        mask_b64: Some(encode_b64(&mask_c)),
        zones_b64: Some(encode_b64(&zones_c)),
        rivers_b64: None,
        decoded: None,
    };
    cont_c.hydrate();

    // Continent D: Deep valleys at tile (10, 0) center (x in [5120..5631], z in [0..511])
    // West inside tile (nx ~ -0.3) = Sulfur Basin (7); East (nx ~ +0.3) = Pale Garden (8)
    let mask_d = make_circle_mask();
    let mut zones_d = vec![2_u8; res * res]; // Surrounding mountains
    for z in 0..res {
        for x in 0..res {
            let nx = (x as f32 / (res - 1) as f32) * 2.0 - 1.0;
            let nz = (z as f32 / (res - 1) as f32) * 2.0 - 1.0;
            // Two distinct circular basins inside the continent
            if ((nx + 0.34).powi(2) + nz.powi(2)).sqrt() < 0.28 {
                zones_d[z * res + x] = 7; // Sulfur Basin
            } else if ((nx - 0.34).powi(2) + nz.powi(2)).sqrt() < 0.28 {
                zones_d[z * res + x] = 8; // Pale Garden
            }
        }
    }
    let mut cont_d = ContinentRule {
        id: "cont_valleys".to_string(),
        name: "Vales Profundos".to_string(),
        center_x: 5376.0,
        center_z: 256.0,
        size_blocks: 1600.0,
        aspect_ratio: 1.0,
        rotation_deg: 0.0,
        coastline_roughness: 0.05,
        max_elevation: 220.0,
        climate: ContinentClimate::Auto,
        rivers_enabled: false,
        river_density: 1.0,
        river_width: 1.0,
        river_depth: 5.0,
        design_res: res as u16,
        mask_b64: Some(encode_b64(&mask_d)),
        zones_b64: Some(encode_b64(&zones_d)),
        rivers_b64: None,
        decoded: None,
    };
    cont_d.hydrate();

    let dir = temp_dir("rivers_volc_valleys");
    let mgr = WorldManager::new(dir.clone()).unwrap();
    let cfg = mgr
        .create_world(CreateWorldRequest {
            name: "RiversVolcValleys".to_string(),
            seed: Some(31415),
            size_blocks: Some(50_000),
            min_y: Some(-64),
            max_y: Some(320),
            sea_level: Some(62),
            macro_climate: None,
            continental_rules: Some(ContinentalRulesConfig {
                enabled: true,
                ocean_margin: 1800.0,
                continents: vec![cont_a, cont_b, cont_c, cont_d],
            }),
        })
        .unwrap();

    // 1) Verify Continent A has zero rivers
    for dz in (-800..=800).step_by(20) {
        for dx in (-800..=800).step_by(40) {
            let col = sample_macro_column(
                -10_000 + dx,
                dz,
                cfg.seed,
                cfg.sea_level,
                cfg.min_y,
                cfg.max_y,
                &cfg.macro_climate,
                &cfg.continental_rules,
            );
            assert_ne!(col.biome, BiomeId::River);
            assert_ne!(col.biome, BiomeId::FrozenRiver);
        }
    }

    // 2) Verify Continent B painted river carved a water river
    let mut found_manual_river = false;
    for dz in -180..=180 {
        let col = sample_macro_column(
            0,
            dz,
            cfg.seed,
            cfg.sea_level,
            cfg.min_y,
            cfg.max_y,
            &cfg.macro_climate,
            &cfg.continental_rules,
        );
        if col.biome == BiomeId::River && col.water_level > col.height {
            found_manual_river = true;
            break;
        }
    }
    assert!(found_manual_river, "Expected carved river in Continent B manual channel");

    // 3) Verify Volcanic tile (1, 0): tall volcanic peaks + molten lava rivers/lakes in .mca
    let tile_volc = TileData::generate_procedural(1, 0, &cfg);
    let max_volc_h = tile_volc.heights.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let has_lava_col = tile_volc
        .biomes
        .iter()
        .zip(tile_volc.water_levels.iter().zip(tile_volc.heights.iter()))
        .any(|(&b, (&w, &h))| b == BiomeId::LavaRiver as u16 && w > h);
    let has_volc_peak = tile_volc.biomes.iter().any(|&b| b == BiomeId::VolcanicPeaks as u16);
    assert!(max_volc_h > cfg.sea_level as f32 + 55.0, "Expected giant volcanic peak, got max {}", max_volc_h);
    assert!(has_volc_peak, "Expected VolcanicPeaks biome columns");
    assert!(has_lava_col, "Expected LavaRiver / lava lake / crater columns with lava > height");

    let mut ug_no_caves = UndergroundConfig::default();
    ug_no_caves.caves_enabled = false;
    ug_no_caves.ores_enabled = false;
    let mca_volc = build_region_mca(&tile_volc, cfg.min_y, cfg.max_y, cfg.seed, false, &ug_no_caves).unwrap();
    assert!(mca_contains_text(&mca_volc, b"minecraft:lava"), "Volcanic .mca must contain minecraft:lava");
    assert!(
        mca_contains_text(&mca_volc, b"minecraft:basalt") || mca_contains_text(&mca_volc, b"minecraft:magma_block"),
        "Volcanic .mca must contain basalt/magma blocks"
    );

    // 4) Verify Deep Valleys tile (10, 0): tall valley walls (> sea + 55) + SulfurBasin & PaleGarden at low floor (< sea + 20)
    let tile_val = TileData::generate_procedural(10, 0, &cfg);
    let max_wall_h = tile_val.heights.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let mut sulfur_heights = Vec::new();
    let mut pale_heights = Vec::new();
    for (i, &b) in tile_val.biomes.iter().enumerate() {
        if b == BiomeId::SulfurBasin as u16 {
            sulfur_heights.push(tile_val.heights[i]);
        } else if b == BiomeId::PaleGarden as u16 {
            pale_heights.push(tile_val.heights[i]);
        }
    }
    assert!(!sulfur_heights.is_empty(), "Expected SulfurBasin columns at deep valley floor");
    assert!(!pale_heights.is_empty(), "Expected PaleGarden columns at deep valley floor");
    let avg_sulfur = sulfur_heights.iter().sum::<f32>() / sulfur_heights.len() as f32;
    let avg_pale = pale_heights.iter().sum::<f32>() / pale_heights.len() as f32;
    assert!(
        max_wall_h - avg_sulfur >= 35.0,
        "Expected Sulfur Basin inside deep valley (wall {} vs sulfur floor {})",
        max_wall_h,
        avg_sulfur
    );
    assert!(
        max_wall_h - avg_pale >= 35.0,
        "Expected Pale Garden inside deep valley (wall {} vs pale floor {})",
        max_wall_h,
        avg_pale
    );

    let mca_val = build_region_mca(&tile_val, cfg.min_y, cfg.max_y, cfg.seed, true, &ug_no_caves).unwrap();
    assert!(mca_contains_text(&mca_val, b"minecraft:pale_garden"), "Valley .mca must contain minecraft:pale_garden biome");
    assert!(mca_contains_text(&mca_val, b"minecraft:pale_moss_block"), "Valley .mca must contain minecraft:pale_moss_block");
    assert!(
        mca_contains_text(&mca_val, b"minecraft:yellow_concrete_powder") || mca_contains_text(&mca_val, b"minecraft:yellow_terracotta"),
        "Valley .mca must contain sulfur blocks"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn test_export_manifest_and_cleanup_helpers() {
    let dir = temp_dir("manifest_cleanup");
    let mgr = WorldManager::new(dir.clone()).unwrap();
    let cfg = mgr
        .create_world(CreateWorldRequest {
            name: "Manifest Test!".to_string(),
            seed: Some(7070),
            size_blocks: Some(50_000),
            min_y: Some(-64),
            max_y: Some(384),
            sea_level: Some(62),
            macro_climate: None,
            continental_rules: None,
        })
        .unwrap();

    let world_arc = mgr.get_world(&cfg.id).unwrap();
    let req = ExportWorldRequest {
        min_x: 0,
        min_z: 0,
        max_x: 511,
        max_z: 511,
        include_vegetation: false,
        include_datapack: true,
        underground: UndergroundConfig::default(),
    };

    {
        let mut world = world_arc.lock().unwrap();
        let manifest = build_export_manifest(&mut world, &req).unwrap();
        assert_eq!(manifest.world_folder, "Manifest_Test_");
        assert_eq!(manifest.regions, vec![[0, 0]]);
        assert_eq!(manifest.datapack_files.len(), 2);
        let decoded_level = decode_b64(&manifest.level_dat_b64).expect("valid base64 level.dat");
        assert!(decoded_level.len() > 20);
        // Gzip header magic bytes
        assert_eq!(&decoded_level[0..2], &[0x1f, 0x8b]);

        let zip_path = dir.join("test_export.zip");
        export_world_zip(&mut world, &req, &zip_path, |_d, _t| {}).unwrap();
        assert!(zip_path.exists());
        assert!(std::fs::metadata(&zip_path).unwrap().len() > 8192);
    }

    // Verify cleanup_exports_dir keeps running job archives and removes stale archives
    let exports_dir = dir.join("exports_tmp");
    std::fs::create_dir_all(&exports_dir).unwrap();
    std::fs::write(exports_dir.join("w_keep123.zip"), b"keep").unwrap();
    std::fs::write(exports_dir.join("w_stale456.zip"), b"stale_bytes").unwrap();
    let mut keep = std::collections::HashSet::new();
    keep.insert("keep123".to_string());
    let (removed, freed) = cleanup_exports_dir(&exports_dir, &keep);
    assert_eq!(removed, 1);
    assert_eq!(freed, 11);
    assert!(exports_dir.join("w_keep123.zip").exists());
    assert!(!exports_dir.join("w_stale456.zip").exists());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn test_canyon_strata_and_cliff_safe_caves() {
    let res = 96_usize;
    let mut mask = vec![0_u8; res * res];
    let mut zones_valley = vec![1_u8; res * res]; // Plains surrounding the valley
    let mut zones_canyon = vec![3_u8; res * res]; // Canyon (Zone 3)

    for z in 0..res {
        for x in 0..res {
            let nx = (x as f32 / (res - 1) as f32) * 2.0 - 1.0;
            let nz = (z as f32 / (res - 1) as f32) * 2.0 - 1.0;
            let d = (nx * nx + nz * nz).sqrt();
            if d < 0.88 {
                let w = ((0.88 - d) / 0.2).clamp(0.0, 1.0);
                mask[z * res + x] = (w * 255.0).round() as u8;
                if d < 0.25 {
                    zones_valley[z * res + x] = 8; // Pale Garden valley at center
                }
            } else {
                zones_canyon[z * res + x] = 0;
            }
        }
    }

    let mut valley_cont = ContinentRule {
        id: "wide_valley".to_string(),
        name: "Wide Rim Pale Valley".to_string(),
        center_x: 0.0,
        center_z: 0.0,
        size_blocks: 4800.0,
        aspect_ratio: 1.0,
        rotation_deg: 0.0,
        coastline_roughness: 0.05,
        max_elevation: 210.0,
        climate: ContinentClimate::Auto,
        rivers_enabled: false,
        river_density: 1.0,
        river_width: 1.0,
        river_depth: 5.0,
        design_res: res as u16,
        mask_b64: Some(encode_b64(&mask)),
        zones_b64: Some(encode_b64(&zones_valley)),
        rivers_b64: None,
        decoded: None,
    };
    valley_cont.hydrate();
    assert!(valley_cont.decoded.as_ref().unwrap().has_painted_valley);

    let mut canyon_cont = ContinentRule {
        id: "canyon_test".to_string(),
        name: "Cânions".to_string(),
        center_x: 10_240.0,
        center_z: 256.0,
        size_blocks: 2400.0,
        aspect_ratio: 1.0,
        rotation_deg: 0.0,
        coastline_roughness: 0.05,
        max_elevation: 210.0,
        climate: ContinentClimate::Badlands,
        rivers_enabled: false,
        river_density: 1.0,
        river_width: 1.0,
        river_depth: 5.0,
        design_res: res as u16,
        mask_b64: Some(encode_b64(&mask)),
        zones_b64: Some(encode_b64(&zones_canyon)),
        rivers_b64: None,
        decoded: None,
    };
    canyon_cont.hydrate();

    let dir = temp_dir("canyon_strata");
    let mgr = WorldManager::new(dir.clone()).unwrap();
    let cfg = mgr
        .create_world(CreateWorldRequest {
            name: "CanyonAndRimTest".to_string(),
            seed: Some(5555),
            size_blocks: Some(50_000),
            min_y: Some(-64),
            max_y: Some(320),
            sea_level: Some(62),
            macro_climate: None,
            continental_rules: Some(ContinentalRulesConfig {
                enabled: true,
                ocean_margin: 1800.0,
                continents: vec![valley_cont, canyon_cont],
            }),
        })
        .unwrap();

    // Verify wide mountain rim outside the Pale Garden valley (radius 600..900 blocks around center 0,0)
    // Radius of painted valley = 0.25 * 2400 = 600 blocks. At dx=650..850 (200m+ outside valley), rim must stay elevated!
    let mut wide_rim_high_cols = 0;
    for dx in (640..=860).step_by(20) {
        let col = sample_macro_column(
            dx,
            0,
            cfg.seed,
            cfg.sea_level,
            cfg.min_y,
            cfg.max_y,
            &cfg.macro_climate,
            &cfg.continental_rules,
        );
        if col.height > cfg.sea_level as f32 + 45.0 {
            wide_rim_high_cols += 1;
        }
    }
    assert!(
        wide_rim_high_cols >= 8,
        "Expected wide elevated mountain rim over >200 blocks outside Pale valley, got {} cols",
        wide_rim_high_cols
    );

    // Verify Pale Garden center is deep valley bottom
    let center_col = sample_macro_column(
        0,
        0,
        cfg.seed,
        cfg.sea_level,
        cfg.min_y,
        cfg.max_y,
        &cfg.macro_climate,
        &cfg.continental_rules,
    );
    assert_eq!(center_col.biome, BiomeId::PaleGarden);
    assert!(center_col.height < cfg.sea_level as f32 + 20.0);

    // Export Canyon tile (20, 0) covering (10240..10751, 0..511) with aggressive 3D caves
    let tile_canyon = TileData::generate_procedural(20, 0, &cfg);
    let mut ug = UndergroundConfig::default();
    ug.caves_enabled = true;
    ug.cave_density = 0.75;
    ug.surface_openings = true;
    let mca = build_region_mca(&tile_canyon, cfg.min_y, cfg.max_y, cfg.seed, true, &ug).unwrap();
    assert!(mca.len() > 8192);
    assert!(
        mca_contains_text(&mca, b"minecraft:orange_terracotta")
            || mca_contains_text(&mca, b"minecraft:brown_terracotta"),
        "Expected horizontal terracotta strata bands in exported Canyon .mca"
    );

    let _ = std::fs::remove_dir_all(&dir);
}
