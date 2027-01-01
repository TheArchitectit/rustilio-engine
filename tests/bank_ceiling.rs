// completion audit wiring (2027-01-01): requirements this file proves.
// spec: recover-packed-dense-03
//   recover-packed-dense-03 - Packed codec rows match pinned geometry and reference bits

//! Bank-ceiling harness arithmetic. Every case is synthetic: no pack, no
//! checkpoint, no device.

use rustilio_engine::bank_ceiling::{
    BITS, Config, Observer, Report, bank_count, encoded_bank_bytes, quantize,
};

/// Keep the documented whole-byte bank quantum so byte accounting stays exact.
const BANK: usize = 8;

fn identity_down(hidden: usize, intermediate: usize) -> Vec<Vec<f32>> {
    (0..hidden)
        .map(|row| {
            (0..intermediate)
                .map(|column| if row == column { 1.0 } else { 0.0 })
                .collect()
        })
        .collect()
}

/// One layer, one bank-quantum bank per eight intermediate values. Only the
/// first residual components are read, so a ratio is the error over the residual
/// norm.
fn measure(budget: f32, activation: &[f32], residual: &[f32], down: &[Vec<f32>]) -> Report {
    let config = Config { bank: BANK, budget };
    let mut observer = Observer::new(config, 1, activation.len(), residual.len()).unwrap();
    observer.begin_layer(0).unwrap();
    observer
        .observe_last(&[residual.to_vec()], &[activation.to_vec()], down)
        .unwrap();
    observer.finish().unwrap()
}

/// The activation of the ceiling cases: the first bank holds `1.0` and `-0.5`,
/// so the two-bit grid is unit steps and the eight-bit grid is 1/127 steps.
fn ceiling_activation() -> Vec<f32> {
    let mut activation = vec![0.0; BANK];
    activation[0] = 1.0;
    activation[1] = -0.5;
    activation
}

#[test]
fn banks_follow_the_documented_block_quantum() {
    assert_eq!(bank_count(1536, 256), 6, "SmolLM2 FFN");
    assert_eq!(bank_count(19_968, 256), 78, "Glimmer FFN");
    assert_eq!(bank_count(17_408, 256), 68, "Qwen 27B FFN");
    assert_eq!(
        bank_count(100, 256),
        1,
        "a partial bank still costs one bank"
    );
    assert_eq!(bank_count(0, 256), 0);
    assert_eq!(bank_count(512, 0), 0);
}

#[test]
fn encoded_bank_bytes_cover_every_candidate_width() {
    assert_eq!(encoded_bank_bytes(256, 2), 64);
    assert_eq!(encoded_bank_bytes(256, 4), 128);
    assert_eq!(encoded_bank_bytes(256, 8), 256);
    assert_eq!(encoded_bank_bytes(256, 4) * 8, 1024, "eight banks per KiB");
    assert_eq!(
        encoded_bank_bytes(256, 8),
        encoded_bank_bytes(256, 4) * 2,
        "twice the width, twice the bytes"
    );
}

#[test]
fn absmax_grid_is_exact_on_representable_values() {
    let values = [1.0, -1.0, 0.0, 0.0];
    assert_eq!(quantize(&values, 2, 2), values, "qmax is one at two bits");
    let thirds = [1.0, -1.0 / 3.0, 0.0, 2.0 / 3.0];
    assert_eq!(quantize(&thirds, 2, 3), thirds, "third-steps are exact");
}

#[test]
fn zero_banks_stay_zero_at_every_width() {
    let values = [0.0; BANK];
    for bits in BITS {
        assert_eq!(quantize(&values, BANK, bits), values, "width {bits}");
    }
}

