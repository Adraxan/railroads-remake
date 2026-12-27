use anyhow::{Result, ensure};

/// Reconstruct heights with the measured single-precision terrain filter.
///
/// Inputs are separate row-major byte grids. Atlas channel binding and the
/// original runtime's floating-point mode remain separate verification gates.
/// The caller must supply the vertical scale.
pub fn filter_heights_single(width: usize, height: usize, elevation: &[u8], blend: &[u8], vertical_scale: f32) -> Result<Vec<f32>> {
    ensure!(width >= 3 && height >= 3, "Height filter needs a 3x3 neighborhood");
    let count = width.checked_mul(height);
    ensure!(count == Some(elevation.len()) && elevation.len() == blend.len(), "Height grid dimensions do not match input buffers");
    ensure!(vertical_scale.is_finite() && vertical_scale >= 0.0, "Height scale must be finite and nonnegative");
    let mut result = Vec::with_capacity(elevation.len());
    for y in 0..height {
        for x in 0..width {
            result.push(filter_height_at(width, height, elevation, blend, vertical_scale, x, y));
        }
    }
    Ok(result)
}

/// One sample of [`filter_heights_single`]; the grids must be as checked there.
pub fn filter_height_at(width: usize, height: usize, elevation: &[u8], blend: &[u8], vertical_scale: f32, x: usize, y: usize) -> f32 {
    {
        let center_y = y.clamp(1, height - 2);
        {
            let center_x = x.clamp(1, width - 2);
            let center = center_y * width + center_x;
            let alpha = f32::from(blend[center]) * (1.0 / 255.0);
            let corner = (1.0 - alpha) * 0.1;
            let edge = corner * 1.5;
            let weights = [corner, edge, corner, edge, alpha, edge, corner, edge, corner];
            let mut sum = 0.0;
            for (index, weight) in weights.into_iter().enumerate() {
                let sample_x = center_x - 1 + index % 3;
                let sample_y = center_y - 1 + index / 3;
                sum += f32::from(elevation[sample_y * width + sample_x]) * weight;
            }
            sum * vertical_scale
        }
    }
}
