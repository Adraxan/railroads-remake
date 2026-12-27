use serde::{Deserialize, Serialize};

/// Supplied integer calendar state; tick scheduling is a separate contract.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct CalendarTickInput {
    pub month: u32,
    pub year: u32,
    pub subtick: u32,
    pub cycle: u32,
    pub hold: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct CalendarTickOutput {
    pub month: u32,
    pub year: u32,
    pub subtick: u32,
    pub cycle: u32,
    pub year_rollover: bool,
    pub cycle_rollover: bool,
}

/// Ticks of a month, unless the scenario says otherwise.
pub const MONTH_TICKS: u32 = 16;

/// Advance exactly one supplied tick, without changing the source state.
pub fn advance_calendar_tick(input: &CalendarTickInput) -> Result<CalendarTickOutput, &'static str> {
    advance_calendar(input, MONTH_TICKS)
}

/// The same with months of `ticks` (of version 1.1); a cycle is two years.
pub fn advance_calendar(input: &CalendarTickInput, ticks: u32) -> Result<CalendarTickOutput, &'static str> {
    if !(1..=12).contains(&input.month) || !(1..=9999).contains(&input.year) || input.subtick >= ticks || input.cycle >= ticks * 24 {
        return Err("Calendar state is outside the qualified tick bounds");
    }
    let mut next = CalendarTickOutput {
        month: input.month,
        year: input.year,
        subtick: input.subtick,
        cycle: input.cycle,
        year_rollover: false,
        cycle_rollover: false,
    };
    if input.hold {
        return Ok(next);
    }
    next.subtick += 1;
    next.cycle += 1;
    if next.subtick == ticks {
        next.subtick = 0;
        next.month += 1;
        if next.month == 13 {
            next.month = 1;
            next.year += 1;
            next.year_rollover = true;
        }
    }
    if next.cycle == ticks * 24 {
        next.cycle = 0;
        next.cycle_rollover = true;
    }
    Ok(next)
}
