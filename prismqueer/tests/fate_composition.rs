//! Fate's holonomy, read beside the step: never a verdict.
//!
//! Fate chooses order, never truth (mirror-031 item 7; Seam's
//! `S_FateOrderOnly`): which `maybe` next, which edge to focus, among
//! roll-equivalent continuations. A wrong fate costs time, never a verdict.
//! Standing order 002, rule 3 (no number as a gate): the old
//! `pillar::of_health` turned a bare float, read against the unsigned cuts
//! 0.1 and 10 around `BERRY_PHASE`, into a pass or a fail. It is retired.
//!
//! What stays is a reading: `read_holonomy(delta, ruler)` keeps the
//! per-dimension delta, its magnitude, and the band under the declared
//! `HOLONOMY_RULER` (unsigned, chooser not recorded, rule 1). Where a test
//! here needs a judgement, it makes it itself, under the ruler it names.
//!
//! Gated on `fate`.

#![cfg(feature = "fate")]

use prismqueer::fate::feature::{
    read_holonomy, HolonomyBand, HolonomyRuler, BERRY_PHASE, CREATIVITY, HOLONOMY_RULER, TEMPORAL,
};
use prismqueer::fate::{Fate, ManifoldLoss, FEATURE_DIM};

/// A delta that moved one coupling by `v`: magnitude `|v|`, located at `at`.
fn moved(at: (usize, usize), v: f64) -> ManifoldLoss {
    let mut delta = [[0.0; FEATURE_DIM]; FEATURE_DIM];
    delta[at.0][at.1] = v;
    ManifoldLoss { delta }
}

// ──────────────────────────────────────────────────────────────────
// 1. The reading: located, its magnitude, its band, its ruler.
// ──────────────────────────────────────────────────────────────────

#[test]
/// A step at the Berry phase reads inside the cuts, and the reading says
/// where it moved and under which ruler.
fn a_step_at_the_berry_phase_reads_inside_the_cuts() {
    let r = read_holonomy(moved((CREATIVITY, TEMPORAL), BERRY_PHASE), HOLONOMY_RULER);
    assert_eq!(r.band, HolonomyBand::Healthy);
    assert_eq!(r.magnitude, BERRY_PHASE);
    assert_eq!(r.delta.delta[CREATIVITY][TEMPORAL], BERRY_PHASE);
    assert_eq!(r.ruler, HOLONOMY_RULER);
    assert_eq!(r.ruler.chooser, None);
}

#[test]
/// No movement reads TooShallow: a band, not a partial pass.
fn no_movement_reads_too_shallow() {
    let r = read_holonomy(moved((0, 0), 0.0), HOLONOMY_RULER);
    assert_eq!(r.band, HolonomyBand::TooShallow);
    assert_eq!(r.magnitude, 0.0);
}

#[test]
/// A step of 100× the Berry phase reads OverCutting: a band, not a fail.
fn a_large_step_reads_over_cutting() {
    let r = read_holonomy(moved((0, 0), BERRY_PHASE * 100.0), HOLONOMY_RULER);
    assert_eq!(r.band, HolonomyBand::OverCutting);
}

// ──────────────────────────────────────────────────────────────────
// 2. The cuts, from either side.
// ──────────────────────────────────────────────────────────────────

#[test]
fn bands_on_either_side_of_each_cut() {
    let band = |m: f64| read_holonomy(moved((0, 0), m), HOLONOMY_RULER).band;
    assert_eq!(band(BERRY_PHASE * 0.099), HolonomyBand::TooShallow);
    assert_eq!(band(BERRY_PHASE * 0.11), HolonomyBand::Healthy);
    assert_eq!(band(BERRY_PHASE * 9.9), HolonomyBand::Healthy);
    assert_eq!(band(BERRY_PHASE * 11.0), HolonomyBand::OverCutting);
}

#[test]
/// The band is the ruler's, not the delta's: one delta, two rulers, two
/// bands, and each reading names the ruler it was read under.
fn one_delta_under_two_rulers_reads_two_bands() {
    let wide = HolonomyRuler {
        name: "test.wide",
        over_above: 1000.0,
        ..HOLONOMY_RULER
    };
    let delta = moved((0, 0), BERRY_PHASE * 100.0);
    let a = read_holonomy(delta.clone(), HOLONOMY_RULER);
    let b = read_holonomy(delta, wide);
    assert_eq!(a.band, HolonomyBand::OverCutting);
    assert_eq!(b.band, HolonomyBand::Healthy);
    assert_eq!(a.magnitude, b.magnitude);
    assert_eq!(b.ruler.name, "test.wide");
}

