use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};

/// Stored inputs with an explicitly supplied quote, not a loading or price model.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransportReceiptInput {
    pub source_xyz_bits: [u32; 3],
    pub destination_xyz_bits: [u32; 3],
    pub car_counter: u32,
    pub mode: u32,
    pub base_quote: i32,
    pub station_multiplier_bits: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TransportReceipt {
    pub thousand_step: i32,
    pub receipt: i32,
}

fn shift_exact(value: u128, shift: u32) -> Result<u128> {
    ensure!(shift < 128 && value <= u128::MAX >> shift, "receipt rational shift exceeds adapter bounds");
    Ok(value << shift)
}

/// Round a positive binary rational once, with ties to even.
fn round_ratio_single(numerator: u128, denominator: u128, power: i32) -> Result<f32> {
    ensure!(denominator != 0, "zero receipt rational denominator");
    if numerator == 0 {
        return Ok(0.0);
    }
    let mut ratio_exponent = denominator.leading_zeros() as i32 - numerator.leading_zeros() as i32;
    let below_power = if ratio_exponent >= 0 {
        numerator < shift_exact(denominator, ratio_exponent as u32)?
    } else {
        shift_exact(numerator, (-ratio_exponent) as u32)? < denominator
    };
    if below_power {
        ratio_exponent -= 1;
    }
    let mut exponent = ratio_exponent + power;
    let shift = if exponent < -126 { power + 149 } else { 23 - ratio_exponent };
    let (scaled_numerator, scaled_denominator) = if shift >= 0 {
        (shift_exact(numerator, shift as u32)?, denominator)
    } else {
        (numerator, shift_exact(denominator, (-shift) as u32)?)
    };
    let mut significand = scaled_numerator / scaled_denominator;
    let remainder = scaled_numerator % scaled_denominator;
    let other_half = scaled_denominator - remainder;
    if remainder > other_half || (remainder == other_half && significand & 1 != 0) {
        significand += 1;
    }
    if exponent < -126 {
        ensure!(significand <= 1 << 23, "receipt subnormal rounding range");
        return Ok(f32::from_bits(significand as u32));
    }
    if significand == 1 << 24 {
        significand >>= 1;
        exponent += 1;
    }
    ensure!(exponent <= 127 && ((1 << 23)..(1 << 24)).contains(&significand), "receipt single rounding overflow");
    Ok(f32::from_bits((((exponent + 127) as u32) << 23) | (significand as u32 - (1 << 23))))
}

fn positive_parts(value: f32) -> Result<(u128, i32)> {
    ensure!(value.is_finite() && value >= 0.0, "receipt operand must be finite and nonnegative");
    let word = value.to_bits();
    let fraction = word & 0x7fffff;
    let exponent = (word >> 23) & 0xff;
    Ok(if exponent == 0 { (u128::from(fraction), -149) } else { (u128::from(fraction | (1 << 23)), exponent as i32 - 150) })
}

pub(crate) fn multiply_integer_single(integer: u32, value: f32) -> Result<f32> {
    let (significand, power) = positive_parts(value)?;
    round_ratio_single(u128::from(integer) * significand, 1, power)
}

fn divide_counter_single(distance: f32, counter: u32) -> Result<f32> {
    let (significand, power) = positive_parts(distance)?;
    let effective_counter = if counter >= 0x80000000 { (counter as f32) as u64 } else { u64::from(counter) };
    round_ratio_single(significand, u128::from(effective_counter), power)
}

fn truncate_nonnegative(value: f32) -> Result<i32> {
    ensure!((0.0..2147483648.0_f32).contains(&value), "receipt integer conversion outside int32 domain");
    Ok(value as i32)
}

/// Explicit nearest PC24 receipt arithmetic, with exact integer load operands.
/// This does not select price or callback timing.
pub fn transport_receipt_single(input: &TransportReceiptInput) -> Result<TransportReceipt> {
    ensure!(input.mode <= 1, "receipt mode outside qualified profile");
    ensure!(input.car_counter != 0, "zero stored car counter");
    ensure!((0..=10000000).contains(&input.base_quote), "supplied quote outside qualified receipt profile");
    for word in input.source_xyz_bits.iter().chain(&input.destination_xyz_bits) {
        let coordinate = f32::from_bits(*word);
        ensure!(
            (coordinate == 0.0 || coordinate.is_normal()) && coordinate.abs() <= 65536.0,
            "receipt coordinate outside qualified profile"
        );
    }
    let multiplier = f32::from_bits(input.station_multiplier_bits);
    ensure!(
        (multiplier == 0.0 || multiplier.is_normal()) && (0.0..=16.0).contains(&multiplier),
        "station multiplier outside qualified receipt profile"
    );
    let difference =
        std::array::from_fn::<_, 3, _>(|i| f32::from_bits(input.source_xyz_bits[i]) - f32::from_bits(input.destination_xyz_bits[i]));
    let squares = difference.map(|coordinate| coordinate * coordinate);
    let distance = ((squares[2] + squares[1]) + squares[0]).sqrt();
    // mail counts a tenth further since version 1.1
    let way = if input.mode == 0 { distance * 1.1 } else { distance };
    let rate = divide_counter_single(way, input.car_counter)?;
    const DISTANCE_SCALE: f32 = f32::from_bits(0x3a83126f);
    const RATE_SCALE: f32 = f32::from_bits(0x3dcccccd);
    let factor = if input.mode == 0 {
        // 0.45, before version 1.1 0.4
        (rate * RATE_SCALE) * f32::from_bits(0x3ee66666)
    } else {
        ((distance * DISTANCE_SCALE) + (rate * RATE_SCALE)) * f32::from_bits(0x3e4ccccd)
    };
    let scaled_quote = multiply_integer_single(input.base_quote as u32, factor)? * DISTANCE_SCALE;
    let quantum = truncate_nonnegative(scaled_quote)?;
    ensure!(quantum <= i32::MAX / 1000, "receipt thousand step overflow");
    let thousand_step = quantum * 1000;
    let receipt = truncate_nonnegative(multiply_integer_single(thousand_step as u32, multiplier)?)?;
    Ok(TransportReceipt { thousand_step, receipt })
}
