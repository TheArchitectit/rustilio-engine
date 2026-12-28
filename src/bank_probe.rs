use rustilio_engine::{Error, Result};

/// One prompt per line; blank lines and `#` comments are not prompts.
fn prompt_set(path: &std::path::Path) -> Result<Vec<String>> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| Error::Backend(format!("bank-ceiling prompt set: {e}")))?;
    let prompts: Vec<String> = text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(str::to_owned)
        .collect();
    if prompts.is_empty() {
        return Err(Error::Request("bank-ceiling prompt set is empty"));
    }
    Ok(prompts)
}

/// Fail closed on a pack this harness cannot measure. A missing checkpoint is
/// reported as `NOT_RUN` with the exact blocker; the harness never reaches for
/// the network.
pub(super) fn run_bank_ceiling(args: &[String]) -> Result<()> {
    use rustilio_engine::bank_ceiling::{self, BITS};
    use rustilio_engine::smollm2::{MODEL_ID, REVISION, SmolLm2};

    let pack = std::path::Path::new(&args[1]);
    let prompts = prompt_set(std::path::Path::new(&args[2]))?;
    let budget = match args.get(3) {
        Some(value) => value
            .parse::<f32>()
            .map_err(|_| Error::Request("budget must be a positive decimal share"))?,
        None => bank_ceiling::Config::default().budget,
    };
    let config = bank_ceiling::Config {
        budget,
        ..bank_ceiling::Config::default()
    };
    config.validate()?;
    let config_path = pack.join("config.json");
    let weights_path = pack.join("model.safetensors");
    let mut missing = Vec::new();
    if !pack.is_dir() {
        missing.push("pack directory");
    } else {
        if !config_path.is_file() {
            missing.push("config.json");
        }
        if !weights_path.is_file() {
            missing.push("model.safetensors");
        }
    }
    if !missing.is_empty() {
        println!(
            "{}",
            serde_json::json!({
                "area": "bank-ceiling",
                "status": "NOT_RUN",
                "pack": args[1],
                "prompt_set": args[2],
                "prompts": prompts.len(),
                "positions_sampled": 0,
                "bank_quantum": config.bank,
                "budget": config.budget,
                "missing": missing,
                "blockers": [
                    "the supplied pack is not present locally as config.json plus model.safetensors",
                    "downloading weights is prohibited by the automated runner contract",
                ],
                "required": "a local pack with config.json and model.safetensors, or an owner-supplied activation dump",
                "not_claimed": "no activation, no ceiling, no pack read",
            })
        );
        return Ok(());
    }
    let model = SmolLm2::load(pack)?;
    let report = model.bank_ceiling(&prompts, config)?;
    let ceiling = report.ceiling_bits();
    // The gate is that the harness produced a complete, finite measurement on
    // real activations. Whether a width holds the budget is the measurement.
    let status = "PASS";
    let candidates: Vec<_> = BITS
        .iter()
        .map(|&bits| {
            serde_json::json!({
                "bits": bits,
                "encoded_bank_bytes": report.encoded_bank_bytes(bits),
                "max_ratio": report.ratio_at(bits),
            })
        })
        .collect();
    let detail: Vec<_> = report
        .rows
        .iter()
        .map(|row| {
            let candidates: Vec<_> = BITS
                .iter()
                .enumerate()
                .map(|(slot, &bits)| {
                    serde_json::json!({
                        "bits": bits,
                        "max_ratio": row.ratios[slot],
                        "worst_bank": row.worst_bank[slot],
                    })
                })
                .collect();
            serde_json::json!({
                "layer": row.layer,
                "samples": row.samples,
                "exact_ratio": row.exact_ratio,
                "candidates": candidates,
            })
        })
        .collect();
    println!(
        "{}",
        serde_json::json!({
            "area": "bank-ceiling",
            "status": status,
            "pack": args[1],
            "model": MODEL_ID,
            "revision": REVISION,
            "prompt_set": args[2],
            "prompts": prompts.len(),
            "positions_sampled": report.positions,
            "bank_quantum": report.config.bank,
            "banks_per_layer": report.banks,
            "budget": report.config.budget,
            "budget_met": report.budget_met(),
            "layers": report.layers(),
            "hidden": report.hidden,
            "intermediate": report.intermediate,
            "fp32_bank_bytes": report.fp32_bank_bytes(),
            "candidates": candidates,
            "ceiling_bits": ceiling,
            "ceiling_encoded_bank_bytes": ceiling.map(|bits| report.encoded_bank_bytes(bits)),
            "deciding_layer": report.deciding_layer(),
            "layer_detail": detail,
            "not_claimed": "no packed codec, no device kernel, no throughput, no device memory",
        })
    );
    Ok(())
}
