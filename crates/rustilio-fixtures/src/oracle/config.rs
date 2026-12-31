//! The architecture numbers of the model, each read from the file's metadata.
//!
//! Every key the model depends on is read by name. A key under the
//! architecture's prefix that this oracle does not handle is refused, so a
//! file that carries a feature the forward pass does not evaluate stops here
//! and names the key, instead of running with that feature ignored.

use std::collections::BTreeMap;

use super::meta::Meta;

const ARCH: &str = "qwen35";

/// The numbers of one layer kind and of the trunk.
#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    pub context_length: usize,
    pub embedding_length: usize,
    pub block_count: usize,
    pub nextn_predict_layers: usize,
    pub feed_forward_length: usize,
    pub head_count: usize,
    pub head_count_kv: usize,
    pub rms_epsilon: f32,
    /// `attention.key_length` and `attention.value_length` when the file
    /// states them.
    pub key_length: Option<usize>,
    pub value_length: Option<usize>,
    /// `rope.dimension_count` when the file states it.
    pub rope_dimension_count: Option<usize>,
    pub rope_dimension_sections: Vec<usize>,
    pub rope_freq_base: f32,
    /// `attention.scale` when the file states a value other than zero.
    pub attention_scale: Option<f32>,
    pub conv_kernel: usize,
    pub inner_size: usize,
    pub state_size: usize,
    pub time_step_rank: usize,
    pub group_count: usize,
    /// Whether each trunk layer is a linear-attention layer.
    pub recurrent: Vec<bool>,
}

impl Config {
    /// Read the configuration from the metadata of the file and check that
    /// its numbers agree with each other.
    pub fn from_metadata(meta: &BTreeMap<String, Meta>) -> Result<Self, String> {
        let architecture = "general.architecture";
        match meta.get(architecture) {
            Some(Meta::Text(name)) if name == ARCH => {}
            _ => return Err(refuse(architecture, "an architecture other than qwen35")),
        }
        let prefix = format!("{ARCH}.");
        for key in meta.keys() {
            if let Some(name) = key.strip_prefix(&prefix)
                && !READ.contains(&name)
                && !inert(name, meta)
            {
                return Err(refuse(key, "this key"));
            }
        }
        let key = |name: &str| format!("{prefix}{name}");
        let head_count = uint(meta, &key("attention.head_count"))?;
        let config = Self {
            context_length: uint(meta, &key("context_length"))?,
            embedding_length: uint(meta, &key("embedding_length"))?,
            block_count: uint(meta, &key("block_count"))?,
            nextn_predict_layers: optional(meta, &key("nextn_predict_layers"), uint)?.unwrap_or(0),
            feed_forward_length: uint(meta, &key("feed_forward_length"))?,
            head_count,
            head_count_kv: optional(meta, &key("attention.head_count_kv"), uint)?
                .unwrap_or(head_count),
            rms_epsilon: float(meta, &key("attention.layer_norm_rms_epsilon"))?,
            key_length: optional(meta, &key("attention.key_length"), uint)?,
            value_length: optional(meta, &key("attention.value_length"), uint)?,
            rope_dimension_count: optional(meta, &key("rope.dimension_count"), uint)?,
            rope_dimension_sections: sections(meta, &key("rope.dimension_sections"))?,
            rope_freq_base: optional(meta, &key("rope.freq_base"), float)?.unwrap_or(10_000.0),
            attention_scale: optional(meta, &key("attention.scale"), float)?
                .filter(|&scale| scale != 0.0),
            conv_kernel: uint(meta, &key("ssm.conv_kernel"))?,
            inner_size: uint(meta, &key("ssm.inner_size"))?,
            state_size: uint(meta, &key("ssm.state_size"))?,
            time_step_rank: uint(meta, &key("ssm.time_step_rank"))?,
            group_count: uint(meta, &key("ssm.group_count"))?,
            recurrent: recurrent_layers(meta, &prefix, uint(meta, &key("block_count"))?)?,
        };
        config.check()?;
        Ok(config)
    }

    /// The number of trunk layers. The blocks the file holds after the trunk
    /// are prediction layers, which the forward pass does not evaluate.
    pub fn trunk_layers(&self) -> usize {
        self.block_count - self.nextn_predict_layers
    }

    /// The dimension of a key head: `attention.key_length`, else the
    /// embedding over the head count.
    pub fn head_dim_k(&self) -> usize {
        self.key_length
            .unwrap_or(self.embedding_length / self.head_count.max(1))
    }

    /// The dimension of a value head.
    pub fn head_dim_v(&self) -> usize {
        self.value_length.unwrap_or(self.head_dim_k())
    }

