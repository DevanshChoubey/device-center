#![expect(clippy::arithmetic_side_effects, reason = "small test numbers")]

use super::super::profile::{Filter, FilterKind, Profile, ProfileError};
use super::super::response::{linear_millionths, peak, safe_preamp};

fn pk(freq_hz: i64, gain: i64, q: i64) -> Filter {
    Filter {
        kind: FilterKind::Peaking,
        freq: freq_hz * 1000,
        gain,
        q,
    }
}

fn shelf(kind: FilterKind, freq_hz: i64, gain: i64) -> Filter {
    Filter {
        kind,
        freq: freq_hz * 1000,
        gain,
        q: 700,
    }
}

/// Within 0.02 dB: the integer arithmetic and the sampling grid.
fn near(got: i64, expected: i64) {
    assert!((got - expected).abs() <= 20, "{got} is not {expected}");
}

#[test]
fn the_peak_is_the_cookbook_peak() {
    // provenance: the module note; computed values in thousandths of a dB.
    near(peak(&[pk(1000, 6000, 1000)]), 6000);
    near(peak(&[shelf(FilterKind::LowShelf, 105, 5500)]), 5500);
    near(peak(&[shelf(FilterKind::HighShelf, 10_000, 4000)]), 4000);
    near(peak(&[pk(1000, 6000, 1000), pk(1200, 6000, 1000)]), 11_584);
    near(peak(&[pk(1000, -6000, 1000)]), 0);
    let mix = [
        shelf(FilterKind::LowShelf, 105, 6200),
        pk(200, -3100, 900),
        pk(3000, 5000, 2000),
        pk(5500, -4000, 3000),
        shelf(FilterKind::HighShelf, 10_000, 2500),
        pk(60, 3000, 500),
    ];
    near(peak(&mix), 8544);
}

#[test]
fn the_preamp_never_lets_the_total_pass_0_db() {
    let run = |preamp, filters: Vec<Filter>| safe_preamp(&Profile { preamp, filters });
    // The file's preamp is too small for its filters: ours is used, 0.1 dB under the peak.
    near(run(0, vec![pk(1000, 6000, 1000)]).unwrap(), -6100);
    // A positive preamp is never applied.
    assert_eq!(run(20_000, vec![pk(1000, -6000, 1000)]), Ok(0));
    // A lower one is kept.
    assert_eq!(run(-9000, vec![pk(1000, 6000, 1000)]), Ok(-9000));
    let loud = vec![pk(1000, 20_000, 1000); 3];
    assert_eq!(run(0, loud), Err(ProfileError::TooLoud));
}

#[test]
fn the_linear_factor_is_rounded_down() {
    // provenance: 10^(dB/20), computed with Python's math module.
    assert_eq!(linear_millionths(0), 1_000_000);
    assert_eq!(linear_millionths(-6000), 501_187);
    assert_eq!(linear_millionths(-20_000), 100_000);
    assert_eq!(linear_millionths(-40_000), 10_000);
    assert_eq!(linear_millionths(-6400), 478_630);
}
