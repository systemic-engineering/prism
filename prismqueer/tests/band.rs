//! prism-006 ask 3: `Band`, the measurement value type mirror's Resolution
//! rulers wrap. Exact thresholds, a declared scale law, three verdicts.
//! Geometry here; governance (address, approval, record) in mirror.

#![cfg(feature = "lapack")]

use prismqueer::band::{zeros, Band, Fork, Machine, ScaleLaw, Verdict};
use prismqueer::field::Ratio;

fn tenth_power(e: u32) -> Ratio {
    Ratio::of(1, 10u64.pow(e))
}

#[test]
fn an_absolute_band_reads_three_ways() {
    let b = Band::new(tenth_power(12), tenth_power(6), ScaleLaw::Absolute).unwrap();
    assert_eq!(b.read(0.0, 1.0), Verdict::Zero);
    assert_eq!(b.read(1e-9, 1.0), Verdict::DontKnow);
    assert_eq!(b.read(-1e-3, 1.0), Verdict::NonZero, "magnitude, not sign");
    assert_eq!(
        b.read(1e-9, 1e6),
        Verdict::DontKnow,
        "absolute ignores the scale"
    );
}

#[test]
fn a_times_scale_band_scales_with_the_operator_and_its_floor() {
    let b = Band::new(
        tenth_power(12),
        tenth_power(6),
        ScaleLaw::TimesScale {
            floor: Ratio::of(1, 1),
        },
    )
    .unwrap();
    assert_eq!(
        b.read(1e-4, 1000.0),
        Verdict::DontKnow,
        "1e-6 × 1000 = 1e-3 > 1e-4"
    );
    assert_eq!(
        b.read(1e-10, 1000.0),
        Verdict::Zero,
        "1e-12 × 1000 = 1e-9 > 1e-10"
    );
    assert_eq!(
        b.read(1e-10, 0.001),
        Verdict::DontKnow,
        "below the floor the scale is 1"
    );
}

#[test]
fn an_epsilon_scaled_band_is_lapacks_error_rule() {
    // 16 · ε · dim · max(scale, 1), with no don't-know region: settle's rule.
    let b = Band::new(
        Ratio::of(1, 1),
        Ratio::of(1, 1),
        ScaleLaw::EpsilonScaled { k: 16, dim: 6 },
    )
    .unwrap();
    let error = 16.0 * f64::EPSILON * 6.0;
    assert_eq!(b.read(error * 0.5, 1.0), Verdict::Zero);
    assert_eq!(b.read(error * 2.0, 1.0), Verdict::NonZero);

    // Off the fixed point scale = 1, where × and ÷ agree. Every factor is
    // exact (16 · 6 · 8 = 768 times ε), so the bound itself is a reading.
    let at_8 = 768.0 * f64::EPSILON;
    assert_eq!(
        b.read(at_8, 8.0),
        Verdict::Zero,
        "the error grows with scale"
    );
    assert_eq!(b.read(at_8.next_up(), 8.0), Verdict::NonZero);
    assert_eq!(b.read(4.0 * error, 8.0), Verdict::Zero);
    // Below 1 the scale floors at 1: a small operator gets no smaller ruler.
    assert_eq!(b.read(error, 0.25), Verdict::Zero);
    assert_eq!(b.read(error.next_up(), 0.25), Verdict::NonZero);
}

#[test]
fn a_band_with_its_thresholds_crossed_is_refused() {
    assert!(Band::new(tenth_power(6), tenth_power(12), ScaleLaw::Absolute).is_err());
}

#[test]
fn bands_compose_coarsest_within_a_law_and_fork_across_laws() {
    let a = Band::new(tenth_power(12), tenth_power(6), ScaleLaw::Absolute).unwrap();
    let b = Band::new(tenth_power(9), tenth_power(9), ScaleLaw::Absolute).unwrap();
    let c = a.coarsest(&b).expect("same law");
    assert_eq!(b.coarsest(&a), Ok(c.clone()), "coarsest commutes");
    assert_eq!(
        c,
        Band::new(tenth_power(12), tenth_power(6), ScaleLaw::Absolute).unwrap(),
        "(min zero_below, max nonzero_from)"
    );
    let other = Band::new(
        tenth_power(12),
        tenth_power(6),
        ScaleLaw::TimesScale {
            floor: Ratio::of(1, 1),
        },
    )
    .unwrap();
    assert_eq!(
        a.coarsest(&other),
        Err(Fork),
        "different scale laws: a fork, never a silent pick"
    );
}

/// mirror RU11: the commutator band and tension's band disagree at 1e-9,
/// and with different scale laws their composite is a fork.
///
/// Taut counted six zeros. Since `c7de979` the Instrument certifies its
/// kernel with settle's rule, so today there are five, and those two are one.
/// That `certify` actually reads `zeros::instrument` is checked where it
/// runs: `certify_reads_the_declared_instrument_band` in instrument.rs.
#[test]
fn the_zeros_are_distinct_declared_bands() {
    assert_eq!(
        zeros::instrument(6),
        zeros::settle(6),
        "one rule since c7de979"
    );
    let all = [
        zeros::settle(6),
        zeros::commutator(),
        zeros::spectrum(),
        zeros::tension(),
        zeros::coincidence(),
    ];
    for (i, a) in all.iter().enumerate() {
        for b in &all[i + 1..] {
            assert_ne!(a, b, "each zero is its own ruler");
        }
    }
    assert_eq!(zeros::commutator().read(1e-9, 1.0), Verdict::DontKnow);
    assert_eq!(zeros::tension().read(1e-9, 1.0), Verdict::Zero);
    assert_eq!(zeros::commutator().coarsest(&zeros::tension()), Err(Fork));
}

/// The coincidence band is `f64::EPSILON` = 2⁻⁵², absolute: pinned by value,
/// not only as different from the others.
#[test]
fn the_coincidence_band_is_one_epsilon() {
    let b = zeros::coincidence();
    assert_eq!(b.read(f64::EPSILON, 1.0), Verdict::Zero);
    assert_eq!(b.read(f64::EPSILON.next_up(), 1.0), Verdict::NonZero);
    assert_eq!(b.read(f64::EPSILON, 1e6), Verdict::Zero, "absolute");
    assert_eq!(b.read(1e-9, 1.0), Verdict::NonZero);
}

/// A machine reads back its architecture and operating system; here is the
/// build's own.
#[test]
fn a_machine_reads_back_its_arch_and_os() {
    let m = Machine::new("riscv64", "none");
    assert_eq!((m.arch(), m.os()), ("riscv64", "none"));
    let here = Machine::here();
    assert_eq!(
        (here.arch(), here.os()),
        (std::env::consts::ARCH, std::env::consts::OS)
    );
}
