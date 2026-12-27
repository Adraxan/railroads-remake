use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};

/// Explicit stored market inputs and supplied classification; empty modifiers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GoodsQuoteInput {
    pub market_bits: Option<[u32; 6]>,
    pub global_multiplier_bits: u32,
    pub quantity_bits: u32,
    pub classification: u32,
    pub current_year: u32,
    pub start_year: u32,
}

fn bounded_single(word: u32, low: f32, high: f32) -> Result<f32> {
    let value = f32::from_bits(word);
    ensure!((value == 0.0 || value.is_normal()) && (low..=high).contains(&value), "goods quote field outside qualified profile");
    Ok(value)
}

fn truncate_quote(value: f32) -> Result<i32> {
    ensure!((0.0..2147483648.0_f32).contains(&value), "goods quote integer conversion outside int32 domain");
    Ok(value as i32)
}

/// Explicit nearest PC24 query, not a callback or nonempty modifier model.
pub fn goods_quote_single(input: &GoodsQuoteInput) -> Result<i32> {
    ensure!(input.start_year <= input.current_year && input.current_year <= 10000, "goods quote years outside qualified profile");
    let global = bounded_single(input.global_multiplier_bits, 0.0, 16.0)?;
    let quantity = bounded_single(input.quantity_bits, 0.0, 16.0)?;
    let Some(words) = input.market_bits else {
        return truncate_quote((quantity * global) * f32::from_bits(0x461c4000));
    };
    let a = bounded_single(words[0], 0.0, 1000000.0)?;
    let b = bounded_single(words[1], 0.0, 1000000.0)?;
    let c = bounded_single(words[2], 1.0, 1000000.0)?;
    let low = bounded_single(words[3], 0.0, 10000000.0)?;
    let high = bounded_single(words[4], 0.0, 10000000.0)?;
    ensure!(low <= high, "goods quote price range reversed");
    let multiplier = bounded_single(words[5], 0.0, 16.0)?;
    let ratio = (f32::from_bits(0x3f000000) + ((b - a) / c)).clamp(0.0, 1.0);
    let interpolation = ((high - low) * ratio) + low;
    // Exact integer year subtraction and conversion within the documented bound.
    let years = (input.current_year - input.start_year) as f32;
    let factor = if input.classification <= 1 {
        let f = f32::from_bits(0x41b00000) / (years + f32::from_bits(0x41b00000));
        (f + f).max(f32::from_bits(0x3f19999a))
    } else {
        ((1.0 / (f32::from_bits(0x43160000) / (years + f32::from_bits(0x43160000)))) - f32::from_bits(0x3e800000))
            .clamp(1.0, f32::from_bits(0x3fa00000))
    };
    let scaled = ((((multiplier * global) * factor) * interpolation) * quantity) * f32::from_bits(0x3a83126f);
    let quantum = truncate_quote(scaled)?;
    ensure!(quantum <= i32::MAX / 1000, "goods quote thousand multiplication overflow");
    Ok(quantum * 1000)
}
