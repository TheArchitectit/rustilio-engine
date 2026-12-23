//! Fixed first physical-layer composition for native scalar inference.

use std::io::{Read, Seek};

use crate::Result;

use super::attention_precache::NativeScalarPrecacheCore;
use super::attention_tail::NativeScalarAttentionTailCore;
use super::mlp_boundary::NativeScalarMlpCore;
use super::{
    NativeScalarAttentionTailStep, NativeScalarFp16Kv, NativeScalarFp16KvAppend, NativeScalarGqa,
    NativeScalarGqaInputs, NativeScalarLagStage, NativeScalarMlpStep, NativeScalarPrecacheStep,
    NativeTensorReader, invalid,
};

const LAYER: usize = 0;

/// Single fixed native local visit for one caller-owned stream. This is not a
/// scheduler, a full token evaluator or a shared native/GGUF graph.
pub struct NativeScalarFirstLocalVisit<'a, R> {
    reader: &'a mut NativeTensorReader<R>,
    max_positions: u32,
    cache: NativeScalarFp16Kv,
    precache: NativeScalarPrecacheCore,
    gqa: NativeScalarGqa,
    tail: NativeScalarAttentionTailCore,
    mlp: NativeScalarMlpCore,
}

/// Pending first-visit output. All accepted histories and the cache cursor
/// stay unchanged until commit; dropping the draft abandons all four guards.
#[must_use = "dropping the draft abandons the visit"]
pub struct NativeScalarFirstLocalDraft<'a> {
    precache: NativeScalarLagStage<'a, NativeScalarPrecacheStep, 2>,
    cache: NativeScalarFp16KvAppend<'a>,
    tail: NativeScalarLagStage<'a, NativeScalarAttentionTailStep, 1>,
    mlp: NativeScalarLagStage<'a, NativeScalarMlpStep, 1>,
}

/// First-visit residual block and new current hidden vector.
#[derive(Debug)]
pub struct NativeScalarFirstLocalStep {
    pub position: u32,
    pub saved_residual: Vec<f32>,
    pub current: Vec<f32>,
}

impl<R: Read + Seek> NativeTensorReader<R> {
    /// Start a native local stream at position zero. The declared byte budget
    /// covers only the reserved K/V payload, not weights, scratch or overhead.
    pub fn start_native_scalar_first_local_visit(
        &mut self,
        max_positions: u32,
        max_kv_payload_bytes: usize,
    ) -> Result<NativeScalarFirstLocalVisit<'_, R>> {
        if !self
            .index
            .scalar_attention_profile
            .as_ref()
            .is_some_and(|p| p.is_local(LAYER))
        {
            return Err(invalid(
                "native first visit requires the tagged local layer zero",
            ));
        }
        let cache =
            NativeScalarFp16Kv::with_reserved_local_payload(max_positions, max_kv_payload_bytes)?;
        let precache = self.load_native_scalar_precache_core(LAYER, 0)?;
        let gqa = self.load_native_scalar_gqa(LAYER)?;
        let tail = self.load_native_scalar_attention_tail_core(LAYER, 0)?;
        let mlp = self.load_native_scalar_mlp_core(LAYER)?;
        Ok(NativeScalarFirstLocalVisit {
            reader: self,
            max_positions,
            cache,
            precache,
            gqa,
            tail,
            mlp,
        })
    }
}

impl<R: Read + Seek> NativeScalarFirstLocalVisit<'_, R> {
    /// The next not-yet-accepted position.
    pub fn next_position(&self) -> u32 {
        self.cache.next_position()
    }

    /// Prepare one complete layer-zero visit without accepting cache rows or
    /// ShortConv lags. The current hidden vector is supplied by the caller.
    pub fn prepare(&mut self, current: &[f32]) -> Result<NativeScalarFirstLocalDraft<'_>> {
        let position = self.next_position();
        if position >= self.max_positions
            || self.precache.next_position() != position
            || self.tail.next_position() != position
        {
            return Err(invalid(
                "native first local visit cursor exhausted or out of sync",
            ));
        }
        let inputs = self
            .reader
            .native_scalar_attention_depth(LAYER, &[], current)?;
        let precache = self.precache.prepare(self.reader, inputs.as_inputs())?;
        let stage = precache.output();
        let cache = self.cache.prepare_append(&stage.key, &stage.value)?;
        let attention = self.gqa.eval_staged(
            &cache,
            NativeScalarGqaInputs {
                query: &stage.query,
                relative: &stage.relative,
                sink: &stage.sink,
                gate: &stage.gate,
            },
        )?;
        let tail = self
            .tail
            .prepare(self.reader, &attention.attention, current)?;
        let tail_values = tail.output();
        let saved = tail_values
            .saved_residual
            .as_deref()
            .ok_or_else(|| invalid("native first local visit did not save its residual block"))?;
        let mlp_input =
            self.reader
                .native_scalar_mlp_depth(LAYER, &[saved], &tail_values.current)?;
        let mlp = self
            .mlp
            .prepare(self.reader, &mlp_input, &tail_values.current)?;
        Ok(NativeScalarFirstLocalDraft {
            precache,
            cache,
            tail,
            mlp,
        })
    }
}

