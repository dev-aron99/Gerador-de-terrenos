use crate::types::{
    BiomeId, BiomeGenerationRule, ContinentClimate, ContinentRule, ContinentalRulesConfig,
    MacroClimateConfig, MaterialId, NoiseOpSpec, NoiseType,
};
use std::collections::BTreeMap;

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
pub fn hash3d(ix: i64, iy: i64, iz: i64, seed: u64) -> u64 {
    let hx = (ix as u64).wrapping_mul(0x9e3779b97f4a7c15);
    let hy = (iy as u64).wrapping_mul(0xbf58476d1ce4e5b9);
    let hz = (iz as u64).wrapping_mul(0xc2b2ae3d27d4eb4f);
    splitmix64(hx ^ hy ^ hz ^ seed)
}

#[inline]
fn grad3(hash: u64, dx: f32, dy: f32, dz: f32) -> f32 {
    match hash & 15 {
        0 => dx + dy,
        1 => -dx + dy,
        2 => dx - dy,
        3 => -dx - dy,
        4 => dx + dz,
        5 => -dx + dz,
        6 => dx - dz,
        7 => -dx - dz,
        8 => dy + dz,
        9 => -dy + dz,
        10 => dy - dz,
        11 => -dy - dz,
        12 => dy + dx,
        13 => -dy + dz,
        14 => dy - dx,
        _ => -dy - dz,
    }
}

/// Fast deterministic 3D gradient noise returning approximately [-1.0, 1.0].
pub fn noise3(x: f32, y: f32, z: f32, seed: u64) -> f32 {
    let xi = x.floor() as i64;
    let yi = y.floor() as i64;
    let zi = z.floor() as i64;
    let xf = x - x.floor();
    let yf = y - y.floor();
    let zf = z - z.floor();

    let u = fade(xf);
    let v = fade(yf);
    let w = fade(zf);

    let g000 = grad3(hash3d(xi, yi, zi, seed), xf, yf, zf);
    let g100 = grad3(hash3d(xi + 1, yi, zi, seed), xf - 1.0, yf, zf);
    let g010 = grad3(hash3d(xi, yi + 1, zi, seed), xf, yf - 1.0, zf);
    let g110 = grad3(hash3d(xi + 1, yi + 1, zi, seed), xf - 1.0, yf - 1.0, zf);
    let g001 = grad3(hash3d(xi, yi, zi + 1, seed), xf, yf, zf - 1.0);
    let g101 = grad3(hash3d(xi + 1, yi, zi + 1, seed), xf - 1.0, yf, zf - 1.0);
    let g011 = grad3(hash3d(xi, yi + 1, zi + 1, seed), xf, yf - 1.0, zf - 1.0);
    let g111 = grad3(hash3d(xi + 1, yi + 1, zi + 1, seed), xf - 1.0, yf - 1.0, zf - 1.0);

    let x00 = lerp(g000, g100, u);
    let x10 = lerp(g010, g110, u);
    let x01 = lerp(g001, g101, u);
    let x11 = lerp(g011, g111, u);

    let y0 = lerp(x00, x10, v);
    let y1 = lerp(x01, x11, v);
    (lerp(y0, y1, w) * 0.78).clamp(-1.0, 1.0)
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
fn bilerp_buf_u8(buf: &[u8], res: usize, x0: usize, z0: usize, tx: f32, tz: f32) -> f32 {
    let a = buf[z0 * res + x0] as f32 / 255.0;
    let b = buf[z0 * res + x0 + 1] as f32 / 255.0;
    let c = buf[(z0 + 1) * res + x0] as f32 / 255.0;
    let d = buf[(z0 + 1) * res + x0 + 1] as f32 / 255.0;
    lerp(lerp(a, b, tx), lerp(c, d, tx), tz)
}

#[inline]
fn bilerp_buf_f32(buf: &[f32], res: usize, x0: usize, z0: usize, tx: f32, tz: f32) -> f32 {
    let a = buf[z0 * res + x0];
    let b = buf[z0 * res + x0 + 1];
    let c = buf[(z0 + 1) * res + x0];
    let d = buf[(z0 + 1) * res + x0 + 1];
    lerp(lerp(a, b, tx), lerp(c, d, tx), tz)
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

/// Deterministic 64-bit FNV-1a hash for string identifiers (e.g. continent IDs).
#[inline]
pub fn hash_str_u64(s: &str) -> u64 {
    let mut h = 0xcbf29ce484222325_u64;
    for &b in s.as_bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    splitmix64(h)
}

/// 2D Worley / Voronoi cell metrics: returns `(f1_dist, f2_minus_f1, closest_cell_hash)`.
pub fn voronoi_cell(x: f32, z: f32, seed: u64) -> (f32, f32, u64) {
    let xi = x.floor() as i64;
    let zi = z.floor() as i64;
    let mut f1 = 1e9_f32;
    let mut f2 = 1e9_f32;
    let mut best_h = 0_u64;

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
                best_h = h;
            } else if dist < f2 {
                f2 = dist;
            }
        }
    }

    (f1, (f2 - f1).max(0.0), best_h)
}

