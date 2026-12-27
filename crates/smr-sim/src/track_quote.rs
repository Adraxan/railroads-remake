use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};

/// Already computed cost components, before the explicit difficulty multiplier.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrackQuoteParts {
    pub track: i32,
    /// Ordered source structure slots; their UI labels are not yet qualified.
    pub structures: [i32; 2],
    pub earthworks: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrackQuote {
    pub parts: TrackQuoteParts,
    pub total: i32,
}

/// Finalize a bounded quote under the documented single-precision contract.
pub fn finalize_track_quote_single(input: TrackQuoteParts, modifier_bits: u32) -> Result<TrackQuote> {
    let modifier = f32::from_bits(modifier_bits);
    ensure!((modifier == 0.0 || modifier.is_normal()) && (0.0..=2.0).contains(&modifier), "unsupported construction cost modifier");
    let raw = [input.track, input.structures[0], input.structures[1], input.earthworks];
    ensure!(raw.iter().all(|&cost| (0..=16_777_215).contains(&cost)), "construction cost outside qualified integer range");
    let rounded = raw.map(|cost| {
        let scaled = (cost as f32 * modifier) as i32;
        ((scaled + 999) / 1000) * 1000
    });
    Ok(TrackQuote {
        parts: TrackQuoteParts { track: rounded[0], structures: [rounded[1], rounded[2]], earthworks: rounded[3] },
        total: rounded.into_iter().sum(),
    })
}