// ──────────────────────────────────────────────────────────────────
// 3. A training run: readings kept per step, judged by the caller.
// ──────────────────────────────────────────────────────────────────

#[test]
/// K steps, K readings, each kept with where it fell. Fate folds nothing
/// into a run verdict. This test's own judgement, made here under
/// `HOLONOMY_RULER` and nowhere in Fate: which steps read OverCutting.
fn a_run_keeps_one_reading_per_step() {
    let losses = [
        BERRY_PHASE,
        BERRY_PHASE * 2.0,
        BERRY_PHASE * 15.0,
        BERRY_PHASE * 1.5,
    ];
    let readings: Vec<_> = losses
        .iter()
        .map(|&m| read_holonomy(moved((0, 0), m), HOLONOMY_RULER))
        .collect();
    assert_eq!(readings.len(), losses.len());
    let over: Vec<usize> = readings
        .iter()
        .enumerate()
        .filter(|(_, r)| r.band == HolonomyBand::OverCutting)
        .map(|(i, _)| i)
        .collect();
    assert_eq!(over, vec![2]);
    assert!(readings.iter().all(|r| r.ruler == HOLONOMY_RULER));
}

#[test]
/// A tick's reading is the reading of its own loss.
fn a_tick_reads_its_own_loss() {
    let out = Fate::untrained().tick(&[1.0; FEATURE_DIM]);
    let again = read_holonomy(out.loss.clone(), HOLONOMY_RULER);
    assert_eq!(out.holonomy_reading.band, again.band);
    assert_eq!(out.holonomy_reading.magnitude, again.magnitude);
    assert_eq!(out.holonomy_reading.ruler, HOLONOMY_RULER);
}

// ──────────────────────────────────────────────────────────────────
// 5. Fate chooses order, never truth (mirror-031 item 7; standing-002
//    rule 3): no Fate surface hands out a verdict.
// ──────────────────────────────────────────────────────────────────

/// Every source file under `src/fate/`, by path, with its text.
fn fate_sources() -> Vec<(std::path::PathBuf, String)> {
    let mut out = Vec::new();
    let mut dirs = vec![std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/fate")];
    while let Some(dir) = dirs.pop() {
        for entry in std::fs::read_dir(&dir).expect("src/fate is readable") {
            let path = entry.expect("a directory entry").path();
            if path.is_dir() {
                dirs.push(path);
            } else if path.extension().is_some_and(|e| e == "rs") {
                let text = std::fs::read_to_string(&path).expect("utf-8 source");
                out.push((path, text));
            }
        }
    }
    out
}

#[test]
/// A source scan: no code in `fate/` names a verdict type or a pass or
/// fail arm, and flux holds no pillar over a Fate type. Comments are
/// skipped: the compile_fail doctests in `fate::feature` name the retired
/// items to pin that they don't resolve.
fn no_fate_surface_returns_a_verdict() {
    let banned = [
        "PropertyVerdict",
        "::Pass",
        "::Fail(",
        "HolonomyHealth",
        "holonomy_health",
    ];
    let sources = fate_sources();
    assert!(sources.len() >= 8, "found {} files", sources.len());
    let mut found = Vec::new();
    let code = |line: &&str| !line.trim_start().starts_with("//");
    for (path, text) in &sources {
        for (n, line) in text.lines().enumerate().filter(|(_, l)| code(l)) {
            for b in banned {
                if line.contains(b) {
                    found.push(format!("{}:{}: {b}", path.display(), n + 1));
                }
            }
        }
    }
    let flux = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/flux.rs"),
    )
    .expect("flux.rs");
    for (n, line) in flux.lines().enumerate().filter(|(_, l)| code(l)) {
        for b in ["of_health", "crate::fate", "HolonomyHealth"] {
            if line.contains(b) {
                found.push(format!("src/flux.rs:{}: {b}", n + 1));
            }
        }
    }
    assert!(
        found.is_empty(),
        "verdicts on Fate's surface:\n{}",
        found.join("\n")
    );
}