/// 2D Worley / Voronoi cellular noise (F2 - F1 ridge or F1 cell distance) mapped to [-1.0, 1.0].
pub fn voronoi2(x: f32, z: f32, seed: u64) -> f32 {
    let (_f1, edge, _h) = voronoi_cell(x, z, seed);
    (edge * 1.4 - 0.6).clamp(-1.0, 1.0)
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

/// Evaluates giant volcano cones with summit lava craters and wide inter-volcano lava lakes.
/// Returns `(terrain_height, lava_surface_y, in_crater, in_lava_lake)`.
#[allow(clippy::too_many_arguments)]
fn eval_volcanic_column(
    x: f32,
    z: f32,
    sea: f32,
    max_gain: f32,
    interior_plateau: f32,
    coastal_ramp: f32,
    c_seed: u64,
    detail: f32,
) -> (f32, Option<f32>, bool, bool) {
    let (f1, _edge, chash) = voronoi_cell(x / 420.0, z / 420.0, c_seed ^ 0x85A);
    let ribs = ridged_fbm(x / 105.0, z / 105.0, c_seed ^ 0x85B, 4);
    let basal_crag = (1.0 - simplex2(x / 135.0, z / 135.0, c_seed ^ 0x851).abs()).powf(1.3);

    let is_volcano_cell = (chash % 3) != 0;
    let peak_scale = 0.62 + 0.34 * (((chash >> 8) % 100) as f32 / 100.0);
    let cone = if is_volcano_cell {
        (1.0 - smoothstep(0.05, 0.56, f1)).powf(1.30)
    } else {
        0.0
    };

    let flank_ribs = ribs * (0.14 + cone * 0.22) * max_gain * 0.38;
    let peak_h = interior_plateau * (max_gain * peak_scale) * cone + interior_plateau * flank_ribs * cone;

    let mut height = sea + coastal_ramp + interior_plateau * (14.0 + basal_crag * 22.0 + detail * 4.0) + peak_h;
    let mut lava_surface_y = None;
    let mut in_crater = false;
    let mut in_lava_lake = false;

    // Summit caldera & bubbling lava crater on tall volcanoes
    if is_volcano_cell && interior_plateau > 0.42 && f1 < 0.145 {
        let crater_drop = (1.0 - smoothstep(0.04, 0.125, f1)) * 22.0;
        let rim_boost = smoothstep(0.095, 0.13, f1) * (1.0 - smoothstep(0.13, 0.165, f1)) * 6.0;
        height = height + rim_boost - crater_drop;
        if f1 < 0.088 {
            in_crater = true;
            lava_surface_y = Some(height + 4.5);
        }
    } else if interior_plateau > 0.28 && peak_h < 22.0 {
        // Large inter-volcano lava lakes occupying low basalt basins
        let lake_n = fbm_simplex(x / 360.0, z / 360.0, c_seed ^ 0x85C, 3, 2.0, 0.5);
        if lake_n < -0.16 {
            let deep_t = smoothstep(-0.16, -0.45, lake_n);
            let basin_bed = sea + 0.5 - deep_t * 3.8 + detail * 0.8;
            height = lerp(height, basin_bed, smoothstep(-0.16, -0.26, lake_n));
            if lake_n < -0.20 {
                in_lava_lake = true;
                lava_surface_y = Some(sea + 3.0);
            }
        }
    }

    (height, lava_surface_y, in_crater, in_lava_lake)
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
    sample_macro_column_with_biome_rules(
        wx,
        wz,
        seed,
        sea_level,
        min_y,
        max_y,
        cfg,
        continental_rules,
        &BTreeMap::new(),
    )
}

pub fn sample_macro_column_with_biome_rules(
    wx: i32,
    wz: i32,
    seed: u64,
    sea_level: i32,
    min_y: i32,
    max_y: i32,
    cfg: &MacroClimateConfig,
    continental_rules: &ContinentalRulesConfig,
    biome_rules: &BTreeMap<u16, BiomeGenerationRule>,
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

    let sea = sea_level as f32;
    let mut height;
    let mut on_land = cont > -0.04;
    let mut best_continent: Option<(&ContinentRule, f32)> = None;
    let mut zone_weights = [0.0_f32; 9];
    let mut has_custom_zones = false;
    let mut manual_river = 0.0_f32;
    let mut c_seed = seed;

    // Special surface / valley / volcanic context tracked across continental & zone evaluation
    let mut volcanic_weight = 0.0_f32;
    let mut volc_lava_y: Option<f32> = None;
    let mut in_sulfur_floor = false;
    let mut in_pale_floor = false;
    let mut in_deep_valley_wall = false;
    let mut deep_sulfur_w = 0.0_f32;
    let mut deep_pale_w = 0.0_f32;
    let mut max_gain_ctx = cfg.base_amplitude.max(40.0);
    let mut interior_plateau_ctx = 1.0_f32;
    let mut best_land_ctx = 1.0_f32;
    let mut valley_dist_pair: Option<(f32, f32)> = None;

    if continental_rules.enabled && !continental_rules.continents.is_empty() {
        let mut best_land = 0.0_f32;
        let mut min_d = f32::INFINITY;
        let mut winner: Option<(&ContinentRule, f32, f32)> = None;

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
            let radial_d = (rx * rx + rz * rz).sqrt();

            let (land_i, dist_metric, w_rx, w_rz) = if let Some(design) = &c.decoded {
                // Custom drawn silhouette: bilinearly sample local mask with organic coastline warp
                let wrx = rx + coast_n1 * rough * 0.09 + coast_n2 * rough * 0.04;
                let wrz = rz + coast_n2 * rough * 0.09 - coast_n1 * rough * 0.04;
                let u = ((wrx + 1.0) * 0.5) * (design.res - 1) as f32;
                let v = ((wrz + 1.0) * 0.5) * (design.res - 1) as f32;
                if u >= 0.0 && u <= (design.res - 1) as f32 && v >= 0.0 && v <= (design.res - 1) as f32 {
                    let x0 = (u.floor() as usize).min(design.res - 2);
                    let z0 = (v.floor() as usize).min(design.res - 2);
                    let tx = u - x0 as f32;
                    let tz = v - z0 as f32;
                    let r = design.res;
                    let m00 = design.mask[z0 * r + x0] as f32 / 255.0;
                    let m10 = design.mask[z0 * r + x0 + 1] as f32 / 255.0;
                    let m01 = design.mask[(z0 + 1) * r + x0] as f32 / 255.0;
                    let m11 = design.mask[(z0 + 1) * r + x0 + 1] as f32 / 255.0;
                    let m = lerp(lerp(m00, m10, tx), lerp(m01, m11, tx), tz);
                    let dm = if m > 0.01 { 0.85 - m * 0.5 } else { 1.05 + radial_d * 0.25 };
                    (m, dm, wrx, wrz)
                } else {
                    (0.0, 1.05 + (radial_d - 0.8).max(0.0), wrx, wrz)
                }
            } else {
                let d = radial_d + base_coast_warp * rough;
                let li = 1.0 - smoothstep(0.28, 1.02, d);
                (li, d, rx, rz)
            };

            if dist_metric < min_d {
                min_d = dist_metric;
            }
            if land_i > best_land {
                best_land = land_i;
                winner = Some((c, w_rx, w_rz));
            }
        }

        if best_land <= 0.01 {
            // Guaranteed open ocean outside the N configured continents
            let shelf = smoothstep(1.0, 1.45, min_d);
            height = sea - 4.0 - shelf * 24.0 + detail * 2.2;
            on_land = false;
        } else {
            let (c, w_rx, w_rz) = winner.unwrap();
            best_continent = Some((c, best_land));
            best_land_ctx = best_land;
            on_land = best_land > 0.14;
            c_seed = seed ^ hash_str_u64(&c.id);

            let max_gain = (c.max_elevation.min((max_y - 4) as f32) - sea).max(16.0);
            max_gain_ctx = max_gain;
            let rolling = (0.5 + detail * 0.5).clamp(0.0, 1.0);
            let interior_plateau = smoothstep(0.10, 0.55, best_land);
            interior_plateau_ctx = interior_plateau;
            let mountain_mask = smoothstep(0.32, 0.85, best_land);
            let inland_hills = interior_plateau * (0.14 * max_gain + rolling * 0.18 * max_gain);
            let peaks = ridges.powf(1.55) * mountain_mask * (max_gain * 0.68);
            let coastal_ramp = smoothstep(0.0, 0.25, best_land) * 6.0 - (1.0 - smoothstep(0.0, 0.18, best_land)) * 6.0;
            let auto_h = sea + coastal_ramp + inland_hills + peaks + detail * 6.0;

            // Sample bilinear 4-corner terrain zone weights and painted river mask
            if let Some(design) = &c.decoded {
                let u = ((w_rx + 1.0) * 0.5 * (design.res - 1) as f32).clamp(0.0, (design.res - 1) as f32);
                let v = ((w_rz + 1.0) * 0.5 * (design.res - 1) as f32).clamp(0.0, (design.res - 1) as f32);
                let x0 = (u.floor() as usize).min(design.res - 2);
                let z0 = (v.floor() as usize).min(design.res - 2);
                let tx = u - x0 as f32;
                let tz = v - z0 as f32;
                let r = design.res;
                let corners = [
                    (design.zones[z0 * r + x0] as usize, (1.0 - tx) * (1.0 - tz)),
                    (design.zones[z0 * r + x0 + 1] as usize, tx * (1.0 - tz)),
                    (design.zones[(z0 + 1) * r + x0] as usize, (1.0 - tx) * tz),
                    (design.zones[(z0 + 1) * r + x0 + 1] as usize, tx * tz),
                ];
                for &(zid, w) in &corners {
                    let clamped_id = if zid < 9 { zid } else { 0 };
                    zone_weights[clamped_id] += w;
                }
                manual_river = bilerp_buf_u8(&design.rivers, r, x0, z0, tx, tz);
                if design.has_painted_valley {
                    let v_ext = bilerp_buf_f32(&design.valley_ext_dist, r, x0, z0, tx, tz);
                    let v_int = bilerp_buf_f32(&design.valley_int_dist, r, x0, z0, tx, tz);
                    valley_dist_pair = Some((v_ext, v_int));
                }
                has_custom_zones = zone_weights[1..].iter().any(|&w| w > 0.01);
            } else {
                zone_weights[0] = 1.0;
            }

            // Climate-driven effective zone weights when zone 0 (Auto) is present
            let mut eff_volc_w = zone_weights[6];
            let mut eff_pale_val_w = 0.0_f32;
            let mut eff_auto_w = zone_weights[0];
            if c.climate == ContinentClimate::Volcanic && eff_auto_w > 0.01 {
                eff_volc_w += eff_auto_w;
                eff_auto_w = 0.0;
            } else if c.climate == ContinentClimate::PaleValleys && eff_auto_w > 0.01 {
                eff_pale_val_w = eff_auto_w;
                eff_auto_w = 0.0;
            }

            let mut blended_h = 0.0_f32;
            let mut total_w = 0.0_f32;

            // 0: Auto
            if eff_auto_w > 0.01 {
                blended_h += auto_h * eff_auto_w;
                total_w += eff_auto_w;
            }
            // PaleValleys climate: high plateaus & ridges incised by deep Pale Garden valleys
            if eff_pale_val_w > 0.01 {
                let vw_x = simplex2(x / 240.0, z / 240.0, c_seed ^ 0x901) * 85.0;
                let vw_z = simplex2(x / 240.0 + 17.3, z / 240.0 - 23.1, c_seed ^ 0x902) * 85.0;
                let valley_rift = fbm_simplex((x + vw_x) / 680.0, (z + vw_z) / 680.0, c_seed ^ 0x919, 3, 2.0, 0.5).abs();
                let in_valley = 1.0 - smoothstep(0.06, 0.28, valley_rift);
                let plateau_wall = sea + coastal_ramp + interior_plateau * (64.0 + ridges * (max_gain * 0.42)) + detail * 5.0;
                let floor_h = sea + 7.5 + detail * 3.0;
                let pv_h = lerp(plateau_wall, floor_h, in_valley * interior_plateau);
                if interior_plateau > 0.30 && in_valley > 0.58 {
                    in_pale_floor = true;
                } else if interior_plateau > 0.30 && in_valley > 0.14 {
                    in_deep_valley_wall = true;
                }
                blended_h += pv_h * eff_pale_val_w;
                total_w += eff_pale_val_w;
            }
            // 1: Plains
            if zone_weights[1] > 0.01 {
                let plains_h = sea + coastal_ramp + interior_plateau * 9.0 + detail * 6.5;
                blended_h += plains_h * zone_weights[1];
                total_w += zone_weights[1];
            }
            // 2: Mountains
            if zone_weights[2] > 0.01 {
                let m_ridges = ridged_fbm(x / 320.0, z / 320.0, c_seed ^ 0x812, 5);
                let mtn_h = sea + coastal_ramp + interior_plateau * (max_gain * 0.25) + m_ridges.powf(1.35) * (max_gain * 0.85) + detail * 7.0;
                blended_h += mtn_h * zone_weights[2];
                total_w += zone_weights[2];
            }
            // 3: Canyons (stepped mesas + wide sloped meandering chasms)
            if zone_weights[3] > 0.01 {
                let plateau_raw = (fbm_simplex(x / 460.0, z / 460.0, c_seed ^ 0x823, 3, 2.0, 0.5) * 0.5 + 0.5).clamp(0.0, 1.0);
                let steps = 4.0_f32;
                let s_scaled = plateau_raw * steps;
                let s_fl = s_scaled.floor();
                let s_f = s_scaled - s_fl;
                let terraced = (s_fl + s_f * s_f * (3.0 - 2.0 * s_f)) / steps;
                let canyon_warp = simplex2(x / 300.0, z / 300.0, c_seed ^ 0x824) * 95.0;
                let chasm_n = fbm_simplex((x + canyon_warp) / 420.0, (z - canyon_warp) / 420.0, c_seed ^ 0x825, 3, 2.0, 0.5).abs();
                let chasm_cut = 1.0 - smoothstep(0.03, 0.24, chasm_n);
                let mesa_h = sea + 36.0 + terraced * (max_gain * 0.42) + detail * 2.5;
                let canyon_floor = sea + 4.0 + detail * 2.5;
                let canyon_h = lerp(mesa_h, canyon_floor, chasm_cut * 0.92);
                let final_canyon = lerp(sea + coastal_ramp, canyon_h, interior_plateau);
                blended_h += final_canyon * zone_weights[3];
                total_w += zone_weights[3];
            }
            // 4: Lençóis Maranhenses
            if zone_weights[4] > 0.01 {
                let ang = 0.56_f32;
                let wx_d = x * ang.cos() - z * ang.sin();
                let wz_d = x * ang.sin() + z * ang.cos();
                let dune_warp = simplex2(wx_d / 160.0, wz_d / 160.0, c_seed ^ 0x831) * 1.45
                    + simplex2(wx_d / 55.0, wz_d / 55.0, c_seed ^ 0x832) * 0.42;
                let cross = simplex2(wx_d / 280.0 + 9.2, wz_d / 140.0 - 4.5, c_seed ^ 0x833) * 0.5 + 0.5;
                let wave = ((wx_d / 26.0 + dune_warp).sin() * 0.5 + 0.5).powf(1.3);
                let dune_raw = sea - 2.6 + wave * (14.5 + cross * 5.0);
                let lencois_h = lerp(sea + coastal_ramp * 0.4, dune_raw, smoothstep(0.05, 0.35, best_land));
                blended_h += lencois_h * zone_weights[4];
                total_w += zone_weights[4];
            }
            // 5: Hills
            if zone_weights[5] > 0.01 {
                let hill_n = fbm_simplex(x / 240.0, z / 240.0, c_seed ^ 0x841, 4, 2.0, 0.48);
                let hills_h = sea + coastal_ramp + interior_plateau * (22.0 + hill_n * 24.0) + detail * 6.0;
                blended_h += hills_h * zone_weights[5];
                total_w += zone_weights[5];
            }
            // 6: Volcanic (giant volcano cones with lava craters + large lava lakes)
            if eff_volc_w > 0.01 {
                let (mut volc_h, mut lava_y, in_crater, in_lake) = eval_volcanic_column(
                    x,
                    z,
                    sea,
                    max_gain,
                    interior_plateau,
                    coastal_ramp,
                    c_seed,
                    detail,
                );
                // When entire continent is Volcanic climate (auto), embed occasional deep Sulfur Valley basins
                if c.climate == ContinentClimate::Volcanic && zone_weights[6] < 0.1 && !in_crater && !in_lake && interior_plateau > 0.4 {
                    let sulf_rift = fbm_simplex(x / 720.0, z / 720.0, c_seed ^ 0x944, 3, 2.0, 0.5);
                    if sulf_rift < -0.32 {
                        let s_t = smoothstep(-0.32, -0.48, sulf_rift);
                        volc_h = lerp(volc_h, sea + 8.5 + detail * 2.5, s_t);
                        if s_t > 0.55 {
                            in_sulfur_floor = true;
                            lava_y = None;
                        }
                    }
                }
                volcanic_weight = eff_volc_w;
                if eff_volc_w > 0.55 {
                    volc_lava_y = lava_y;
                }
                blended_h += volc_h * eff_volc_w;
                total_w += eff_volc_w;
            }
            // 7: Sulfur Basin (deep walled valley bottom)
            if zone_weights[7] > 0.01 {
                let floor_h = sea + 7.5 + detail * 3.0;
                deep_sulfur_w = zone_weights[7];
                blended_h += floor_h * zone_weights[7];
                total_w += zone_weights[7];
            }
            // 8: Pale Garden (deep walled valley bottom)
            if zone_weights[8] > 0.01 {
                let floor_h = sea + 8.5 + detail * 3.5;
                deep_pale_w = zone_weights[8];
                blended_h += floor_h * zone_weights[8];
                total_w += zone_weights[8];
            }

            height = if total_w > 0.0 { blended_h / total_w } else { auto_h };

            // Sculpt wide natural mountain belt + smooth inner valley slopes for painted Sulfur (7) & Pale Garden (8)
            if let Some((v_ext, v_int)) = valley_dist_pair {
                if on_land {
                    let mountain_h = (sea + 64.0 + max_gain * 0.36 + ridges * 30.0 + detail * 6.0)
                        .min(c.max_elevation - 6.0);
                    let outer_rise = smoothstep(8.5, 1.2, v_ext) * interior_plateau;
                    if v_int <= 0.05 && outer_rise > 0.01 {
                        height = lerp(height, height.max(mountain_h), outer_rise);
                    }
                    if v_int > 0.0 {
                        let slope_t = smoothstep(0.0, 1.45, v_int);
                        let is_sulfur = deep_sulfur_w >= deep_pale_w;
                        let floor_h = if is_sulfur {
                            sea + 7.5 + detail * 2.5
                        } else {
                            sea + 8.5 + detail * 3.0
                        };
                        let rim_h = height.max(mountain_h);
                        height = lerp(rim_h, floor_h, slope_t);

                        // Also frame with coastal ridge if the entire continent is painted Zone 7/8
                        let zv = (deep_sulfur_w + deep_pale_w).clamp(0.0, 1.0);
                        if v_ext < 0.01 && zv > 0.55 && best_land < 0.68 {
                            let outer_cont_wall = smoothstep(0.14, 0.36, best_land)
                                * (1.0 - smoothstep(0.42, 0.68, best_land))
                                * zv;
                            height = lerp(height, rim_h, outer_cont_wall);
                        }

                        if v_int >= 0.95 {
                            if is_sulfur {
                                in_sulfur_floor = true;
                            } else {
                                in_pale_floor = true;
                            }
                        } else if v_int > 0.08 {
                            in_deep_valley_wall = true;
                        }
                    }
                }
            }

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

    // Procedural deep rift valleys inside tall highlands (when not already inside a custom zone/volcano/lencois)
    if on_land
        && !in_sulfur_floor
        && !in_pale_floor
        && !in_deep_valley_wall
        && volcanic_weight < 0.35
        && zone_weights[3] < 0.35
        && zone_weights[4] < 0.35
        && volc_lava_y.is_none()
        && interior_plateau_ctx > 0.45
        && best_land_ctx > 0.35
        && height > sea + 44.0
    {
        let r_warp = simplex2(x / 320.0, z / 320.0, c_seed ^ 0x918) * 110.0;
        let rift = fbm_simplex((x + r_warp) / 1080.0, (z - r_warp) / 1080.0, c_seed ^ 0x919, 3, 2.0, 0.5).abs();
        if rift < 0.12 {
            let cut = 1.0 - smoothstep(0.03, 0.12, rift);
            let floor_h = sea + 9.0 + detail * 2.8;
            height = lerp(height, floor_h, cut);
            if rift < 0.048 {
                let valley_pick = simplex2(x / 1800.0, z / 1800.0, seed ^ 0x921);
                if valley_pick > 0.25 {
                    in_sulfur_floor = true;
                } else {
                    in_pale_floor = true;
                }
            } else {
                in_deep_valley_wall = true;
            }
        }
    }

    // Determine effective per-continent & per-biome river settings
    let (rivers_enabled, mut r_density, mut r_width, mut r_depth, r_seed) = if let Some((c, _)) = best_continent {
        (
            c.rivers_enabled,
            c.river_density.clamp(0.0, 2.0),
            c.river_width.clamp(0.3, 3.0),
            c.river_depth.clamp(2.0, 24.0),
            seed ^ hash_str_u64(&c.id),
        )
    } else {
        (true, 1.0, 1.0, 5.0, seed)
    };

    // Approximate local climate before rivers (needed for desert vs tropical river behavior)
    let lat_temp_pre = (1.0 - (z.abs() / 25000.0).clamp(0.0, 1.0)) * 0.7 - 0.15;
    let climate_temp = fbm_simplex(
        x / cfg.temperature_scale.max(300.0),
        z / cfg.temperature_scale.max(300.0),
        seed ^ 0x505,
        4,
        2.0,
        0.5,
    ) * 0.85;
    let raw_moist = fbm_simplex(
        x / cfg.moisture_scale.max(300.0),
        z / cfg.moisture_scale.max(300.0),
        seed ^ 0x606,
        4,
        2.0,
        0.5,
    );
    let pre_moist = (0.5 + raw_moist * 0.55 + cfg.moisture_bias).clamp(0.0, 1.0);
    let pre_temp = (0.65 + lat_temp_pre + climate_temp + cfg.temperature_bias).clamp(-0.6, 2.0);

    let is_volcanic_dom = volcanic_weight > 0.45
        || best_continent.is_some_and(|(c, _)| c.climate == ContinentClimate::Volcanic && !has_custom_zones);
    let is_canyon_dom = zone_weights[3] > 0.45
        || best_continent.is_some_and(|(c, _)| c.climate == ContinentClimate::Badlands && !has_custom_zones);
    let is_lencois_dom = zone_weights[4] >= 0.35;

    let formation_lapse = ((height - sea).max(0.0) / 180.0) * 0.75;
    let mut formation_temperature = (pre_temp - formation_lapse).clamp(-0.6, 2.0);
    let mut formation_moisture = pre_moist;
    if let Some((c, land_w)) = best_continent {
        let climate_blend = smoothstep(0.08, 0.55, land_w);
        if climate_blend > 0.0 {
            let target_climate = match c.climate {
                ContinentClimate::Auto => None,
                ContinentClimate::Temperate => Some((0.62 - formation_lapse * 0.65, 0.55)),
                ContinentClimate::Frozen => Some((-0.25 - formation_lapse * 0.4, 0.55)),
                ContinentClimate::Desert => Some((1.45 - formation_lapse * 0.5, 0.15)),
                ContinentClimate::Tropical => Some((1.25 - formation_lapse * 0.5, 0.88)),
                ContinentClimate::Badlands => Some((1.35 - formation_lapse * 0.4, 0.22)),
                ContinentClimate::CherryHighlands => {
                    Some((0.55 - formation_lapse * 0.35, 0.66))
                }
                ContinentClimate::Volcanic => Some((1.55 - formation_lapse * 0.25, 0.18)),
                ContinentClimate::PaleValleys => Some((0.46 - formation_lapse * 0.4, 0.72)),
            };
            if let Some((target_temp, target_moisture)) = target_climate {
                formation_temperature = lerp(
                    formation_temperature,
                    target_temp + climate_temp * 0.22,
                    climate_blend,
                )
                .clamp(-0.6, 2.0);
                formation_moisture = lerp(
                    formation_moisture,
                    target_moisture + raw_moist * 0.15,
                    climate_blend,
                )
                .clamp(0.0, 1.0);
            }
        }
    }

    let formation_biome = if in_sulfur_floor {
        BiomeId::SulfurBasin
    } else if in_pale_floor {
        BiomeId::PaleGarden
    } else if in_deep_valley_wall {
        BiomeId::StonyPeaks
    } else if is_volcanic_dom && height >= sea + 0.5 {
        BiomeId::VolcanicPeaks
    } else if is_canyon_dom {
        BiomeId::Badlands
    } else if is_lencois_dom {
        BiomeId::Desert
    } else {
        classify_column(
            height,
            sea,
            formation_temperature,
            formation_moisture,
            false,
            detail,
        )
        .0
    };
    let biome_rule = biome_rules.get(&(formation_biome as u16));
    let mut river_intensity = 1.0_f32;
    if let Some(rule) = biome_rule {
        let noise_scale = rule.noise_scale.clamp(64.0, 20_000.0);
        if rule.noise_intensity > 0.0 {
            let biome_seed = seed
                ^ (formation_biome as u64).wrapping_mul(0x9e3779b97f4a7c15)
                ^ 0xB10;
            let biome_noise =
                fbm_simplex(x / noise_scale, z / noise_scale, biome_seed, 4, 2.0, 0.5);
            height += biome_noise * rule.noise_intensity.clamp(0.0, 64.0);
        }
        r_density = (r_density * rule.river_frequency.clamp(0.0, 4.0)).clamp(0.0, 4.0);
        r_width = (r_width * rule.river_width.clamp(0.0, 4.0)).clamp(0.0, 8.0);
        r_depth = (r_depth * rule.river_depth.clamp(0.0, 4.0)).clamp(2.0, 24.0);
        river_intensity = rule.river_intensity.clamp(0.0, 4.0);
    }

    let (biome_w_mult, max_carve_alt, depth_mult) = if is_lencois_dom {
        (0.0_f32, 40.0_f32, 1.0_f32)
    } else if is_volcanic_dom {
        (1.85, 110.0, 1.1)
    } else if is_canyon_dom {
        (1.15, 110.0, 1.5)
    } else if in_sulfur_floor || in_pale_floor {
        (1.10, 45.0, 1.0)
    } else if pre_moist > 0.72 && pre_temp > 0.6 {
        (1.55, 58.0, 1.05)
    } else if pre_temp > 0.95 && pre_moist < 0.32 {
        (0.58, 45.0, 0.9)
    } else {
        (1.0, 68.0, 1.0)
    };

    let mut proc_river = 0.0_f32;
    if on_land && rivers_enabled && r_density > 0.01 && biome_w_mult > 0.01 {
        let scale1 = (1550.0 / (0.55 + r_density * 0.45)).max(520.0);
        let rv1 = fbm_simplex(
            (x + warp_x * 0.75) / scale1,
            (z + warp_z * 0.75) / scale1,
            r_seed ^ 0x404,
            3,
            2.0,
            0.5,
        )
        .abs();
        let half_band = 0.036 * r_width * biome_w_mult;
        let f1 = (1.0 - (rv1 / half_band.max(0.008)).min(1.0)).powf(1.85);
        proc_river = proc_river.max(f1);

        if r_density > 0.65 {
            let scale2 = scale1 * 0.62;
            let rv2 = fbm_simplex(
                (x - warp_z * 0.6) / scale2,
                (z + warp_x * 0.6) / scale2,
                r_seed ^ 0x409,
                3,
                2.0,
                0.5,
            )
            .abs();
            let f2 = (1.0 - (rv2 / (half_band * 0.72).max(0.006)).min(1.0)).powf(2.0);
            proc_river = proc_river.max(f2 * 0.92);
        }
    }

    let river_factor = (proc_river.max(manual_river) * river_intensity).clamp(0.0, 1.0);
    let mut is_lava_river = false;

    if on_land && river_factor > 0.01 && height < sea + max_carve_alt && !in_deep_valley_wall {
        if is_volcanic_dom {
            // Wide rivers of molten magma carving across volcanic lowlands & volcano flanks
            let target_bed = if height > sea + 22.0 {
                (height - r_depth * depth_mult).max(sea + 1.5)
            } else {
                sea - 1.5
            };
            let carve_blend = river_factor * (1.0 - ((height - sea) / max_carve_alt).clamp(0.0, 0.65));
            height = lerp(height, target_bed, carve_blend * 0.90);
            if river_factor > 0.40 {
                is_lava_river = true;
                let lava_top = (height + 3.2).max(sea + 3.0);
                volc_lava_y = Some(volc_lava_y.map_or(lava_top, |v| v.max(lava_top)));
            }
        } else if !is_lencois_dom || manual_river > 0.15 {
            let river_target = sea - (r_depth * depth_mult).clamp(2.5, 18.0);
            let carve_blend = river_factor * (1.0 - ((height - sea) / max_carve_alt).clamp(0.0, 1.0));
            height = lerp(height, river_target, carve_blend * 0.90);
        }
    }

    height = height.clamp((min_y + 4) as f32, (max_y - 4) as f32);

    // Temperature: latitude gradient + large climate noise + altitude lapse rate
    let alt_above_sea = (height - sea).max(0.0);
    let lapse = (alt_above_sea / 180.0) * 0.75;
    let mut temperature = (pre_temp - lapse).clamp(-0.6, 2.0);
    let mut moisture = pre_moist;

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
                ContinentClimate::Volcanic => Some((1.55 - lapse * 0.25, 0.18)),
                ContinentClimate::PaleValleys => Some((0.46 - lapse * 0.4, 0.72)),
            };
            if let Some((ct, cm)) = target_clim {
                temperature = lerp(temperature, ct + climate_temp * 0.22, c_blend).clamp(-0.6, 2.0);
                moisture = lerp(moisture, cm + raw_moist * 0.15, c_blend).clamp(0.0, 1.0);
            }
        }
    }

    let is_water_river =
        on_land && !is_volcanic_dom && (!is_lencois_dom || manual_river > 0.25) && river_factor > 0.46 && height <= sea + 1.5;

    let (mut biome, mut material, mut vegetation) = classify_column(
        height,
        sea,
        temperature,
        moisture,
        is_water_river,
        detail,
    );

    // Biome-specific riverbeds when water river is active
    if is_water_river {
        if temperature >= 0.05 && pre_moist > 0.72 {
            material = MaterialId::Mud;
        } else if is_canyon_dom {
            material = MaterialId::RedSand;
        }
    }

    // Zone-specific surface classification when painted in Continent Studio
    if has_custom_zones {
        let mut dom_id = 0_usize;
        let mut dom_w = 0.0_f32;
        for (zid, &zw) in zone_weights.iter().enumerate() {
            if zw > dom_w {
                dom_w = zw;
                dom_id = zid;
            }
        }
        if dom_w > 0.4 && !is_water_river {
            match dom_id {
                1 => {
                    if height >= sea + 2.0 {
                        biome = if temperature < 0.1 { BiomeId::SnowyTaiga } else { BiomeId::Plains };
                        material = if temperature < 0.1 { MaterialId::SnowBlock } else { MaterialId::GrassBlock };
                        vegetation = vegetation.min(35);
                    }
                }
                2 => {
                    if height > sea + 85.0 {
                        biome = if temperature < 0.2 { BiomeId::FrozenPeaks } else { BiomeId::JaggedPeaks };
                        material = if temperature < 0.2 { MaterialId::SnowBlock } else { MaterialId::Stone };
                        vegetation = 0;
                    }
                }
                3 => {
                    if height >= sea + 1.5 {
                        biome = BiomeId::Badlands;
                        material = if height >= sea + 12.0 { MaterialId::Terracotta } else { MaterialId::RedSand };
                        vegetation = 5;
                    }
                }
                4 => {
                    biome = if height < sea + 0.4 { BiomeId::Beach } else { BiomeId::Desert };
                    material = MaterialId::Sand;
                    vegetation = 0;
                }
                5 => {
                    if height >= sea + 2.0 {
                        biome = if detail > 0.2 { BiomeId::BirchForest } else { BiomeId::Forest };
                        material = MaterialId::GrassBlock;
                        vegetation = vegetation.max(150);
                    }
                }
                _ => {}
            }
        }
    }

    let mut water_level = if height < sea { sea } else { min_y as f32 };

    // Apply Volcanic, Lava River/Lake, Sulfur Basin, and Pale Garden overrides cleanly
    if is_lava_river || volc_lava_y.is_some_and(|ly| ly > height) {
        biome = BiomeId::LavaRiver;
        material = MaterialId::MagmaBlock;
        vegetation = 0;
        if let Some(ly) = volc_lava_y {
            water_level = ly.min((max_y - 2) as f32);
        }
    } else if in_sulfur_floor {
        biome = BiomeId::SulfurBasin;
        vegetation = 0;
        let s_patch = simplex2(x / 36.0, z / 36.0, c_seed ^ 0x951);
        material = if s_patch > 0.22 {
            MaterialId::SulfurCrust
        } else if s_patch > -0.25 {
            MaterialId::YellowTerracotta
        } else {
            MaterialId::Tuff
        };
        // Shallow thermal pools at very bottom depressions of sulfur valleys
        if height < sea + 6.4 && !is_water_river {
            water_level = sea + 6.4;
            material = MaterialId::YellowTerracotta;
        }
    } else if in_pale_floor {
        biome = BiomeId::PaleGarden;
        vegetation = 205;
        material = if detail > -0.28 {
            MaterialId::PaleMossBlock
        } else {
            MaterialId::GrassBlock
        };
    } else if in_deep_valley_wall {
        biome = BiomeId::StonyPeaks;
        material = if detail > 0.0 {
            MaterialId::Tuff
        } else {
            MaterialId::Deepslate
        };
        vegetation = 0;
    } else if is_volcanic_dom && height >= sea + 0.5 {
        biome = BiomeId::VolcanicPeaks;
        vegetation = 0;
        material = if detail > 0.35 {
            MaterialId::Obsidian
        } else if detail > -0.15 {
            MaterialId::Basalt
        } else {
            MaterialId::Blackstone
        };
    }

    let _ = max_gain_ctx;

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
            if moisture > 0.72 {
                (BiomeId::SnowyTaiga, MaterialId::SnowBlock, 130)
            } else {
                (BiomeId::SnowyPlains, MaterialId::SnowBlock, 35)
            }
        } else {
            (BiomeId::SnowyPlains, MaterialId::SnowBlock, 30)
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
        if moisture > 0.76 && variation > 0.42 {
            (BiomeId::OldGrowthBirchForest, MaterialId::Podzol, 205)
        } else if moisture > 0.78 && alt < 14.0 {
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
