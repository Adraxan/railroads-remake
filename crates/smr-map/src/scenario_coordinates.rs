use anyhow::{Result, ensure};

fn factor_checked(spacing: f32) -> Result<f32> {
    ensure!(spacing.is_finite() && (1.0..=1024.0).contains(&spacing), "City coordinate spacing outside qualified range");
    Ok(0.8_f32 * spacing)
}

/// Convert fixed XML city coordinates to centered horizontal world coordinates.
/// This single-precision contract does not supply the city's final height.
pub fn city_world_xy_single(start: [i32; 2], spacing: f32) -> Result<[f32; 2]> {
    ensure!(start.iter().all(|v| (-4096..=4096).contains(v)), "City XML coordinate outside qualified range");
    let factor = factor_checked(spacing)?;
    Ok([(start[0] - 150) as f32 * factor, (150 - start[1]) as f32 * factor])
}

/// Convert horizontal world coordinates to fixed XML coordinates using nearest-even rounding.
pub fn city_xml_xy_single(world: [f32; 2], spacing: f32) -> Result<[i32; 2]> {
    ensure!(world.iter().all(|v| v.is_finite()), "Nonfinite city world coordinate");
    let factor = factor_checked(spacing)?;
    let divided = [world[0] / factor, world[1] / factor];
    let grid = [divided[0] + 150.0, 150.0 - divided[1]];
    ensure!(grid.iter().all(|v| v.is_finite() && (-4096.0..=4096.0).contains(v)), "Inverse city coordinate outside qualified range");
    Ok(grid.map(|v| v.round_ties_even() as i32))
}
