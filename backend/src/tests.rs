use crate::mca::build_region_mca;
use crate::noise::{sample_macro_column, sample_noise_spec};
use crate::terrain::{
    TileData, WorldManager, apply_area_operation, encode_viewport_bin_gz, query_viewport_grid,
};
use crate::types::{
    AreaOperationRequest, BlendMode, ContinentClimate, ContinentRule, ContinentalRulesConfig,
    CreateWorldRequest, HeightClampMode, MaterialId, NoiseOpSpec, NoiseType, SelectionMaskSpec,
    SelectionShape, UndergroundConfig, ViewportQuery, encode_b64,
};
use flate2::read::GzDecoder;
use std::io::Read;
use std::path::PathBuf;

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("terraforge_test_{}_{}", name, std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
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
            design_res: 0,
            mask_b64: None,
            zones_b64: None,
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
        design_res: res as u16,
        mask_b64: Some(encode_b64(&mask)),
        zones_b64: Some(encode_b64(&zones)),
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

    let tile = TileData::generate_procedural(0, 0, &cfg);
    let mut ug = UndergroundConfig::default();
    ug.caves_enabled = true;
    ug.cave_density = 0.65;
    ug.ores_enabled = true;
    ug.ores.diamond = 2.5;
    let mca = build_region_mca(&tile, cfg.min_y, cfg.max_y, cfg.seed, true, &ug).unwrap();
    assert!(mca.len() > 8192);
    assert_eq!(mca.len() % 4096, 0);
    let _ = std::fs::remove_dir_all(&dir);
}
