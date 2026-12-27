use anyhow::{Result, ensure};

/// Free-end direction only.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TrackPreviewDirectionInput {
    pub first_start_bits: Option<[u32; 4]>,
    pub previous_end_bits: Option<[u32; 3]>,
    pub target_bits: [u32; 3],
    pub follows_previous_preview: bool,
}

fn positive_direction(dx: f32, dy: f32) -> f64 {
    let angle = f64::from(dy).atan2(f64::from(dx));
    if angle < 0.0 { f64::from((angle + f64::from(f32::from_bits(0x40c90fdb))) as f32) } else { angle }
}

pub fn preview_track_direction_single(input: &TrackPreviewDirectionInput) -> Result<u32> {
    ensure!(input.first_start_bits.is_some() == input.previous_end_bits.is_some(), "preview first/last segment presence differs");
    // The qualified empty-list branches explicitly supply these zero words.
    let start = input.first_start_bits.unwrap_or([0; 4]).map(f32::from_bits);
    let previous = input.previous_end_bits.unwrap_or([0; 3]).map(f32::from_bits);
    let target = input.target_bits.map(f32::from_bits);
    ensure!(
        start[..3]
            .iter()
            .chain(&previous)
            .chain(&target)
            .all(|v| { *v == 0.0 || (v.is_normal() && (2.0_f32.powi(-32)..=10_000.0).contains(&v.abs())) }),
        "preview coordinate outside qualified range"
    );
    let yaw = start[3];
    let tau = f32::from_bits(0x40c90fdb);
    ensure!(yaw == 0.0 || (yaw.is_normal() && (2.0_f32.powi(-32)..=tau).contains(&yaw)), "preview start yaw outside qualified range");
    let [mut x, mut y, _] = target;
    if !input.follows_previous_preview {
        let chord = positive_direction(x - start[0], y - start[1]);
        let turn = (chord - f64::from(yaw)) as f32;
        return Ok((yaw + turn * 2.0).to_bits());
    }
    let [dx, dy, dz] = std::array::from_fn(|i| previous[i] - start[i]);
    let distance = ((dz * dz + dy * dy) + dx * dx).sqrt();
    let chord = f64::from(dy).atan2(f64::from(dx));
    let mut angle = ((f64::from(yaw) - chord) as f32).abs();
    if angle > f32::from_bits(0x40490fdb) {
        angle = tau - angle;
    }
    let third_length = distance * f32::from_bits(0x3eaaaaab);
    let turn = angle * f32::from_bits(0x3ea2f983);
    let arm = (turn * third_length + distance * 0.25) * f32::from_bits(0x3fb33333);
    let offset_x = (f64::from(yaw).cos() * f64::from(arm)) as f32 + start[0];
    let offset_y = (f64::from(yaw).sin() * f64::from(arm)) as f32 + start[1];
    x -= offset_x;
    y -= offset_y;
    Ok((positive_direction(x, y) as f32).to_bits())
}

/// Qualified XYZ coefficients; sampling does not convert distance to parameter.
#[derive(Clone, Copy, Debug)]
pub struct StoredTrackCubic {
    coefficients: [[f32; 4]; 3],
}

fn qualified_coefficient(v: f32) -> bool {
    v == 0.0 || (v.is_normal() && (2.0_f32.powi(-32)..=262_144.0).contains(&v.abs()))
}

impl StoredTrackCubic {
    pub fn from_bits(coefficient_bits: [[u32; 4]; 3]) -> Result<Self> {
        let coefficients = coefficient_bits.map(|axis| axis.map(f32::from_bits));
        ensure!(coefficients.iter().flatten().all(|v| qualified_coefficient(*v)), "stored track coefficient outside qualified range");
        Ok(Self { coefficients })
    }

    pub fn point_bits(&self, parameter_bits: u32) -> Result<[u32; 3]> {
        let t = f32::from_bits(parameter_bits);
        ensure!(t == 0.0 || (2.0_f32.powi(-32)..=1.0).contains(&t), "stored track parameter outside qualified range");
        Ok(self.coefficients.map(|[c0, c1, c2, c3]| {
            let a = t * c3 + c2;
            let b = a * t + c1;
            (b * t + c0).to_bits()
        }))
    }
}

/// Explicit curve and secondary angle denominator; does not generate either.
#[derive(Clone, Copy, Debug)]
pub struct StoredOrientedTrackCubic {
    position: StoredTrackCubic,
    secondary_derivative: [f32; 3],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TrackFrameBits {
    pub position: [u32; 3],
    pub yaw: u32,
    pub pitch: u32,
}

fn derivative([linear, quadratic, cubic]: [f32; 3], t: f32) -> f32 {
    let scaled_cubic = (t * cubic) * 3.0;
    let doubled_quadratic = quadratic + quadratic;
    let sum = scaled_cubic + doubled_quadratic;
    sum * t + linear
}

impl StoredOrientedTrackCubic {
    pub fn from_bits(position: [[u32; 4]; 3], secondary_derivative: [u32; 3]) -> Result<Self> {
        let position = StoredTrackCubic::from_bits(position)?;
        let secondary_derivative = secondary_derivative.map(f32::from_bits);
        ensure!(secondary_derivative.iter().all(|v| qualified_coefficient(*v)), "secondary track derivative outside qualified range");
        Ok(Self { position, secondary_derivative })
    }

    pub fn sample_bits(&self, parameter_bits: u32) -> Result<TrackFrameBits> {
        let position = self.position.point_bits(parameter_bits)?;
        let t = f32::from_bits(parameter_bits);
        let [x, y, z] = self.position.coefficients.map(|[_, linear, quadratic, cubic]| derivative([linear, quadratic, cubic], t));
        let secondary = derivative(self.secondary_derivative, t);
        Ok(TrackFrameBits {
            position,
            yaw: (f64::from(y).atan2(f64::from(x)) as f32).to_bits(),
            pitch: (f64::from(z).atan2(f64::from(secondary)) as f32).to_bits(),
        })
    }
}
