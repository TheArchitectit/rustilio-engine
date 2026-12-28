//! Scalar F32 operators of the oracle, each written from its definition.

use sha2::{Digest, Sha256};

/// The scale of a root-mean-square norm: `1 / sqrt(mean(x^2) + eps)`.
///
/// The sum of squares is accumulated in F64 and the mean is rounded to F32
/// before the square root, as the reference does.
pub fn rms_scale(x: &[f32], eps: f32) -> f32 {
    let sum = x
        .iter()
        .fold(0.0_f64, |sum, &value| sum + f64::from(value * value));
    let mean = (sum / x.len() as f64) as f32;
    1.0 / (mean + eps).sqrt()
}

/// `x * rms_scale(x, eps) * weight`.
pub fn rms_norm(x: &[f32], weight: &[f32], eps: f32) -> Vec<f32> {
    let scale = rms_scale(x, eps);
    x.iter()
        .zip(weight)
        .map(|(&value, &gain)| value * scale * gain)
        .collect()
}

/// An L2 norm of one head: `x * (1 / sqrt(mean(x^2) + eps / n)) * (1 / sqrt(n))`.
pub fn l2_norm(x: &[f32], eps: f32) -> Vec<f32> {
    let scale = rms_scale(x, eps / x.len() as f32);
    let unit = 1.0 / (x.len() as f32).sqrt();
    x.iter().map(|&value| value * scale * unit).collect()
}

pub fn silu(x: f32) -> f32 {
    x / (1.0 + (-x).exp())
}

pub fn sigmoid(x: f32) -> f32 {
    1.0 / (1.0 + (-x).exp())
}

pub fn softplus(x: f32) -> f32 {
    if x > 20.0 { x } else { x.exp().ln_1p() }
}

/// The cosine and sine of every rotary pair of `position`.
///
/// Pair `i` turns by `position * base^(-2i / n_rot)`. The angle grows by
/// one factor of `theta_scale` per pair, multiplied in F32 from the
/// position itself, which is the order the reference uses.
pub fn rope_cache(position: u32, n_rot: usize, freq_base: f32) -> Vec<(f32, f32)> {
    let theta_scale = freq_base.powf(-2.0 / n_rot as f32);
    let pairs = n_rot / 2;
    let mut cache = Vec::with_capacity(pairs);
    let mut theta = position as f32;
    for _ in 0..pairs {
        cache.push((theta.cos(), theta.sin()));
        theta *= theta_scale;
    }
    cache
}

/// Rotate the first `n_rot` values of `x` in place.
///
/// The pairs are `(i, i + n_rot / 2)`, each turned by its own angle:
/// `y0 = x0 * cos - x1 * sin` and `y1 = x0 * sin + x1 * cos`.
pub fn rotate(x: &mut [f32], n_rot: usize, cache: &[(f32, f32)]) {
    let half = n_rot / 2;
    // Only the first `half` pairs are read, whatever the cache's length.
    for (pair, &(cos, sin)) in cache.iter().take(half).enumerate() {
        let x0 = x[pair];
        let x1 = x[pair + half];
        x[pair] = x0 * cos - x1 * sin;
        x[pair + half] = x0 * sin + x1 * cos;
    }
}

/// One gated delta-rule update of a state `S` of `n` by `n` values.
///
/// `state` is stored by column: `state[j * n + i]` is `S[i][j]`. In order:
/// every value decays by `decay`; the row `S[.][j]` is read against `k`;
/// `delta[j] = (v[j] - sum) * beta`; `S[i][j] += k[i] * delta[j]`. The
/// returned vector is `S^T q / sqrt(n)`, one value per column, the state as
/// it is after this step.
pub fn delta_step(
    state: &mut [f32],
    k: &[f32],
    v: &[f32],
    q: &[f32],
    beta: f32,
    decay: f32,
) -> Vec<f32> {
    let n = v.len();
    for value in state.iter_mut() {
        *value *= decay;
    }
    let mut delta = vec![0.0_f32; n];
    for j in 0..n {
        let mut sum = 0.0_f32;
        for i in 0..n {
            sum += state[j * n + i] * k[i];
        }
        delta[j] = (v[j] - sum) * beta;
    }
    for j in 0..n {
        for i in 0..n {
            state[j * n + i] += k[i] * delta[j];
        }
    }
    let scale = 1.0 / (n as f32).sqrt();
    let mut out = vec![0.0_f32; n];
    for j in 0..n {
        let mut sum = 0.0_f32;
        for i in 0..n {
            sum += state[j * n + i] * q[i];
        }
        out[j] = sum * scale;
    }
    out
}

