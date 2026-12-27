//! Owned endpoint -> sample -> unstructured quote pipeline; see the numeric contract.
use crate::{StoredOrientedTrackCubic, StoredTrackCubic, TrackQuote, TrackQuoteParts, finalize_track_quote_single};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConstructionCurve {
    pub coefficient_bits: [[u32; 4]; 3],
    pub control_bits: [u32; 6],
    pub length_bits: u32,
    pub secondary_derivative_bits: [u32; 3],
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConstructionSample {
    pub classification: u8,
    pub difference_bits: u32,
    pub position_bits: [u32; 3],
    pub yaw_bits: u32,
    pub t_bits: u32,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConstructionSamples {
    pub intervals: usize,
    pub positions: Vec<[u32; 5]>,
    pub surface_bits: Vec<u32>,
    pub samples: Vec<ConstructionSample>,
}

/// Borrowed base-height/water input to this specific construction query.
/// Current-height queries and missing terrain receivers are different contracts.
#[derive(Clone, Copy)]
pub struct ConstructionTerrain<'a> {
    pub dimensions: [u16; 2],
    pub origin_bits: [u32; 2],
    pub spacing_bits: [u32; 2],
    pub scale_bits: u32,
    pub heights: &'a [u8],
    pub water: &'a [u8],
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PreparedTrackConstruction {
    pub curve: ConstructionCurve,
    pub sampling: ConstructionSamples,
    pub quote: TrackQuote,
}
fn numeric(value: f32) -> bool {
    value.is_finite() && (value == 0.0 || value.is_normal()) && value.abs() <= 1_000_000.0
}

/// Pitch-zero prefix only; caller snap/normalization/coincident policy is not supplied here.
pub fn construction_curve_single(start_bits: [u32; 5], end_bits: [u32; 5]) -> Result<ConstructionCurve> {
    let start = start_bits.map(f32::from_bits);
    let end = end_bits.map(f32::from_bits);
    let tau = f32::from_bits(0x40c9_0fdb);
    for point in [start, end] {
        ensure!(point[..3].iter().copied().all(numeric), "Unsafe construction endpoint");
        ensure!(numeric(point[3]) && (0.0..=tau).contains(&point[3]), "Construction heading must already be normalized");
        ensure!(point[4] == 0.0, "Unqualified construction endpoint pitch");
    }
    let delta = [end[0] - start[0], end[1] - start[1], end[2] - start[2]];
    let distance = ((delta[2] * delta[2] + delta[1] * delta[1]) + delta[0] * delta[0]).sqrt();
    ensure!(numeric(distance) && distance > 0.0, "Distinct finite endpoints required");
    let mut turn = (end[3] - start[3]).abs();
    if turn > f32::from_bits(0x4049_0fdb) {
        turn = tau - turn;
    }
    let arm = (turn * f32::from_bits(0x3ea2_f983)) * (distance * f32::from_bits(0x3eaa_aaab)) + distance * 0.25;
    let tangent = |yaw: f32| [(f64::from(yaw).cos() as f32) * arm, (f64::from(yaw).sin() as f32) * arm];
    let a = tangent(start[3]);
    let b = tangent(end[3]);
    let first = [start[0] + a[0], start[1] + a[1], start[2] - 0.0];
    let second = [end[0] - b[0], end[1] - b[1], end[2] + 0.0];
    let coefficients = std::array::from_fn(|axis| {
        let linear = (first[axis] - start[axis]) * 3.0;
        let quadratic = (second[axis] - first[axis]) * 3.0 - linear;
        let cubic = ((end[axis] - start[axis]) - linear) - quadratic;
        [start[axis], linear, quadratic, cubic].map(f32::to_bits)
    });
    let stored = StoredTrackCubic::from_bits(coefficients)?;
    let mut previous = [start[0], start[1]];
    let mut length = 0.0_f32;
    for index in 1..=1000 {
        let position = stored.point_bits((index as f32 / 1000.0).to_bits())?.map(f32::from_bits);
        let x = position[0] - previous[0];
        let y = position[1] - previous[1];
        length += (y * y + x * x).sqrt();
        previous = [position[0], position[1]];
    }
    ensure!(numeric(length), "Unsafe construction curve length");
    let secondary = (f32::from_bits(0x3eaa_aaab) * length) * 3.0;
    Ok(ConstructionCurve {
        coefficient_bits: coefficients,
        control_bits: [first[0], first[1], first[2], second[0], second[1], second[2]].map(f32::to_bits),
        length_bits: length.to_bits(),
        secondary_derivative_bits: [secondary, 0.0, (length - secondary) - 0.0].map(f32::to_bits),
    })
}

impl ConstructionTerrain<'_> {
    fn validate(&self) -> Result<()> {
        let [width, height] = self.dimensions.map(usize::from);
        let cells = width * height;
        ensure!(
            width >= 2 && height >= 2 && ((4..=1024).contains(&cells) || self.dimensions == [601, 601]),
            "Unsupported construction query grid"
        );
        ensure!(self.heights.len() == cells && self.water.len() == cells, "Construction query plane length mismatch");
        ensure!(self.origin_bits.map(f32::from_bits).into_iter().all(numeric), "Unsafe construction query origin");
        ensure!(
            self.spacing_bits.map(f32::from_bits).into_iter().all(|v| numeric(v) && v > 0.0)
                && numeric(f32::from_bits(self.scale_bits))
                && f32::from_bits(self.scale_bits) > 0.0,
            "Unsafe construction query scales"
        );
        Ok(())
    }
    fn ground(&self, point: [u32; 3]) -> Result<(f32, bool)> {
        let [width, height] = self.dimensions.map(i32::from);
        let [sx, sy] = self.spacing_bits.map(f32::from_bits);
        let [ox, oy] = self.origin_bits.map(f32::from_bits);
        let [px, py, pz] = point.map(f32::from_bits);
        ensure!([px, py, pz].into_iter().all(numeric), "Unsafe construction sample point");
        let x = px - ox;
        let y = py - oy;
        if !(0.0..=(width - 1) as f32 * sx).contains(&x) || y < -((height - 1) as f32 * sy) || y > 0.0 {
            return Ok((0.0, false));
        }
        let gx = x / sx;
        let gy = -(y / sy);
        let ix = gx.floor() as i32;
        let iy = gy.floor() as i32;
        let next_y = iy + if (height as f32) < iy as f32 + 1.5 { -1 } else { 1 };
        let grid = if gx - ix as f32 >= gy - iy as f32 {
            [[ix + 1, iy], [ix, iy], [ix + 1, next_y]]
        } else {
            [[ix, iy], [ix + 1, next_y], [ix, next_y]]
        };
        let scale = f32::from_bits(self.scale_bits);
        let mut wet = false;
        let vertices = grid.map(|[i, j]| {
            let cell = (j.clamp(0, height - 1) * width + i.clamp(0, width - 1)) as usize;
            let base = f32::from(self.heights[cell]) * scale;
            let water = (f32::from(self.water[cell]) + f32::from_bits(0x3f73_3333)) * scale;
            let z = base.max(water);
            wet |= base < z;
            [i as f32 * sx, j as f32 * sy, z]
        });
        let [a, b, d] = vertices;
        let u: [f32; 3] = std::array::from_fn(|i| a[i] - b[i]);
        let v: [f32; 3] = std::array::from_fn(|i| b[i] - d[i]);
        let normal = [u[1] * v[2] - v[1] * u[2], v[0] * u[2] - u[0] * v[2], v[1] * u[0] - u[1] * v[0]];
        let magnitude = ((normal[1] * normal[1] + normal[2] * normal[2]) + normal[0] * normal[0]).sqrt();
        ensure!(magnitude.is_finite() && magnitude > f32::from_bits(0x3586_37bd), "Degenerate construction query triangle");
        let inverse = 1.0 / magnitude;
        let normal = normal.map(|n| inverse * n);
        let nx = (d[0] - x) * normal[0];
        let ny = (d[1] - (-y)) * normal[1];
        let nz = (d[2] - pz) * normal[2];
        let denominator = (normal[1] + normal[0]) * 0.0 + normal[2];
        ensure!(denominator.is_finite() && denominator != 0.0, "Invalid construction query denominator");
        let result = pz + ((nx + nz) + ny) / denominator;
        ensure!(numeric(result), "Unsafe construction query result");
        Ok((result, wet))
    }
}

/// Complete direct-polynomial sampling/query/classification profile.
pub fn construction_samples_single(
    terrain: &ConstructionTerrain<'_>,
    curve: &ConstructionCurve,
    threshold_bits: [u32; 2],
    sample_factor_bits: u32,
) -> Result<ConstructionSamples> {
    terrain.validate()?;
    let thresholds = threshold_bits.map(f32::from_bits);
    let factor = f32::from_bits(sample_factor_bits);
    let length = f32::from_bits(curve.length_bits);
    ensure!(
        thresholds.into_iter().all(|v| numeric(v) && v >= 0.0) && numeric(factor) && factor > 0.0 && numeric(length) && length >= 0.0,
        "Unsupported construction sampling parameters"
    );
    let interval_value = ((factor * length) * f32::from_bits(0x3a83_126f)) + 1.0;
    ensure!(interval_value.is_finite() && (1.0..101.0).contains(&interval_value), "Construction sample budget exceeded");
    let intervals = interval_value.trunc() as usize;
    let stored = StoredOrientedTrackCubic::from_bits(curve.coefficient_bits, curve.secondary_derivative_bits)?;
    let mut positions = Vec::with_capacity(intervals + 1);
    let mut surface_bits = Vec::with_capacity(intervals + 1);
    for index in 0..=intervals {
        let frame = stored.sample_bits((index as f32 / intervals as f32).to_bits())?;
        positions.push([frame.position[0], frame.position[1], frame.position[2], frame.yaw, frame.pitch]);
        surface_bits.push(terrain.ground(frame.position)?.0.to_bits());
    }
    let mut samples = Vec::with_capacity(positions.len());
    for (index, position) in positions.iter().enumerate() {
        let xyz = [position[0], position[1], position[2]];
        let (height, wet) = terrain.ground(xyz)?;
        let z = f32::from_bits(position[2]);
        let difference = z - height;
        let mut below = false;
        let mut shallow = true;
        for neighbor in index.saturating_sub(8)..(index + 8).min(positions.len()) {
            let deficit = f32::from_bits(surface_bits[neighbor]) - f32::from_bits(positions[neighbor][2]);
            below |= deficit > 0.0;
            shallow &= deficit <= thresholds[1];
        }
        let classification = if wet {
            1
        } else if below {
            if shallow { 3 } else { 4 }
        } else if z <= height {
            0
        } else if difference < thresholds[0] {
            2
        } else {
            1
        };
        samples.push(ConstructionSample {
            classification,
            difference_bits: difference.abs().to_bits(),
            position_bits: xyz,
            yaw_bits: position[3],
            t_bits: (index as f32 / intervals as f32).to_bits(),
        });
    }
    Ok(ConstructionSamples { intervals, positions, surface_bits, samples })
}

/// Empty patent/structure profile only; this does not infer a Build's eligibility.
pub fn quote_sampled_track_single(length_bits: u32, modifier_bits: u32, samples: &[(u8, u32)]) -> Result<TrackQuote> {
    let length = f32::from_bits(length_bits);
    ensure!(
        length == 0.0 || (length.is_normal() && (2.0_f32.powi(-24)..=65_536.0).contains(&length)),
        "Stored length outside qualified sample price range"
    );
    ensure!(samples.len() <= 128, "Unqualified construction price sample count");
    let mut earth = 0.0_f32;
    for &(kind, delta) in samples {
        let delta = f32::from_bits(delta);
        ensure!(kind <= 4 && numeric(delta) && delta.abs() <= 2000.0, "Unqualified construction price sample");
        let contribution = if kind == 2 || kind == 3 { delta.abs() * f32::from_bits(0x3ba3_d70a) } else { 0.0 };
        earth += contribution;
    }
    let units = ((length * 15.0) * f32::from_bits(0x3b03_126f)) as i32;
    let parts = TrackQuoteParts {
        track: units.checked_mul(1000).ok_or_else(|| anyhow::anyhow!("Track price overflow"))?,
        structures: [0; 2],
        earthworks: (earth.trunc() as i32).checked_mul(1000).ok_or_else(|| anyhow::anyhow!("Earthwork price overflow"))?,
    };
    finalize_track_quote_single(parts, modifier_bits)
}

/// Prepared numeric output, never a world/topology/cash publication.
pub fn prepare_unstructured_construction_single(
    terrain: &ConstructionTerrain<'_>,
    start_bits: [u32; 5],
    end_bits: [u32; 5],
    threshold_bits: [u32; 2],
    sample_factor_bits: u32,
    modifier_bits: u32,
) -> Result<PreparedTrackConstruction> {
    let curve = construction_curve_single(start_bits, end_bits)?;
    let sampling = construction_samples_single(terrain, &curve, threshold_bits, sample_factor_bits)?;
    let prices: Vec<_> = sampling.samples.iter().map(|s| (s.classification, s.difference_bits)).collect();
    let quote = quote_sampled_track_single(curve.length_bits, modifier_bits, &prices)?;
    Ok(PreparedTrackConstruction { curve, sampling, quote })
}