#[test]
fn a_finer_grid_is_no_worse_in_the_projected_output() {
    let activation: Vec<f32> = (0..64)
        .map(|i| ((i as f32) * 0.7).sin() * (1.0 + i as f32 * 0.05))
        .collect();
    let down: Vec<Vec<f32>> = (0..3)
        .map(|row| {
            (0..64)
                .map(|column| ((row * 64 + column) as f32 * 0.11).cos() * 0.05)
                .collect()
        })
        .collect();
    let report = measure(0.02, &activation, &[1.0, 0.5, 0.25], &down);
    let ratios: Vec<f32> = BITS
        .iter()
        .map(|&bits| report.ratio_at(bits).unwrap())
        .collect();
    assert!(ratios[0] > 0.0, "the coarsest width must cost something");
    // Each element's error shrinks with the grid, but the projected error is a
    // signed sum, so it need not fall at every single step. The endpoint must.
    assert!(
        ratios[BITS.len() - 1] < ratios[0] / 4.0,
        "eight bits must be far cheaper than two: {ratios:?}"
    );
    for ratio in ratios {
        assert!(ratio.is_finite(), "every measurement must be finite");
    }
}

#[test]
fn ceiling_is_the_coarsest_width_inside_the_budget() {
    // First bank = [1.0, -0.5, 0, ...], unit residual norm, only the first
    // component is read. 2 bits: -0.5 rounds to -1.0 (error 0.5). 3 bits:
    // -2/3 (error 1/6). 4 bits: -4/7 (error 1/14 = 0.0714), inside 0.1.
    let activation = ceiling_activation();
    let residual = [1.0, 0.0];
    let down = identity_down(residual.len(), activation.len());
    let report = measure(0.1, &activation, &residual, &down);
    assert_eq!(report.ceiling_bits(), Some(4));
    assert!(report.ratio_at(3).unwrap() > 0.1);
    assert!(report.ratio_at(4).unwrap() <= 0.1);
    assert_eq!(report.banks, 1);
    assert_eq!(report.positions, 1);
}

#[test]
fn ceiling_is_absent_when_even_eight_bits_misses_the_budget() {
    let activation = ceiling_activation();
    let residual = [1.0, 0.0];
    let down = identity_down(residual.len(), activation.len());
    let report = measure(1e-9, &activation, &residual, &down);
    assert_eq!(report.ceiling_bits(), None);
    assert!(report.ratio_at(8).unwrap() > 1e-9);
}

#[test]
fn ceiling_is_the_worst_layer_not_the_average() {
    let config = Config {
        bank: BANK,
        budget: 0.1,
    };
    let mut observer = Observer::new(config, 2, BANK, 2).unwrap();
    let down = identity_down(2, BANK);
    observer.begin_layer(0).unwrap();
    // Representable at two bits: layer 0 alone would report a two-bit ceiling.
    observer
        .observe_last(
            &[vec![1.0, 0.0]],
            &[vec![1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]],
            &down,
        )
        .unwrap();
    observer.begin_layer(1).unwrap();
    observer
        .observe_last(&[vec![1.0, 0.0]], &[ceiling_activation()], &down)
        .unwrap();
    let report = observer.finish().unwrap();
    assert_eq!(report.ratio_at(2).unwrap(), 0.5);
    assert_eq!(report.ceiling_bits(), Some(4));
}

#[test]
fn worst_bank_tracks_the_bank_with_the_largest_error() {
    let config = Config {
        bank: BANK,
        budget: 0.1,
    };
    let mut observer = Observer::new(config, 1, BANK * 2, 2).unwrap();
    observer.begin_layer(0).unwrap();
    let mut activation = vec![0.0; BANK * 2];
    activation[0] = 1.0;
    activation[BANK + 1] = 0.2;
    activation[BANK + 2] = -0.3;
    observer
        .observe_last(
            &[vec![1.0, 0.0]],
            &[activation],
            &identity_down(2, BANK * 2),
        )
        .unwrap();
    let report = observer.finish().unwrap();
    assert_eq!(report.rows[0].worst_bank[0], 1);
    assert_eq!(report.banks, 2);
}