/// The index of the largest value, the lowest one on a tie. `None` for an
/// empty vector or one that holds a value that is not finite.
pub fn largest(values: &[f32]) -> Option<u32> {
    let first = *values.first()?;
    if !first.is_finite() {
        return None;
    }
    let mut best = 0_usize;
    for (index, &value) in values.iter().enumerate().skip(1) {
        if !value.is_finite() {
            return None;
        }
        if value > values[best] {
            best = index;
        }
    }
    Some(best as u32)
}

/// SHA-256 of the values as native little-endian F32 bytes, in token order.
pub fn digest(values: &[f32]) -> [u8; 32] {
    let mut hasher = Sha256::new();
    for value in values {
        hasher.update(value.to_le_bytes());
    }
    let digest = hasher.finalize();
    let mut out = [0_u8; 32];
    out.copy_from_slice(&digest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_norm_divides_by_the_root_mean_square() {
        // x = [3, 4]: mean square 12.5. With eps 3.5 the root is 4.
        let x = [3.0, 4.0];
        assert_eq!(rms_scale(&x, 0.5), 1.0 / 13.0_f32.sqrt());
        assert_eq!(rms_scale(&x, 3.5), 0.25);
        assert_eq!(rms_norm(&x, &[2.0, -1.0], 3.5), vec![1.5, -1.0]);
        // An L2 norm adds eps / n: [2, 0, 0, 0] with eps 12 has mean square
        // 1 + 3 = 4, so scale 0.5, times 1 / sqrt(4) = 0.5.
        assert_eq!(
            l2_norm(&[2.0, 0.0, 0.0, 0.0], 12.0),
            vec![0.5, 0.0, 0.0, 0.0]
        );
    }

    #[test]
    fn the_gates_have_their_definitions() {
        assert_eq!(silu(0.0), 0.0);
        assert_eq!(sigmoid(0.0), 0.5);
        assert!((silu(1.0) - 1.0 / (1.0 + (-1.0_f32).exp())).abs() < 1e-7);
        assert_eq!(softplus(21.0), 21.0);
        assert!((softplus(0.0) - 2.0_f32.ln()).abs() < 1e-7);
    }

    #[test]
    fn a_position_turns_each_pair_by_its_own_angle() {
        // Four rotary values at position 1 with base 100: pairs turn by
        // 1 and by 100^(-1/2) = 0.1.
        let cache = rope_cache(1, 4, 100.0);
        assert_eq!(cache.len(), 2);
        assert!((cache[0].0 - 1.0_f32.cos()).abs() < 1e-6);
        assert!((cache[1].1 - 0.1_f32.sin()).abs() < 1e-6);
        let mut x = vec![0.0; 4];
        x[0] = 1.0;
        rotate(&mut x, 4, &cache);
        assert!((x[0] - 1.0_f32.cos()).abs() < 1e-6);
        assert!((x[2] - 1.0_f32.sin()).abs() < 1e-6);
        assert_eq!(x[1], 0.0);
        assert_eq!(x[3], 0.0);

        // The same angles with a second pair: values 2 and 3 turn by 0.1.
        let (c0, s0) = cache[0];
        let (c1, s1) = cache[1];
        let mut y = vec![3.0, -1.0, 0.5, 2.0];
        rotate(&mut y, 4, &cache);
        assert_eq!(y[0], 3.0 * c0 - 0.5 * s0);
        assert_eq!(y[2], 3.0 * s0 + 0.5 * c0);
        assert_eq!(y[1], -c1 - 2.0 * s1);
        assert_eq!(y[3], -s1 + 2.0 * c1);

        // Position 0 turns nothing.
        let zero = rope_cache(0, 4, 10000.0);
        let mut z = vec![0.0, 2.0, 0.0, 5.0];
        rotate(&mut z, 4, &zero);
        assert_eq!(z, vec![0.0, 2.0, 0.0, 5.0]);
        // Only the first two of six values turn.
        let mut part = vec![1.0, 0.0, 7.0, 7.0, 7.0, 7.0];
        rotate(&mut part, 2, &zero);
        assert_eq!(part, vec![1.0, 0.0, 7.0, 7.0, 7.0, 7.0]);
    }

    #[test]
    fn a_one_element_state_takes_the_delta_rule_in_order() {
        // S = 2, k = 3, v = 10, q = 5, beta 0.5, decay 0.25.
        //   decay:  S = 0.5
        //   read:   0.5 * 3 = 1.5
        //   delta:  (10 - 1.5) * 0.5 = 4.25
        //   write:  S = 0.5 + 3 * 4.25 = 13.25
        //   output: 13.25 * 5 = 66.25
        let mut state = vec![2.0];
        let out = delta_step(&mut state, &[3.0], &[10.0], &[5.0], 0.5, 0.25);
        assert_eq!(state, vec![13.25]);
        assert_eq!(out, vec![66.25]);
        // A second step from the same state, with no decay and beta 1:
        //   read 13.25 * 1 = 13.25; delta = 0 - 13.25; write S = 13.25 - 13.25 = 0.
        let out = delta_step(&mut state, &[1.0], &[0.0], &[1.0], 1.0, 1.0);
        assert_eq!(state, vec![0.0]);
        assert_eq!(out, vec![0.0]);
    }

    #[test]
    fn a_delta_rule_output_is_scaled_by_the_root_of_the_state_size() {
        // A zero state of two values, k = [1, 2], v = [4, 9], q = [1, 0],
        // beta 1, no decay.
        //   read:   0 and 0
        //   delta:  4 and 9
        //   write:  S[i][j] += k[i] * delta[j]: S[0] = [4, 9], S[1] = [8, 18];
        //           by column: [4, 8] then [9, 18]
        //   output: S^T q for q = [1, 0] is row 0 of S, [4, 9]; each value is
        //           divided by sqrt(2)
        let mut state = vec![0.0; 4];
        let out = delta_step(&mut state, &[1.0, 2.0], &[4.0, 9.0], &[1.0, 0.0], 1.0, 1.0);
        assert_eq!(state, vec![4.0, 8.0, 9.0, 18.0]);
        // A product with 1 / sqrt(2) may differ from a division by sqrt(2)
        // in its last bit, so the values are compared with a tolerance.
        let root = 2.0_f32.sqrt();
        near(&out, &[4.0 / root, 9.0 / root]);
        // The same state read with q = [0, 1] is row 1 of S, [8, 18]. With k
        // and v zero nothing is written, whatever the read returns.
        let out = delta_step(&mut state, &[0.0, 0.0], &[0.0, 0.0], &[0.0, 1.0], 1.0, 1.0);
        assert_eq!(state, vec![4.0, 8.0, 9.0, 18.0]);
        near(&out, &[8.0 / root, 18.0 / root]);
    }

    /// Two vectors agree to within `1e-6` per value.
    fn near(found: &[f32], expected: &[f32]) {
        assert_eq!(found.len(), expected.len());
        for (&value, &wanted) in found.iter().zip(expected) {
            assert!((value - wanted).abs() < 1e-6, "{value} against {wanted}");
        }
    }

    #[test]
    fn the_largest_value_is_the_lowest_id_on_a_tie() {
        assert_eq!(largest(&[1.0, 3.0, 3.0]), Some(1));
        assert_eq!(largest(&[3.0, 3.0, 1.0]), Some(0));
        assert_eq!(largest(&[-1.0]), Some(0));
        assert_eq!(largest(&[]), None);
        assert_eq!(largest(&[1.0, f32::NAN]), None);
        assert_eq!(largest(&[f32::INFINITY, 1.0]), None);
        assert_eq!(largest(&[-0.0, 0.0]), Some(0));
    }

    #[test]
    fn a_digest_covers_the_f32_bytes_in_order() {
        let one = digest(&[1.0_f32]);
        let mut hasher = Sha256::new();
        hasher.update(1.0_f32.to_le_bytes());
        assert_eq!(one[..], hasher.finalize()[..]);
        assert_ne!(one, digest(&[1.0, 1.0]));
        assert_ne!(digest(&[1.0, 2.0]), digest(&[2.0, 1.0]));
    }
}
