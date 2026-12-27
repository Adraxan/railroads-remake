use crate::{TrackQuote, quote_sampled_track_single};
use anyhow::Result;

/// Price an explicit length with no patents, structures or earthwork samples.
/// This does not establish those conditions for a constructed or preview track.
pub fn quote_plain_track_single(length_bits: u32, modifier_bits: u32) -> Result<TrackQuote> {
    quote_sampled_track_single(length_bits, modifier_bits, &[])
}
