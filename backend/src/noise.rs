use crate::types::{
    BiomeId, ContinentClimate, ContinentRule, ContinentalRulesConfig, MacroClimateConfig,
    MaterialId, NoiseOpSpec, NoiseType,
};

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

/// Evaluate organic fractal noise stack according to `NoiseOpSpec`, returning world height delta/value.
pub fn sample_noise_spec(wx: f32, wz: f32, spec: &NoiseOpSpec) -> f32 {
    let scale = spec.scale.max(1.0);
    let mut sx = wx / scale;
    let mut sz = wz / scale;

    if spec.domain_warp > 0.0 {
        // 2-stage FBM domain warp for meandering geological chains
        let w1x = simplex2(sx * 0.55 + 13.7, sz * 0.55 - 7.1, spec.seed ^ 0xA1B2C3);
        let w1z = simplex2(sx * 0.55 - 5.3, sz * 0.55 + 19.4, spec.seed ^ 0xD4E5F6);
        let w2x = simplex2(sx * 1.35 + w1x * 0.6 + 3.1, sz * 1.35 + w1z * 0.6 - 9.4, spec.seed ^ 0x918273);
        let w2z = simplex2(sx * 1.35 - w1z * 0.6 - 8.2, sz * 1.35 + w1x * 0.6 + 5.7, spec.seed ^ 0x645342);
        let warp_amt = spec.domain_warp / scale;
        sx += (w1x * 0.72 + w2x * 0.28) * warp_amt;
        sz += (w1z * 0.72 + w2z * 0.28) * warp_amt;
    }

    let octaves = spec.octaves.clamp(1, 10);
    let mut freq = 1.0_f32;
    let mut amp = 1.0_f32;
    let mut sum = 0.0_f32;
    let mut norm = 0.0_f32;
    let mut weight = 1.0_f32;

    for oct in 0..octaves {
        let oct_seed = spec.seed.wrapping_add((oct as u64).wrapping_mul(1013904223));
        let raw = match spec.noise_type {
            NoiseType::Perlin => perlin2(sx * freq, sz * freq, oct_seed),
            NoiseType::Simplex => simplex2(sx * freq, sz * freq, oct_seed),
            NoiseType::Ridged => {
                // Musgrave Ridged Multifractal with octave weight feedback for wide smooth valleys & sharp ridges
                let mut signal = 1.0 - simplex2(sx * freq, sz * freq, oct_seed).abs();
                signal = signal * signal * weight;
                weight = (signal * 1.9).clamp(0.18, 1.0);
                signal * 1.85 - 0.55
            }
            NoiseType::Billow => simplex2(sx * freq, sz * freq, oct_seed).abs() * 2.0 - 1.0,
            NoiseType::Voronoi => voronoi2(sx * freq, sz * freq, oct_seed),
            NoiseType::Swiss => {
                // Slope-attenuated rolling hills & velvety ridges
                let base = simplex2(sx * freq, sz * freq, oct_seed);
                let ridge = 1.0 - base.abs();
                let damped = (ridge * ridge) * weight + base * 0.32;
                weight = (0.35 + ridge * 0.65).clamp(0.25, 1.0);
                (damped * 1.45 - 0.45).clamp(-1.0, 1.0)
            }
            NoiseType::Terrace => {
                // Softstep geological strata blended with organic FBM
                let base = simplex2(sx * freq, sz * freq, oct_seed) * 0.5 + 0.5;
                let steps = 5.0_f32;
                let scaled = base * steps;
                let fl = scaled.floor();
                let frac = scaled - fl;
                let smooth_frac = frac * frac * (3.0 - 2.0 * frac);
                let stepped = (fl + smooth_frac) / steps;
                (stepped * 2.0 - 1.0) * 0.85 + (base * 2.0 - 1.0) * 0.15
            }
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

#[inline]
fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    if edge1 <= edge0 {
        return if x >= edge1 { 1.0 } else { 0.0 };
    }
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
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
    continental_rules: &ContinentalRulesConfig,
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
    let mut height;
    let mut on_land = cont > -0.04;
    let mut best_continent: Option<(&ContinentRule, f32)> = None;

    if continental_rules.enabled && !continental_rules.continents.is_empty() {
        let mut best_land = 0.0_f32;
        let mut min_d = f32::INFINITY;
        let mut winner: Option<&ContinentRule> = None;

        // Evaluate coastline organic warp once per sample
        let coast_n1 = simplex2(x / 1600.0, z / 1600.0, seed ^ 0x771);
        let coast_n2 = simplex2(x / 450.0 + 19.3, z / 450.0 - 11.7, seed ^ 0x772);
        let base_coast_warp = coast_n1 * 0.24 + coast_n2 * 0.09;

        for c in &continental_rules.continents {
            let radius = (c.size_blocks * 0.5).max(250.0);
            let dx = x - c.center_x;
            let dz = z - c.center_z;
            let rad = (-c.rotation_deg).to_radians();
            let (sin_r, cos_r) = rad.sin_cos();
            let rx = (dx * cos_r - dz * sin_r) / radius;
            let aspect = c.aspect_ratio.clamp(0.4, 2.5);
            let rz = (dx * sin_r + dz * cos_r) / (radius * aspect);

            let rough = c.coastline_roughness.clamp(0.0, 1.5);
            let d = (rx * rx + rz * rz).sqrt() + base_coast_warp * rough;
            if d < min_d {
                min_d = d;
            }
            let land_i = 1.0 - smoothstep(0.28, 1.02, d);
            if land_i > best_land {
                best_land = land_i;
                winner = Some(c);
            }
        }

        if best_land <= 0.001 {
            // Guaranteed open ocean outside the N configured continents
            let shelf = smoothstep(1.0, 1.45, min_d);
            height = sea - 4.0 - shelf * 24.0 + detail * 2.2;
            on_land = false;
        } else {
            let c = winner.unwrap();
            best_continent = Some((c, best_land));
            on_land = best_land > 0.14;

            let max_gain = (c.max_elevation.min((max_y - 4) as f32) - sea).max(16.0);
            let rolling = (0.5 + detail * 0.5).clamp(0.0, 1.0);
            let interior_plateau = smoothstep(0.10, 0.55, best_land);
            let mountain_mask = smoothstep(0.32, 0.85, best_land);
            let inland_hills = interior_plateau * (0.14 * max_gain + rolling * 0.18 * max_gain);
            let peaks = ridges.powf(1.55) * mountain_mask * (max_gain * 0.68);
            let coastal_ramp = smoothstep(0.0, 0.25, best_land) * 6.0 - (1.0 - smoothstep(0.0, 0.18, best_land)) * 6.0;
            height = sea + coastal_ramp + inland_hills + peaks + detail * 6.0;

            if height > c.max_elevation {
                let excess = height - c.max_elevation;
                height = c.max_elevation - 8.0 + 8.0 * ((excess + 8.0) / 8.0).tanh();
            }
        }
    } else {
        let m_mask = ((cont + 0.15) * 1.4).clamp(0.0, 1.0);
        height = sea + cont * (cfg.base_amplitude * 0.55)
            + (ridges.powf(1.6) * m_mask * cfg.base_amplitude)
            + detail * 14.0;
    }

    // Carve rivers down toward sea level - 3 when on land
    if on_land && river_factor > 0.01 && height < sea + 65.0 {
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
    let mut temperature = (0.65 + lat_temp + climate_temp + cfg.temperature_bias - lapse).clamp(-0.6, 2.0);

    // Moisture
    let raw_moist = fbm_simplex(
        x / cfg.moisture_scale.max(300.0),
        z / cfg.moisture_scale.max(300.0),
        seed ^ 0x606,
        4,
        2.0,
        0.5,
    );
    let mut moisture = (0.5 + raw_moist * 0.55 + cfg.moisture_bias).clamp(0.0, 1.0);

    // Apply per-continent climate bias when Continental Rules are enabled
    if let Some((c, land_w)) = best_continent {
        let c_blend = smoothstep(0.08, 0.55, land_w);
        if c_blend > 0.0 {
            let target_clim = match c.climate {
                ContinentClimate::Auto => None,
                ContinentClimate::Temperate => Some((0.62 - lapse * 0.65, 0.55)),
                ContinentClimate::Frozen => Some((-0.25 - lapse * 0.4, 0.55)),
                ContinentClimate::Desert => Some((1.45 - lapse * 0.5, 0.15)),
                ContinentClimate::Tropical => Some((1.25 - lapse * 0.5, 0.88)),
                ContinentClimate::Badlands => Some((1.35 - lapse * 0.4, 0.22)),
                ContinentClimate::CherryHighlands => Some((0.55 - lapse * 0.35, 0.66)),
            };
            if let Some((ct, cm)) = target_clim {
                temperature = lerp(temperature, ct + climate_temp * 0.22, c_blend).clamp(-0.6, 2.0);
                moisture = lerp(moisture, cm + raw_moist * 0.15, c_blend).clamp(0.0, 1.0);
            }
        }
    }

    let is_river = on_land && river_factor > 0.55 && height <= sea + 1.5;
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
