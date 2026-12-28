//! A count of the tensors of an artifact: by type, by rank, and by the shape
//! of their names.

use std::collections::BTreeMap;

use crate::artifact::TensorView;

/// The tensor inventory of one artifact.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Inventory {
    /// Every tensor in the container, counted once.
    pub tensors: usize,
    /// The type label and the count of each type, by label.
    pub by_dtype: Vec<(String, usize)>,
    /// The rank and the count of each rank, by rank.
    pub by_rank: Vec<(usize, usize)>,
    /// Each distinct name pattern, by pattern.
    pub patterns: Vec<Pattern>,
}

/// One pattern of tensor names: the name with every run of digits replaced
/// by `N`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pattern {
    pub pattern: String,
    pub count: usize,
    /// The first name, in name order, that has the pattern.
    pub example: String,
    pub example_shape: Vec<u64>,
}

impl Inventory {
    /// Count the tensors of a container. They are counted as given, once
    /// each, whatever order they are in.
    pub fn of(tensors: &[TensorView]) -> Self {
        let mut dtypes: BTreeMap<String, usize> = BTreeMap::new();
        let mut ranks: BTreeMap<usize, usize> = BTreeMap::new();
        let mut patterns: BTreeMap<String, (usize, String, Vec<u64>)> = BTreeMap::new();
        for tensor in tensors {
            *dtypes.entry(tensor.dtype.label().to_string()).or_default() += 1;
            *ranks.entry(tensor.shape.len()).or_default() += 1;
            let entry = patterns
                .entry(pattern_of(&tensor.name))
                .or_insert_with(|| (0, tensor.name.clone(), tensor.shape.clone()));
            entry.0 += 1;
        }
        Self {
            tensors: tensors.len(),
            by_dtype: dtypes.into_iter().collect(),
            by_rank: ranks.into_iter().collect(),
            patterns: patterns
                .into_iter()
                .map(|(pattern, (count, example, example_shape))| Pattern {
                    pattern,
                    count,
                    example,
                    example_shape,
                })
                .collect(),
        }
    }
}

/// The name with every run of digits replaced by `N`.
fn pattern_of(name: &str) -> String {
    let mut pattern = String::with_capacity(name.len());
    let mut in_digits = false;
    for character in name.chars() {
        if character.is_ascii_digit() {
            if !in_digits {
                pattern.push('N');
            }
            in_digits = true;
        } else {
            in_digits = false;
            pattern.push(character);
        }
    }
    pattern
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tensor(name: &str, rank: usize) -> TensorView {
        TensorView {
            name: name.to_string(),
            dtype: crate::artifact::DType::Q6K,
            shape: vec![16; rank],
            offset: 0,
            span: 0,
        }
    }

    #[test]
    fn names_are_counted_by_pattern_type_and_rank() {
        assert_eq!(
            pattern_of("blk.12.attn_norm.weight"),
            "blk.N.attn_norm.weight"
        );
        assert_eq!(pattern_of("token_embd.weight"), "token_embd.weight");
        assert_eq!(pattern_of("a1b22c333"), "aNbNcN");
        let tensors = [
            tensor("blk.1.attn_norm.weight", 1),
            tensor("blk.0.attn_norm.weight", 1),
            tensor("token_embd.weight", 2),
            tensor("blk.10.attn_norm.weight", 1),
        ];
        let inventory = Inventory::of(&tensors);
        assert_eq!(inventory.tensors, 4);
        assert_eq!(inventory.by_dtype, vec![("Q6_K".to_string(), 4)]);
        assert_eq!(inventory.by_rank, vec![(1, 3), (2, 1)]);
        assert_eq!(inventory.patterns.len(), 2);
        let layers = &inventory.patterns[0];
        assert_eq!(layers.pattern, "blk.N.attn_norm.weight");
        assert_eq!(layers.count, 3);
        assert_eq!(layers.example, "blk.1.attn_norm.weight");
        assert_eq!(layers.example_shape, vec![16]);
    }
}