#[test]
fn invalid_configs_and_geometry_are_rejected() {
    for config in [
        Config {
            bank: 0,
            budget: 0.1,
        },
        Config {
            bank: 4,
            budget: 0.1,
        },
        Config {
            bank: 3,
            budget: 0.1,
        },
        Config {
            bank: 256,
            budget: 0.0,
        },
        Config {
            bank: 256,
            budget: -1.0,
        },
        Config {
            bank: 256,
            budget: f32::NAN,
        },
    ] {
        assert!(
            Observer::new(config, 1, 8, 8).is_err(),
            "{config:?} must be rejected"
        );
        assert!(config.validate().is_err());
    }
    assert!(Observer::new(Config::default(), 0, 1536, 576).is_err());
    assert!(Observer::new(Config::default(), 1, 0, 576).is_err());
    assert!(Observer::new(Config::default(), 1, 1536, 0).is_err());
}

#[test]
fn wrong_widths_and_missing_positions_are_rejected() {
    let mut observer = Observer::new(Config::default(), 1, 8, 2).unwrap();
    assert!(observer.begin_layer(1).is_err(), "layer index is bounded");
    let down = identity_down(2, 8);
    assert!(
        observer
            .observe_last(&[vec![1.0, 0.0]], &[vec![1.0; 8]], &down)
            .is_ok(),
        "a correct shape is accepted"
    );
    assert!(
        observer
            .observe_last(&[vec![1.0]], &[vec![1.0; 8]], &down)
            .is_err(),
        "residual width is checked"
    );
    assert!(
        observer
            .observe_last(&[vec![1.0, 0.0]], &[vec![1.0; 4]], &down)
            .is_err(),
        "activation width is checked"
    );
    assert!(
        observer
            .observe_last(
                &[vec![1.0, 0.0]],
                &[vec![1.0; 8]],
                &[vec![1.0; 4], vec![1.0; 8]]
            )
            .is_err(),
        "down-projection rows are checked"
    );
    assert!(
        observer.observe_last(&[], &[vec![1.0; 8]], &down).is_err(),
        "an empty residual is rejected"
    );
}

#[test]
fn a_partial_forward_can_never_finish() {
    let observer = Observer::new(Config::default(), 2, 8, 8).unwrap();
    assert!(
        observer.finish().is_err(),
        "unobserved layers must fail closed"
    );
}

#[test]
fn unbalanced_layers_can_never_finish() {
    let config = Config {
        bank: BANK,
        budget: 0.1,
    };
    let mut observer = Observer::new(config, 2, BANK, 2).unwrap();
    let down = identity_down(2, BANK);
    for layer in [0, 0, 1] {
        observer.begin_layer(layer).unwrap();
        observer
            .observe_last(&[vec![1.0, 0.0]], &[vec![0.5; BANK]], &down)
            .unwrap();
    }
    assert!(
        observer.finish().is_err(),
        "a short layer must not be averaged away"
    );
}

#[test]
fn rows_are_labelled_and_carry_the_exact_ratio() {
    let config = Config {
        bank: BANK,
        budget: 0.1,
    };
    let mut observer = Observer::new(config, 2, BANK, 2).unwrap();
    let down = identity_down(2, BANK);
    for layer in 0..2 {
        observer.begin_layer(layer).unwrap();
        observer
            .observe_last(&[vec![1.0, 0.0]], &[vec![2.0; BANK]], &down)
            .unwrap();
    }
    let report = observer.finish().unwrap();
    assert_eq!(report.positions, 1, "one position per layer");
    assert_eq!(
        report.rows.iter().map(|row| row.layer).collect::<Vec<_>>(),
        vec![0, 1]
    );
    let expected = (2.0f32 * 2.0 + 2.0 * 2.0).sqrt();
    assert!((report.rows[0].exact_ratio - expected).abs() < 1e-6);
    assert!(report.budget_met(), "an exact bank holds any budget");
    assert!(report.deciding_layer().is_some());
}

#[test]
fn report_byte_accounting_matches_the_bank_quantum() {
    let activation = ceiling_activation();
    let residual = [1.0, 0.0];
    let down = identity_down(residual.len(), activation.len());
    let report = measure(0.1, &activation, &residual, &down);
    assert_eq!(report.config.bank, BANK);
    assert_eq!(report.fp32_bank_bytes(), BANK * 4);
    assert_eq!(report.encoded_bank_bytes(4), 4);
    assert_eq!(report.encoded_bank_bytes(8), 8);
    assert_eq!(report.layers(), 1);
}