    /// The number of rotary values in a key or query head.
    pub fn rope_dimensions(&self) -> usize {
        self.rope_dimension_count.unwrap_or(self.head_dim_k())
    }

    /// The width of the key part of the linear-attention projection.
    pub fn key_dim(&self) -> usize {
        self.state_size * self.group_count
    }

    /// The width of the value part, one state size per value head.
    pub fn value_dim(&self) -> usize {
        self.state_size * self.time_step_rank
    }

    /// The width of the convolution input: keys, a key for each value head,
    /// then the values.
    pub fn conv_dim(&self) -> usize {
        self.key_dim() * 2 + self.value_dim()
    }

    /// The scale of a query-key product.
    pub fn attention_scale(&self) -> f32 {
        self.attention_scale
            .unwrap_or_else(|| 1.0 / (self.head_dim_k() as f32).sqrt())
    }

    /// The numbers must agree with each other; each failure names a key.
    fn check(&self) -> Result<(), String> {
        let keys = [
            ("attention.head_count", self.head_count),
            ("attention.head_count_kv", self.head_count_kv),
            ("ssm.group_count", self.group_count),
            ("ssm.state_size", self.state_size),
            ("ssm.time_step_rank", self.time_step_rank),
            ("block_count", self.block_count),
            ("feed_forward_length", self.feed_forward_length),
            ("ssm.conv_kernel", self.conv_kernel),
        ];
        for (name, value) in keys {
            if value == 0 {
                return Err(format!("metadata key {ARCH}.{name}: the value is zero"));
            }
        }
        if self.nextn_predict_layers >= self.block_count {
            return Err(format!(
                "metadata key {ARCH}.nextn_predict_layers: {} prediction layers \
                 over {} blocks",
                self.nextn_predict_layers, self.block_count
            ));
        }
        // The attention heads and the linear-attention heads are independent:
        // each value head shares a key head, which is the one relation.
        for (name, left, right) in [
            ("attention.head_count", self.head_count, self.head_count_kv),
            ("ssm.time_step_rank", self.time_step_rank, self.group_count),
            ("embedding_length", self.embedding_length, self.head_count),
        ] {
            if left % right != 0 {
                return Err(format!(
                    "metadata key {ARCH}.{name}: {left} is not a multiple of {right}"
                ));
            }
        }
        if self.inner_size != self.value_dim() {
            return Err(format!(
                "metadata key {ARCH}.ssm.inner_size: {} differs from ssm.state_size \
                 {} times ssm.time_step_rank {}",
                self.inner_size, self.state_size, self.time_step_rank
            ));
        }
        if self.head_dim_k() != self.head_dim_v() {
            return Err(format!(
                "metadata key {ARCH}.attention.value_length: the value head {} differs \
                 from the key head {}",
                self.head_dim_v(),
                self.head_dim_k()
            ));
        }
        let rotary = self.rope_dimensions();
        if rotary == 0 || !rotary.is_multiple_of(2) || rotary > self.head_dim_k() {
            return Err(format!(
                "metadata key {ARCH}.rope.dimension_count: {rotary} rotary values over \
                 a head of {}",
                self.head_dim_k()
            ));
        }
        Ok(())
    }
}

/// The keys under the architecture prefix this oracle reads. Any other key
/// under that prefix is refused.
const READ: [&str; 21] = [
    "attention.head_count",
    "attention.head_count_kv",
    "attention.key_length",
    "attention.value_length",
    "attention.layer_norm_rms_epsilon",
    "attention.scale",
    "attention.recurrent_layers",
    "full_attention_interval",
    "block_count",
    "context_length",
    "embedding_length",
    "feed_forward_length",
    "nextn_predict_layers",
    "rope.dimension_sections",
    "rope.dimension_count",
    "rope.freq_base",
    "ssm.conv_kernel",
    "ssm.inner_size",
    "ssm.state_size",
    "ssm.time_step_rank",
    "ssm.group_count",
];

fn refuse(key: &str, value: &str) -> String {
    format!("metadata key {key}: the oracle does not support {value}")
}

/// A key under the prefix that changes nothing in the trunk computation:
/// no rope scaling, or a linear one without a factor.
fn inert(name: &str, meta: &BTreeMap<String, Meta>) -> bool {
    name == "rope.scaling.type"
        && matches!(
            meta.get(&format!("{ARCH}.{name}")),
            Some(Meta::Text(kind)) if kind == "none" || kind == "linear"
        )
}

fn optional<T>(
    meta: &BTreeMap<String, Meta>,
    key: &str,
    read: fn(&BTreeMap<String, Meta>, &str) -> Result<T, String>,
) -> Result<Option<T>, String> {
    match meta.contains_key(key) {
        true => read(meta, key).map(Some),
        false => Ok(None),
    }
}