impl NativeScalarFirstLocalDraft<'_> {
    pub fn position(&self) -> u32 {
        self.cache.position()
    }

    pub fn current(&self) -> &[f32] {
        &self.mlp.output().values
    }

    /// Publish a complete visit. The local cache pages were reserved during
    /// construction and these guards publish already-computed rows and lags.
    pub fn commit(self) -> NativeScalarFirstLocalStep {
        let position = self.cache.commit();
        self.precache.commit();
        let tail = self.tail.commit();
        let mlp = self.mlp.commit();
        NativeScalarFirstLocalStep {
            position,
            saved_residual: tail
                .saved_residual
                .expect("checked layer-zero residual block"),
            current: mlp.values,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;
    use sha2::{Digest, Sha256};
    use std::{collections::BTreeMap, fs, io, path::Path};

    type Range = (u64, usize);
    type Phases = BTreeMap<String, Vec<u32>>;

    struct Ranges {
        size: u64,
        at: u64,
        parts: BTreeMap<u64, Vec<u8>>,
        requested: Vec<Range>,
        fail_once_at: Option<u64>,
    }
    impl Read for Ranges {
        fn read(&mut self, dest: &mut [u8]) -> io::Result<usize> {
            self.requested.push((self.at, dest.len()));
            if self.fail_once_at == Some(self.at) {
                self.fail_once_at = None;
                return Err(io::Error::other(
                    "injected composed visit last expert failure",
                ));
            }
            let data = self
                .parts
                .get(&self.at)
                .filter(|x| x.len() == dest.len())
                .ok_or_else(|| io::Error::other("unplanned composed-visit read"))?;
            dest.copy_from_slice(data);
            self.at += dest.len() as u64;
            Ok(dest.len())
        }
    }
    impl Seek for Ranges {
        fn seek(&mut self, at: io::SeekFrom) -> io::Result<u64> {
            self.at = match at {
                io::SeekFrom::Start(at) if at <= self.size => at,
                io::SeekFrom::End(0) => self.size,
                _ => return Err(io::Error::other("unexpected composed-visit seek")),
            };
            Ok(self.at)
        }
    }

    fn json(path: &Path) -> Value {
        serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
    }
    fn span(row: &Value) -> Range {
        (
            row["at"].as_u64().unwrap(),
            row["bytes"].as_u64().unwrap() as usize,
        )
    }
    fn frames(path: &Path, marker: &str) -> Vec<Phases> {
        let mut rows = Vec::new();
        for line in fs::read_to_string(path).unwrap().lines() {
            let mut fields = line.split('\t');
            let name = fields.next().unwrap();
            if name == marker {
                if rows.len() == 2 {
                    break;
                }
                assert_eq!(fields.next().unwrap().parse::<usize>().unwrap(), rows.len());
                rows.push(Phases::new());
            } else {
                let bits = fields.map(|v| v.parse::<u32>().unwrap()).collect();
                assert!(
                    rows.last_mut()
                        .unwrap()
                        .insert(name.to_owned(), bits)
                        .is_none()
                );
            }
        }
        assert_eq!(rows.len(), 2);
        rows
    }
    fn f32_bits(values: &[f32], expected: &[u32]) {
        assert_eq!(values.len(), expected.len());
        assert!(
            values
                .iter()
                .map(|v| v.to_bits())
                .eq(expected.iter().copied())
        );
    }
    fn u16_bits(values: &[u16], expected: &[u32]) {
        assert_eq!(values.len(), expected.len());
        assert!(
            values
                .iter()
                .map(|&v| u32::from(v))
                .eq(expected.iter().copied())
        );
    }
    fn widened(values: &[u16], expected: &[u32]) {
        assert_eq!(values.len(), expected.len());
        assert!(
            values
                .iter()
                .map(|&v| half::f16::from_bits(v).to_f32().to_bits())
                .eq(expected.iter().copied())
        );
    }
    fn histories<R>(visit: &NativeScalarFirstLocalVisit<'_, R>) -> [Vec<u16>; 4] {
        let [k, v] = visit.precache.history_bf16_bits();
        [
            k.to_vec(),
            v.to_vec(),
            visit.tail.history_bf16_bits().to_vec(),
            visit.mlp.history_bf16_bits().to_vec(),
        ]
    }

    #[test]
    #[ignore = "requires independent tagged composed SQ10 layer-zero fixture"]
    fn first_local_visit_matches_tagged_composition_and_rolls_back_all_drafts() {
        let metadata = std::env::var("INKLING_NATIVE_METADATA").unwrap();
        let root = std::env::var("INKLING_NATIVE_FIRST_LOCAL_VISIT").unwrap();
        let meta = Path::new(&metadata).join("sq10");
        let root = Path::new(&root);
        for (name, digest) in [
            (
                "static-report.json",
                "f6217af57410170c6e7e3928061136d1ebecc348ea1665acc10561c1b7b887ca",
            ),
            (
                "expert-report.json",
                "b7344434334af8d0d3919e26a24494e69b4ce2f305cfd945ffaac9abc7272898",
            ),
            (
                "precache.tsv",
                "0eb746ebcf8cc8097d97de209a073f8efc2331fd978fe745bb131d9c55156c1d",
            ),
            (
                "attention-to-depth.tsv",
                "54376a9a93c1efe8ad4950f032408281c13cb161ccbef635f66cb6e9c38fe812",
            ),
            (
                "final.tsv",
                "1dcff08d50b6b7dc426e2ab424b0874e9239ce8757be38ec3b33b6abd9f60d2c",
            ),
        ] {
            let bytes = fs::read(root.join(name)).unwrap();
            assert_eq!(format!("{:x}", Sha256::digest(bytes)), digest, "{name}");
        }
        let hdr = json(&meta.join("header.json"));
        let reports = json(&root.join("static-report.json"));
        let expert_report = json(&root.join("expert-report.json"));
        assert_eq!(reports["pack"], "sq10");
        assert_eq!(expert_report["pack"], "sq10");
        let fixture = frames(&root.join("attention-to-depth.tsv"), "position");
        let precursor = frames(&root.join("precache.tsv"), "pos");
        let final_frames = frames(&root.join("final.tsv"), "position");
        let offset = |i: usize| hdr["sections"][i]["offset"].as_u64().unwrap();
        let mut src = Ranges {
            size: hdr["size"].as_u64().unwrap(),
            at: 0,
            requested: vec![],
            fail_once_at: None,
            parts: BTreeMap::from([
                (0, fs::read(meta.join("header.bin")).unwrap()),
                (offset(0), fs::read(meta.join("section0.bin")).unwrap()),
                (offset(3), fs::read(meta.join("section3.bin")).unwrap()),
            ]),
        };
        let mut static_map = BTreeMap::new();
        let mut experts = BTreeMap::new();
        for (report, key) in [
            (&reports, "static_spans"),
            (&expert_report, "expert_bodies"),
        ] {
            for row in report[key].as_array().unwrap() {
                let (at, len) = span(row);
                let data = fs::read(root.join("ranges").join(format!("{at}.bin"))).unwrap();
                assert_eq!(data.len(), len);
                assert_eq!(
                    format!("{:x}", Sha256::digest(&data)),
                    row["sha256"].as_str().unwrap()
                );
                assert!(src.parts.insert(at, data).is_none());
                if let Some(name) = row["name"].as_str() {
                    assert!(static_map.insert(name, (at, len)).is_none());
                } else {
                    assert!(
                        experts
                            .insert(row["id"].as_u64().unwrap(), (at, len))
                            .is_none()
                    );
                }
            }
        }
        assert_eq!((static_map.len(), experts.len()), (19, 15));
        let layer = |name: &str| static_map[format!("model.llm.layers.0.{name}").as_str()];
        let initialize = [
            "attn.k_sconv.weight",
            "attn.v_sconv.weight",
            "attn.q_l2_clip.scale",
            "attn.rel_l2_clip.scale",
            "attn.rel_logits_proj.proj",
            "attn_sconv.weight",
            "mlp_norm.weight",
            "mlp_sconv.weight",
        ]
        .map(layer);
        let visits = |p: usize| {
            let mut plan = [
                "attn_norm.weight",
                "attn.wq_du.weight",
                "attn.wk_dv.weight",
                "attn.wv_dv.weight",
                "attn.wr_du.weight",
                "attn.attn_sink_proj.weight",
                "attn.gate_attn.weight",
                "attn.wo_ud.weight",
            ]
            .map(layer)
            .to_vec();
            plan.push(static_map["model.llm.attn_res.mlp_queries.0"]);
            plan.extend(["mlp.gate.weight", "mlp.gate.bias"].map(layer));
            plan.extend(
                expert_report["selected_by_position"][p]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|v| experts[&v.as_u64().unwrap()]),
            );
            assert_eq!(plan.len(), 19);
            plan
        };
        let [first_reads, second_reads] = [visits(0), visits(1)];
        let mut reader = NativeTensorReader::open(src).unwrap();
        let mut visit = reader
            .start_native_scalar_first_local_visit(2, 256 * 1024)
            .unwrap();
        assert!(visit.prepare(&[0.0]).is_err());
        for p in 0..2 {
            let input: Vec<_> = (0..2304)
                .map(|i| (((i * (97 + 20 * p) + 7 + 23 * p) % 503) as i32 - 251) as f32 / 128.0)
                .collect();
            let oracle = &fixture[p];
            let final_row = &final_frames[p];
            if p == 1 {
                let before = histories(&visit);
                let (k, v) = visit.cache.stored_bits(0).unwrap();
                let old = (k.to_vec(), v.to_vec());
                visit.reader.source.fail_once_at = Some(second_reads.last().unwrap().0);
                let err = visit.prepare(&input).err().unwrap();
                assert!(
                    err.to_string()
                        .contains("injected composed visit last expert failure")
                );
                assert_eq!(visit.next_position(), 1);
                assert_eq!(histories(&visit), before);
                assert_eq!(
                    visit.cache.stored_bits(0).unwrap(),
                    (old.0.as_slice(), old.1.as_slice())
                );
                assert!(visit.cache.stored_bits(1).is_err());
                {
                    let abandoned = visit.prepare(&input).unwrap();
                    assert_eq!(abandoned.position(), 1);
                    f32_bits(abandoned.current(), &final_row["output"]);
                }
                assert_eq!(visit.next_position(), 1);
                assert_eq!(histories(&visit), before);
                assert_eq!(
                    visit.cache.stored_bits(0).unwrap(),
                    (old.0.as_slice(), old.1.as_slice())
                );
                assert!(visit.cache.stored_bits(1).is_err());
            }
            let prepared = visit.prepare(&input).unwrap();
            assert_eq!(prepared.position(), p as u32);
            let (k, v) = prepared.cache.stored_bits(p as u32).unwrap();
            widened(k, &oracle["k_load"]);
            widened(v, &oracle["v_load"]);
            f32_bits(
                &prepared.tail.output().output_projection,
                &oracle["output_projection"],
            );
            f32_bits(&prepared.tail.output().current, &oracle["mlp_residual"]);
            let mlp = prepared.mlp.output();
            f32_bits(&mlp.normalized, &final_row["normalized"]);
            f32_bits(&mlp.routed.logits, &final_row["logits"]);
            assert_eq!(mlp.routed.selected.len() * 2, final_row["selected"].len());
            assert!(
                mlp.routed
                    .selected
                    .iter()
                    .flat_map(|&(id, w)| [u32::from(id), w.to_bits()])
                    .eq(final_row["selected"].iter().copied())
            );
            f32_bits(&mlp.routed.values, &final_row["reduced"]);
            f32_bits(&mlp.convolved, &final_row["convolved"]);
            let accepted = prepared.commit();
            assert_eq!(accepted.position, p as u32);
            f32_bits(&accepted.saved_residual, &oracle["saved"]);
            f32_bits(&accepted.current, &final_row["output"]);
            assert_eq!(visit.next_position(), p as u32 + 1);
            let [kh, vh, oh, mh] = histories(&visit);
            u16_bits(&kh, &precursor[p]["kh"]);
            u16_bits(&vh, &precursor[p]["vh"]);
            u16_bits(&oh, &oracle["tail_history"]);
            u16_bits(&mh, &final_row["history"]);
        }
        assert!(visit.prepare(&[0.0; 2304]).is_err());
        let expected = initialize
            .into_iter()
            .chain(first_reads)
            .chain(
                second_reads
                    .iter()
                    .copied()
                    .cycle()
                    .take(3 * second_reads.len()),
            )
            .collect::<Vec<_>>();
        assert_eq!(&reader.into_inner().requested[3..], expected);
    }
}
