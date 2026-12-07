use crate::types::{BiomeId, MacroClimateConfig, MaterialId, NoiseOpSpec, NoiseType};

#[inline]
pub fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9e3779b97f4a7c15);
    let mut z = x;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
    z ^ (z >> 31)
}

#[inline]
pub fn hash2d(ix: i64, iz: i64, seed: u64) -> u64 {
    let hx = (ix as u64).wrapping_mul(0x9e3779b97f4a7c15);
    let hz = (iz as u64).wrapping_mul(0xc2b2ae3d27d4eb4f);
    splitmix64(hx ^ hz ^ seed)
}

#[inline]
fn fade(t: f32) -> f32 {
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

#[inline]
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

#[inline]
fn grad2(hash: u64, dx: f32, dz: f32) -> f32 {
    match hash & 7 {
        0 => dx + dz,
        1 => -dx + dz,
        2 => dx - dz,
        3 => -dx - dz,
        4 => dx * 1.4142135,
        5 => -dx * 1.4142135,
        6 => dz * 1.4142135,
        _ => -dz * 1.4142135,
    }
}

/// 2D Perlin noise returning approximately [-1.0, 1.0].
pub fn perlin2(x: f32, z: f32, seed: u64) -> f32 {
    let xi = x.floor() as i64;
    let zi = z.floor() as i64;
    let xf = x - x.floor();
    let zf = z - z.floor();

    let u = fade(xf);
    let v = fade(zf);

    let g00 = grad2(hash2d(xi, zi, seed), xf, zf);
    let g10 = grad2(hash2d(xi + 1, zi, seed), xf - 1.0, zf);
    let g01 = grad2(hash2d(xi, zi + 1, seed), xf, zf - 1.0);
    let g11 = grad2(hash2d(xi + 1, zi + 1, seed), xf - 1.0, zf - 1.0);

    let x1 = lerp(g00, g10, u);
    let x2 = lerp(g01, g11, u);
    (lerp(x1, x2, v) * 0.70710677).clamp(-1.0, 1.0)
}

/// 2D Simplex noise returning approximately [-1.0, 1.0].
pub fn simplex2(x: f32, z: f32, seed: u64) -> f32 {
    const F2: f32 = 0.36602542; // 0.5 * (sqrt(3) - 1)
    const G2: f32 = 0.21132487; // (3 - sqrt(3)) / 6

    let s = (x + z) * F2;
    let i = (x + s).floor() as i64;
    let j = (z + s).floor() as i64;
    let t = (i + j) as f32 * G2;
    let x0 = x - (i as f32 - t);
    let z0 = z - (j as f32 - t);

    let (i1, j1) = if x0 > z0 { (1, 0) } else { (0, 1) };

    let x1 = x0 - i1 as f32 + G2;
    let z1 = z0 - j1 as f32 + G2;
    let x2 = x0 - 1.0 + 2.0 * G2;
    let z2 = z0 - 1.0 + 2.0 * G2;

    let contrib = |px: f32, pz: f32, h: u64| -> f32 {
        let t = 0.5 - px * px - pz * pz;
        if t < 0.0 {
            0.0
        } else {
            let t2 = t * t;
            t2 * t2 * grad2(h, px, pz)
        }
    };

    let n0 = contrib(x0, z0, hash2d(i, j, seed));
    let n1 = contrib(x1, z1, hash2d(i + i1, j + j1, seed));
    let n2 = contrib(x2, z2, hash2d(i + 1, j + 1, seed));

    (45.0 * (n0 + n1 + n2)).clamp(-1.0, 1.0)
}

/// 2D Worley / Voronoi cellular noise (F2 - F1 ridge or F1 cell distance) mapped to [-1.0, 1.0].
pub fn voronoi2(x: f32, z: f32, seed: u64) -> f32 {
    let xi = x.floor() as i64;
    let zi = z.floor() as i64;
    let mut f1 = 1e9_f32;
    let mut f2 = 1e9_f32;

    for dz in -1..=1 {
        for dx in -1..=1 {
            let cx = xi + dx;
            let cz = zi + dz;
            let h = hash2d(cx, cz, seed);
            let ox = ((h & 0xffff) as f32) / 65535.0;
            let oz = (((h >> 16) & 0xffff) as f32) / 65535.0;
            let px = cx as f32 + ox - x;
            let pz = cz as f32 + oz - z;
            let dist = (px * px + pz * pz).sqrt();
            if dist < f1 {
                f2 = f1;
                f1 = dist;
            } else if dist < f2 {
                f2 = dist;
            }
        }
    }

    ((f2 - f1) * 1.4 - 0.6).clamp(-1.0, 1.0)
}

/// Evaluate fractal noise stack according to `NoiseOpSpec`, returning world height delta/value.
pub fn sample_noise_spec(wx: f32, wz: f32, spec: &NoiseOpSpec) -> f32 {
    let scale = spec.scale.max(1.0);
    let mut sx = wx / scale;
    let mut sz = wz / scale;

    if spec.domain_warp > 0.0 {
        let warp_x = simplex2(sx * 0.65 + 13.7, sz * 0.65 - 7.1, spec.seed ^ 0xA1B2C3);
        let warp_z = simplex2(sx * 0.65 - 5.3, sz * 0.65 + 19.4, spec.seed ^ 0xD4E5F6);
        sx += warp_x * (spec.domain_warp / scale);
        sz += warp_z * (spec.domain_warp / scale);
    }

    let octaves = spec.octaves.clamp(1, 10);
    let mut freq = 1.0_f32;
    let mut amp = 1.0_f32;
    let mut sum = 0.0_f32;
    let mut norm = 0.0_f32;

    for oct in 0..octaves {
        let oct_seed = spec.seed.wrapping_add((oct as u64).wrapping_mul(1013904223));
        let raw = match spec.noise_type {
            NoiseType::Perlin => perlin2(sx * freq, sz * freq, oct_seed),
            NoiseType::Simplex => simplex2(sx * freq, sz * freq, oct_seed),
            NoiseType::Ridged => {
                let n = 1.0 - simplex2(sx * freq, sz * freq, oct_seed).abs();
                (n * n) * 2.0 - 1.0
            }
            NoiseType::Billow => simplex2(sx * freq, sz * freq, oct_seed).abs() * 2.0 - 1.0,
            NoiseType::Voronoi => voronoi2(sx * freq, sz * freq, oct_seed),
        };
        sum += raw * amp;
        norm += amp;
        freq *= spec.lacunarity.max(1.05);
        amp *= spec.persistence.clamp(0.05, 0.95);
    }

    let normalized = if norm > 0.0 { sum / norm } else { 0.0 };
    normalized * spec.amplitude + spec.offset
}

fn fbm_simplex(x: f32, z: f32, seed: u64, octaves: u8, lacunarity: f32, persistence: f32) -> f32 {
    let mut freq = 1.0_f32;
    let mut amp = 1.0_f32;
    let mut sum = 0.0_f32;
    let mut norm = 0.0_f32;
    for i in 0..octaves {
        sum += simplex2(x * freq, z * freq, seed.wrapping_add(i as u64 * 7919)) * amp;
        norm += amp;
        freq *= lacunarity;
        amp *= persistence;
    }
    if norm > 0.0 { sum / norm } else { 0.0 }
}

fn ridged_fbm(x: f32, z: f32, seed: u64, octaves: u8) -> f32 {
    let mut freq = 1.0_f32;
    let mut amp = 1.0_f32;
    let mut sum = 0.0_f32;
    let mut norm = 0.0_f32;
    for i in 0..octaves {
        let n = 1.0 - simplex2(x * freq, z * freq, seed.wrapping_add(i as u64 * 12347)).abs();
        sum += (n * n) * amp;
        norm += amp;
        freq *= 2.1;
        amp *= 0.5;
    }
    if norm > 0.0 { sum / norm } else { 0.0 }
}

pub struct ColumnSample {
    pub height: f32,
    pub temperature: f32,
    pub moisture: f32,
    pub biome: BiomeId,
    pub vegetation: u8,
    pub material: MaterialId,
    pub water_level: f32,
}

/// Deterministic macro generator for any coordinate inside a 50k x 50k world.
pub fn sample_macro_column(
    wx: i32,
    wz: i32,
    seed: u64,
    sea_level: i32,
    min_y: i32,
    max_y: i32,
    cfg: &MacroClimateConfig,
) -> ColumnSample {
    let x = wx as f32;
    let z = wz as f32;

    // Domain-warped continent field
    let warp_x = simplex2(x / (cfg.continent_scale * 0.45), z / (cfg.continent_scale * 0.45), seed ^ 0x11) * 420.0;
    let warp_z = simplex2(x / (cfg.continent_scale * 0.45) + 31.4, z / (cfg.continent_scale * 0.45) - 18.2, seed ^ 0x22) * 420.0;

    let cont = fbm_simplex(
        (x + warp_x) / cfg.continent_scale.max(200.0),
        (z + warp_z) / cfg.continent_scale.max(200.0),
        seed ^ 0x101,
        5,
        2.05,
        0.52,
    );

    // Mountain ridge belts where continentalness is positive
    let m_mask = ((cont + 0.15) * 1.4).clamp(0.0, 1.0);
    let ridges = ridged_fbm(
        (x + warp_x * 0.5) / cfg.mountain_scale.max(100.0),
        (z + warp_z * 0.5) / cfg.mountain_scale.max(100.0),
        seed ^ 0x202,
        5,
    );
    let detail = fbm_simplex(x / 180.0, z / 180.0, seed ^ 0x303, 4, 2.1, 0.48);

    // River carving using absolute noise zero-crossing
    let river_val = fbm_simplex(
        (x + warp_x * 0.7) / 1450.0,
        (z + warp_z * 0.7) / 1450.0,
        seed ^ 0x404,
        3,
        2.0,
        0.5,
    )
    .abs();
    let river_factor = (1.0 - (river_val / 0.036).min(1.0)).powf(2.0);

    let sea = sea_level as f32;
    let mut height = sea + cont * (cfg.base_amplitude * 0.55)
        + (ridges.powf(1.6) * m_mask * cfg.base_amplitude)
        + detail * 14.0;

    // Carve rivers down toward sea level - 3 when on land
    if cont > -0.04 && river_factor > 0.01 && height < sea + 65.0 {
        let river_target = sea - 3.5;
        let carve_blend = river_factor * (1.0 - ((height - sea) / 65.0).clamp(0.0, 1.0));
        height = lerp(height, river_target, carve_blend * 0.88);
    }

    height = height.clamp((min_y + 4) as f32, (max_y - 4) as f32);

    // Temperature: latitude gradient + large climate noise + altitude lapse rate
    let lat_temp = (1.0 - (z.abs() / 25000.0).clamp(0.0, 1.0)) * 0.7 - 0.15;
    let climate_temp = fbm_simplex(
        x / cfg.temperature_scale.max(300.0),
        z / cfg.temperature_scale.max(300.0),
        seed ^ 0x505,
        4,
        2.0,
        0.5,
    ) * 0.85;
    let alt_above_sea = (height - sea).max(0.0);
    let lapse = (alt_above_sea / 180.0) * 0.75;
    let temperature = (0.65 + lat_temp + climate_temp + cfg.temperature_bias - lapse).clamp(-0.6, 2.0);

    // Moisture
    let raw_moist = fbm_simplex(
        x / cfg.moisture_scale.max(300.0),
        z / cfg.moisture_scale.max(300.0),
        seed ^ 0x606,
        4,
        2.0,
        0.5,
    );
    let moisture = (0.5 + raw_moist * 0.55 + cfg.moisture_bias).clamp(0.0, 1.0);

    let is_river = cont > -0.04 && river_factor > 0.55 && height <= sea + 1.5;
    let (biome, material, vegetation) = classify_column(
        height,
        sea,
        temperature,
        moisture,
        is_river,
        detail,
    );

    let water_level = if height < sea { sea } else { min_y as f32 };

    ColumnSample {
        height,
        temperature,
        moisture,
        biome,
        vegetation,
        material,
        water_level,
    }
}

/// Classify biome, default topsoil material, and vegetation density from height + climate.
pub fn classify_column(
    height: f32,
    sea: f32,
    temperature: f32,
    moisture: f32,
    is_river: bool,
    variation: f32,
) -> (BiomeId, MaterialId, u8) {
    if is_river && height < sea + 2.0 {
        return if temperature < 0.05 {
            (BiomeId::FrozenRiver, MaterialId::Gravel, 0)
        } else {
            (BiomeId::River, MaterialId::Sand, 15)
        };
    }

    if height < sea - 14.0 {
        return if temperature < 0.0 {
            (BiomeId::FrozenOcean, MaterialId::Gravel, 0)
        } else {
            (BiomeId::DeepOcean, MaterialId::Gravel, 0)
        };
    }

    if height < sea - 1.5 {
        return if temperature < 0.0 {
            (BiomeId::FrozenOcean, MaterialId::Sand, 0)
        } else {
            (BiomeId::Ocean, MaterialId::Sand, 5)
        };
    }

    if height < sea + 2.5 {
        return if temperature < 0.05 {
            (BiomeId::SnowyBeach, MaterialId::Sand, 0)
        } else if moisture > 0.78 && temperature > 0.65 {
            (BiomeId::MangroveSwamp, MaterialId::Mud, 140)
        } else {
            (BiomeId::Beach, MaterialId::Sand, 5)
        };
    }

    // High alpine peaks
    let alt = height - sea;
    if alt > 115.0 {
        return if temperature < 0.12 {
            (BiomeId::FrozenPeaks, MaterialId::SnowBlock, 0)
        } else if alt > 135.0 {
            (BiomeId::JaggedPeaks, MaterialId::Stone, 0)
        } else {
            (BiomeId::StonyPeaks, MaterialId::Stone, 5)
        };
    }

    if alt > 82.0 {
        if temperature < 0.15 {
            return (BiomeId::SnowySlopes, MaterialId::SnowBlock, 12);
        }
        if moisture > 0.58 && temperature > 0.35 && temperature < 0.72 {
            return (BiomeId::CherryGrove, MaterialId::GrassBlock, 115);
        }
        return (BiomeId::Meadow, MaterialId::GrassBlock, 60);
    }

    // Standard land biomes by temperature & moisture
    if temperature < 0.08 {
        if moisture > 0.45 {
            (BiomeId::SnowyTaiga, MaterialId::SnowBlock, 130)
        } else {
            (BiomeId::SnowySlopes, MaterialId::SnowBlock, 25)
        }
    } else if temperature < 0.38 {
        if moisture > 0.68 {
            (BiomeId::OldGrowthPineTaiga, MaterialId::Podzol, 185)
        } else if moisture > 0.42 {
            (BiomeId::Taiga, MaterialId::GrassBlock, 145)
        } else {
            (BiomeId::Meadow, MaterialId::GrassBlock, 55)
        }
    } else if temperature < 0.88 {
        if moisture > 0.78 && alt < 14.0 {
            (BiomeId::Swamp, MaterialId::GrassBlock, 120)
        } else if moisture > 0.68 {
            if variation > 0.18 {
                (BiomeId::DarkForest, MaterialId::GrassBlock, 220)
            } else {
                (BiomeId::Forest, MaterialId::GrassBlock, 175)
            }
        } else if moisture > 0.46 {
            if variation > 0.25 {
                (BiomeId::BirchForest, MaterialId::GrassBlock, 150)
            } else if variation < -0.35 && alt > 26.0 {
                (BiomeId::CherryGrove, MaterialId::GrassBlock, 110)
            } else {
                (BiomeId::Forest, MaterialId::GrassBlock, 140)
            }
        } else if moisture > 0.28 {
            if variation > 0.25 {
                (BiomeId::SunflowerPlains, MaterialId::GrassBlock, 45)
            } else {
                (BiomeId::Plains, MaterialId::GrassBlock, 35)
            }
        } else {
            (BiomeId::Savanna, MaterialId::GrassBlock, 55)
        }
    } else {
        // Hot climate
        if moisture > 0.72 {
            if variation > 0.25 {
                (BiomeId::BambooJungle, MaterialId::GrassBlock, 235)
            } else {
                (BiomeId::Jungle, MaterialId::GrassBlock, 240)
            }
        } else if moisture > 0.42 {
            (BiomeId::Savanna, MaterialId::GrassBlock, 60)
        } else if alt > 28.0 && variation > 0.0 {
            (BiomeId::Badlands, MaterialId::Terracotta, 10)
        } else {
            (BiomeId::Desert, MaterialId::Sand, 12)
        }
    }
}
