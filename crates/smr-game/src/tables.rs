//! Order of the original's tables of cities and industry types. Each is a `stdext::hash_map` by
//! name, which keeps its entries in one list, bucket after bucket and by name inside one; the hash
//! is a CRC-32 and a bucket holds three entries on average. The game goes through
//! that list, so it decides which city or type comes first in every draw and choice.

fn crc(name: &str) -> u32 {
    name.bytes().fold(!0, |c, b| (0..8).fold(c ^ b as u32, |c, _| if c & 1 == 1 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 }))
}

/// `names` as a table lists them that has got them one after another.
pub fn order<'a>(names: &[&'a str]) -> Vec<&'a str> {
    let mut out: Vec<&str> = Vec::new();
    for n in names {
        if !out.iter().any(|o| o.eq_ignore_ascii_case(n)) {
            out.push(n);
        }
    }
    // a bucket more with every third entry; names of buckets not there yet stay with the lower half
    let buckets = 1 + out.len().saturating_sub(1) as u32 / 3;
    let mask = buckets.next_power_of_two().max(2) - 1;
    let bucket = |n: &str| {
        let b = crc(n) & mask;
        if b < buckets { b } else { b - (mask / 2 + 1) }
    };
    out.sort_by_cached_key(|n| (bucket(n), n.to_ascii_lowercase()));
    out
}

#[cfg(test)]
mod tests {
    /// The order in saved games of the original.
    #[test]
    fn cities_as_in_a_saved_game() {
        let xml = "PHOENIX LAS_VEGAS LOS_ANGELES SAN_DIEGO FLAGSTAFF YUMA BLYTHE BULLHEAD_CITY TEHACHAPI ELOY BARSTOW BISHOP";
        let tags: Vec<String> = xml.split(' ').map(|n| format!("TAG_US_SOUTHWEST_NAME_{n}")).collect();
        let got: Vec<&str> = super::order(&tags.iter().map(String::as_str).collect::<Vec<_>>());
        let want = "SAN_DIEGO TEHACHAPI BARSTOW ELOY FLAGSTAFF LOS_ANGELES YUMA BISHOP BLYTHE BULLHEAD_CITY LAS_VEGAS PHOENIX";
        assert!(got.iter().map(|t| &t[22..]).eq(want.split(' ')), "{got:?}");
    }
}