fn uint(meta: &BTreeMap<String, Meta>, key: &str) -> Result<usize, String> {
    match meta.get(key) {
        Some(Meta::Unsigned(value)) => usize::try_from(*value)
            .map_err(|_| format!("metadata key {key}: {value} does not fit a size")),
        Some(other) => Err(format!(
            "metadata key {key}: an unsigned integer was expected, found {other:?}"
        )),
        None => Err(format!("metadata key {key} is absent")),
    }
}

fn float(meta: &BTreeMap<String, Meta>, key: &str) -> Result<f32, String> {
    let number = match meta.get(key) {
        Some(Meta::Float(value)) => Some(*value),
        Some(Meta::Unsigned(value)) => Some(*value as f64),
        Some(other) => {
            return Err(format!(
                "metadata key {key}: a number was expected, found {other:?}"
            ));
        }
        None => None,
    };
    number
        .map(|value| value as f32)
        .ok_or_else(|| format!("metadata key {key} is absent"))
}

/// The four section lengths of the rotary position, from an integer array.
fn sections(meta: &BTreeMap<String, Meta>, key: &str) -> Result<Vec<usize>, String> {
    match meta.get(key) {
        Some(Meta::Ints(values)) if values.len() == 4 => values
            .iter()
            .map(|&value| {
                usize::try_from(value)
                    .map_err(|_| format!("metadata key {key}: {value} is negative"))
            })
            .collect(),
        Some(other) => Err(format!(
            "metadata key {key}: four integers were expected, found {other:?}"
        )),
        None => Err(format!("metadata key {key} is absent")),
    }
}

