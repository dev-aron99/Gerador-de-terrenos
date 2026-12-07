use crate::mca::build_region_mca;
use crate::terrain::{TileData, WorldManager, apply_area_operation, query_viewport_grid};
use crate::types::{
    AreaOperationRequest, BlendMode, CreateWorldRequest, HeightClampMode, NoiseOpSpec, NoiseType,
    SelectionMaskSpec, SelectionShape, ViewportQuery,
};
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
        })
        .unwrap();

    let tile = TileData::generate_procedural(0, 0, &cfg);
    let mca = build_region_mca(&tile, cfg.min_y, cfg.max_y, cfg.seed, true).unwrap();
    // Anvil files always have 8192-byte header (4096 locations + 4096 timestamps) + sector-aligned chunks
    assert!(mca.len() > 8192);
    assert_eq!(mca.len() % 4096, 0);
    // Chunk (0,0) starts at sector 2 -> location word >> 8 == 2
    let loc0 = u32::from_be_bytes(mca[0..4].try_into().unwrap());
    assert_eq!(loc0 >> 8, 2);
    assert!((loc0 & 0xFF) >= 1);
    let _ = std::fs::remove_dir_all(&dir);
}