/// Which trunk layers are linear-attention layers.
fn recurrent_layers(
    meta: &BTreeMap<String, Meta>,
    prefix: &str,
    block_count: usize,
) -> Result<Vec<bool>, String> {
    let key = format!("{prefix}attention.recurrent_layers");
    if let Some(found) = meta.get(&key) {
        let Meta::Ints(flags) = found else {
            return Err(format!(
                "metadata key {key}: an array of integers was expected, found {found:?}"
            ));
        };
        if flags.len() != block_count {
            return Err(format!(
                "metadata key {key}: {block_count} values were expected, found {}",
                flags.len()
            ));
        }
        return flags
            .iter()
            .map(|&flag| match flag {
                0 => Ok(false),
                1 => Ok(true),
                other => Err(format!("metadata key {key}: {other} is not 0 or 1")),
            })
            .collect();
    }
    let key = format!("{prefix}full_attention_interval");
    let interval = match uint(meta, &key) {
        Ok(value) => value,
        Err(failure) if failure.ends_with("is absent") => 4,
        Err(failure) => return Err(failure),
    };
    if interval == 0 {
        return Err(format!("metadata key {key}: the interval is zero"));
    }
    Ok((0..block_count)
        .map(|layer| (layer + 1) % interval != 0)
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn meta(pairs: &[(&str, Meta)]) -> BTreeMap<String, Meta> {
        pairs
            .iter()
            .map(|(key, value)| (key.to_string(), value.clone()))
            .collect()
    }

    fn base() -> BTreeMap<String, Meta> {
        meta(&[
            ("general.architecture", Meta::Text("qwen35".into())),
            ("qwen35.block_count", Meta::Unsigned(2)),
            ("qwen35.context_length", Meta::Unsigned(4096)),
            ("qwen35.embedding_length", Meta::Unsigned(64)),
            ("qwen35.feed_forward_length", Meta::Unsigned(128)),
            ("qwen35.attention.head_count", Meta::Unsigned(4)),
            ("qwen35.attention.layer_norm_rms_epsilon", Meta::Float(1e-6)),
            (
                "qwen35.rope.dimension_sections",
                Meta::Ints(vec![16, 24, 24, 0]),
            ),
            ("qwen35.ssm.conv_kernel", Meta::Unsigned(4)),
            ("qwen35.ssm.inner_size", Meta::Unsigned(16)),
            ("qwen35.ssm.state_size", Meta::Unsigned(8)),
            ("qwen35.ssm.time_step_rank", Meta::Unsigned(2)),
            ("qwen35.ssm.group_count", Meta::Unsigned(2)),
        ])
    }

    #[test]
    fn the_configuration_is_read_by_key() {
        let config = Config::from_metadata(&base()).expect("the keys are read");
        assert_eq!(config.block_count, 2);
        assert_eq!(config.head_count_kv, 4);
        assert_eq!(config.head_dim_k(), 16);
        assert_eq!(config.head_dim_v(), 16);
        assert_eq!(config.rope_dimensions(), 16);
        assert_eq!(config.rope_freq_base, 10_000.0);
        assert_eq!(config.nextn_predict_layers, 0);
        assert_eq!(config.trunk_layers(), 2);
        assert_eq!(config.attention_scale, None);
        assert_eq!(config.attention_scale(), 0.25);
        assert_eq!(config.key_dim(), 16);
        assert_eq!(config.value_dim(), 16);
        assert_eq!(config.conv_dim(), 48);
        // Layers before each fourth are linear-attention layers.
        assert_eq!(config.recurrent, vec![true, true]);

        let mut five = base();
        five.insert("qwen35.block_count".into(), Meta::Unsigned(5));
        let five = Config::from_metadata(&five).expect("the keys are read");
        assert_eq!(five.recurrent, vec![true, true, true, false, true]);

        // The attention heads and the key heads of a linear-attention layer
        // are independent: fewer attention heads than key heads is valid.
        let mut wide = base();
        wide.insert("qwen35.attention.head_count".into(), Meta::Unsigned(8));
        wide.insert("qwen35.ssm.group_count".into(), Meta::Unsigned(16));
        wide.insert("qwen35.ssm.time_step_rank".into(), Meta::Unsigned(32));
        wide.insert("qwen35.ssm.inner_size".into(), Meta::Unsigned(256));
        let wide = Config::from_metadata(&wide).expect("the keys are read");
        assert_eq!(wide.head_dim_k(), 8);
        assert_eq!(wide.key_dim(), 128);
        assert_eq!(wide.conv_dim(), 512);

        let mut stated = base();
        stated.insert("qwen35.attention.key_length".into(), Meta::Unsigned(8));
        stated.insert("qwen35.attention.value_length".into(), Meta::Unsigned(8));
        stated.insert("qwen35.attention.scale".into(), Meta::Float(0.5));
        stated.insert("qwen35.rope.dimension_count".into(), Meta::Unsigned(4));
        stated.insert("qwen35.nextn_predict_layers".into(), Meta::Unsigned(1));
        let stated = Config::from_metadata(&stated).expect("the keys are read");
        assert_eq!(stated.head_dim_k(), 8);
        assert_eq!(stated.rope_dimensions(), 4);
        assert_eq!(stated.attention_scale(), 0.5);
        assert_eq!(stated.nextn_predict_layers, 1);
        assert_eq!(stated.trunk_layers(), 1);
    }

    #[test]
    fn an_unhandled_key_and_a_wrong_value_name_the_key() {
        let mut unknown = base();
        unknown.insert("qwen35.expert_count".into(), Meta::Unsigned(8));
        let failure = Config::from_metadata(&unknown).expect_err("an expert key is refused");
        assert!(failure.contains("qwen35.expert_count"), "{failure}");

        let mut flags = base();
        flags.insert(
            "qwen35.attention.recurrent_layers".into(),
            Meta::Ints(vec![1, 0]),
        );
        assert_eq!(
            Config::from_metadata(&flags)
                .expect("the flags are read")
                .recurrent,
            vec![true, false]
        );
        flags.insert(
            "qwen35.attention.recurrent_layers".into(),
            Meta::Ints(vec![1, 2]),
        );
        let failure = Config::from_metadata(&flags).expect_err("a flag of 2 is refused");
        assert!(failure.contains("recurrent_layers"), "{failure}");

        let mut scaling = base();
        scaling.insert("qwen35.rope.scaling.type".into(), Meta::Text("yarn".into()));
        let failure = Config::from_metadata(&scaling).expect_err("yarn is refused");
        assert!(failure.contains("rope.scaling.type"), "{failure}");
        scaling.insert("qwen35.rope.scaling.type".into(), Meta::Text("none".into()));
        assert!(Config::from_metadata(&scaling).is_ok());

        let mut other = base();
        other.insert("general.architecture".into(), Meta::Text("qwen2".into()));
        assert!(Config::from_metadata(&other).is_err());

        let mut absent = base();
        absent.remove("qwen35.rope.dimension_sections");
        let failure = Config::from_metadata(&absent).expect_err("a missing key is refused");
        assert!(failure.contains("rope.dimension_sections"), "{failure}");

        let mut inner = base();
        inner.insert("qwen35.ssm.inner_size".into(), Meta::Unsigned(24));
        let failure = Config::from_metadata(&inner).expect_err("a wrong width is refused");
        assert!(failure.contains("ssm.inner_size"), "{failure}");

        let mut negative = base();
        negative.insert(
            "qwen35.rope.dimension_sections".into(),
            Meta::Ints(vec![-1, 0, 0, 0]),
        );
        assert!(Config::from_metadata(&negative).is_err());
    }
}
