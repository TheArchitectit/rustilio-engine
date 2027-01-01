use rustilio_engine::{
    Backend, Cpu, Error, Result, Runtime,
    fixtures::{BOS, Fixture},
};
#[cfg(feature = "cuda")]
use rustilio_engine::{
    Matrix, Model, PreparedModel, check_parity,
    pipeline::{Layer, Pipeline},
};
use std::process::ExitCode;

const USAGE: &str = "Usage:\n  rustilio-engine run <cpu|cuda> <bigram|residual|contextual> [device-index]\n  rustilio-engine text cpu <model-dir> <prompt> [max-new]\n  rustilio-engine bank-ceiling <pack-dir> <prompt-set> [budget]\n  rustilio-engine native-text <pack.strata> <tokenizer.json> <prompt> <max-new> <context> <kv-payload-bytes>\n  rustilio-engine native-text-stream <pack.strata> <tokenizer.json> <prompt> <max-new> <context> <kv-payload-bytes>\n  rustilio-engine inspect-gguf <file>\n  rustilio-engine plan-qwen36 <file>\n  rustilio-engine serve-qwen36 <complete-gguf> <tokenizer.json> [port] [context] [device-index]\n  rustilio-engine serve-qwen35 <complete-gguf> <tokenizer.json> [port] [context] [device-index]\n  rustilio-engine serve-minicpm5 <publisher-gguf> <tokenizer.json> [port] [context] [max-new] [device-index]\n  rustilio-engine check-cuda [device-index]\n  rustilio-engine compile-ptx\n\nSmolLM2 text requires cargo --features smollm2. Native CPU text requires cargo --features strata-native-index,inkling2-tokenizer. GGUF inspection requires cargo --features gguf. Local chat requires cargo --features local-chat-api. CUDA commands require cargo --features cuda. compile-ptx emits Ada (compute_89) PTX without a GPU.";

fn device(value: Option<&String>) -> Result<usize> {
    value.map_or(Ok(0), |v| {
        v.parse()
            .map_err(|_| Error::Request("device index must be a nonnegative integer"))
    })
}

/// The optional trailing device index of a serve command: absent is the
/// reference arm, present is an ordinal this listener must honour or refuse by
/// name. The index is parsed here so a malformed one is a request error before
/// any listener binds.
#[cfg(feature = "local-chat-api")]
fn declared_device(value: Option<&String>) -> Result<Option<usize>> {
    value.map_or(Ok(None), |v| {
        v.parse()
            .map(Some)
            .map_err(|_| Error::Request("device must be a non-negative integer"))
    })
}

fn run_model(backend: &dyn Backend, backend_name: &str, model: Fixture) -> Result<()> {
    let prepared = model.prepare(backend)?;
    let generated = Runtime::generate_prepared(&prepared, &[BOS], 8)?;
    println!(
        "backend={backend_name} model={} tokens={:?} stop={:?}",
        model.name(),
        generated.tokens,
        generated.stop
    );
    Ok(())
}

/// This analytic oracle is independent of the pipeline implementation. Width 257
/// exercises multiple blocks and a final partial block in both pointwise kernels.
#[cfg(feature = "cuda")]
fn check_cuda_workspace(gpu: &rustilio_engine::cuda::Cuda, atol: f32, rtol: f32) -> Result<()> {
    const WIDTH: u32 = 257;
    let mut scale = vec![0.0; (WIDTH * WIDTH) as usize];
    let mut identity = scale.clone();
    for i in 0..WIDTH {
        let index = (i * WIDTH + i) as usize;
        scale[index] = 2.0;
        identity[index] = 1.0;
    }
    let layers = [
        Layer::Linear(Matrix::new(WIDTH, WIDTH, &scale)?),
        Layer::Relu,
        Layer::Linear(Matrix::new(WIDTH, WIDTH, &identity)?),
        Layer::AddInput,
    ];
    let plan = Pipeline::new(&layers)?;
    let prepared = gpu.prepare_pipeline(plan)?;
    if prepared.widths() != (WIDTH, WIDTH) {
        return Err(Error::Shape("unexpected CUDA workspace dimensions"));
    }
    let mut workspaces = [prepared.start()?, prepared.start()?];
    let forward: Vec<_> = (0..WIDTH).map(|i| (i as f32 - 128.0) / 16.0).collect();
    let reverse: Vec<_> = forward.iter().copied().rev().collect();
    if !matches!(workspaces[0].evaluate(&[]), Err(Error::Shape(_))) {
        return Err(Error::Backend(
            "CUDA workspace accepted wrong input width".into(),
        ));
    }
    for (name, workspace, input) in [
        ("A-first", 0, &forward),
        ("B-first", 1, &reverse),
        ("A-reuse", 0, &reverse),
        ("B-reuse", 1, &forward),
        ("A-repeat", 0, &forward),
    ] {
        let expected: Vec<_> = input
            .iter()
            .map(|&x| if x > 0.0 { 3.0 * x } else { x })
            .collect();
        let delta = check_parity(
            &expected,
            &workspaces[workspace].evaluate(input)?,
            atol,
            rtol,
        )?;
        println!("resident activation width {WIDTH} {name}: max_abs_delta={delta:.8e}");
    }
    Ok(())
}

#[cfg(feature = "cuda")]
fn check_cuda(device: usize) -> Result<()> {
    use rustilio_engine::cuda::Cuda;
    const ATOL: f32 = 1e-5;
    const RTOL: f32 = 1e-5;
    let gpu = Cuda::new(device)?;
    println!("CUDA {}", gpu.description());

    // Non-square, multiple thread blocks, and a partially occupied final block.
    let weights: Vec<_> = (0..(257 * 17))
        .map(|i| ((i * 29 % 101) as f32 - 50.) / 37.)
        .collect();
    let input: Vec<_> = (0..17).map(|i| (i as f32 - 8.) / 7.).collect();
    let matrix = Matrix::new(257, 17, &weights)?;
    let max_delta = check_parity(
        &Cpu.matvec(matrix, &input)?,
        &gpu.matvec(matrix, &input)?,
        ATOL,
        RTOL,
    )?;
    println!("FP32 matvec 257x17: max_abs_delta={max_delta:.8e}");

    // Reuse one upload across new inputs, then repeat the first input.
    let resident = gpu.prepare_matvec(matrix)?;
    let reverse: Vec<_> = input.iter().copied().rev().collect();
    if resident.shape() != (257, 17) {
        return Err(Error::Shape("unexpected prepared projection dimensions"));
    }
    for (round, vector) in [&input, &reverse, &input].into_iter().enumerate() {
        let delta = check_parity(
            &Cpu.matvec(matrix, vector)?,
            &resident.apply(vector)?,
            ATOL,
            RTOL,
        )?;
        println!(
            "resident FP32 matvec 257x17 round {}: max_abs_delta={delta:.8e}",
            round + 1
        );
    }

    check_cuda_workspace(&gpu, ATOL, RTOL)?;

    for model in Fixture::ALL {
        let prepared = model.prepare(&gpu)?;
        let mut max_delta = 0.0_f32;
        for token in 0..model.spec().vocab {
            max_delta = max_delta.max(check_parity(
                &model.logits(&Cpu, &[token])?,
                &prepared.start()?.prefill(&[token])?,
                ATOL,
                RTOL,
            )?);
        }
        let reference = Runtime::new(&Cpu).generate(&model, &[BOS], 8)?;
        let actual = Runtime::generate_prepared(&prepared, &[BOS], 8)?;
        if actual != reference {
            return Err(Error::Backend(format!(
                "{} generation mismatch: CPU {reference:?}, CUDA {actual:?}",
                model.name()
            )));
        }
        println!(
            "{}: prepared logits max_abs_delta={max_delta:.8e}, generation={actual:?}",
            model.name()
        );
        if matches!(model, Fixture::Contextual) {
            for (prompt, expected) in [([1, BOS], 2), ([2, BOS], 1)] {
                let delta = check_parity(
                    &model.logits(&Cpu, &prompt)?,
                    &prepared.start()?.prefill(&prompt)?,
                    ATOL,
                    RTOL,
                )?;
                let reference = Runtime::new(&Cpu).generate(&model, &prompt, 8)?;
                let actual = Runtime::generate_prepared(&prepared, &prompt, 8)?;
                if actual != reference
                    || actual.tokens != [expected]
                    || actual.stop != rustilio_engine::Stop::Eos
                {
                    return Err(Error::Backend(format!(
                        "contextual {prompt:?}: expected [{expected}] then EOS, CPU {reference:?}, CUDA {actual:?}"
                    )));
                }
                println!(
                    "contextual {prompt:?}: prepared logits max_abs_delta={delta:.8e}, generation={actual:?}"
                );
            }
        }
    }
    println!("CUDA parity PASS (atol={ATOL}, rtol={RTOL})");
    Ok(())
}

// spec: drv-sel-03
#[cfg(not(feature = "cuda"))]
fn no_cuda() -> Error {
    Error::Backend("this binary was built without CUDA; rebuild with --features cuda".into())
}

#[cfg(all(feature = "strata-native-index", feature = "inkling2-tokenizer"))]
fn run_native_text(args: &[String], stream: bool) -> Result<()> {
    use rustilio_engine::{
        inkling2_tokenizer::Inkling2Tokenizer, strata_native_index::NativeTensorReader,
    };
    use std::{
        fs::File,
        io::{self, Write},
        path::Path,
    };

    let max_new = args[4]
        .parse::<usize>()
        .map_err(|_| Error::Request("max-new must be a nonnegative integer"))?;
    let context = args[5]
        .parse::<u32>()
        .ok()
        .filter(|&n| n > 0)
        .ok_or(Error::Request(
            "context must be a positive unsigned 32-bit integer",
        ))?;
    let kv_payload_bytes = args[6].parse::<u64>().map_err(|_| {
        Error::Request("kv-payload-bytes must be a nonnegative unsigned 64-bit integer")
    })?;
    if args[3].is_empty() {
        return Err(Error::Request("native text prompt must be nonempty"));
    }
    let tokenizer = Inkling2Tokenizer::load(Path::new(&args[2]))?;
    let model = File::open(&args[1])
        .map_err(|err| Error::Backend(format!("could not open native pack: {err}")))?;
    let mut reader = NativeTensorReader::open(model)?;
    let generation = if stream {
        let mut output = io::stdout().lock();
        let write_error = |err| Error::Backend(format!("could not write native text: {err}"));
        let result = reader.observe_native_scalar_text(
            &tokenizer,
            &args[3],
            max_new,
            context,
            kv_payload_bytes,
            |delta| -> Result<()> {
                output.write_all(delta.as_bytes()).map_err(write_error)?;
                output.flush().map_err(write_error)
            },
        )?;
        output.write_all(b"\n").map_err(write_error)?;
        output.flush().map_err(write_error)?;
        result.generation
    } else {
        let result = reader.generate_native_scalar_text(
            &tokenizer,
            &args[3],
            max_new,
            context,
            kv_payload_bytes,
        )?;
        writeln!(io::stdout().lock(), "{}", result.text)
            .map_err(|err| Error::Backend(format!("could not write native text: {err}")))?;
        result.generation
    };
    eprintln!(
        "backend=cpu tokens={} stop={:?}",
        generation.tokens.len(),
        generation.stop
    );
    Ok(())
}

fn run(args: &[String]) -> Result<()> {
    match args.first().map(String::as_str) {
        Some("run") if (3..=4).contains(&args.len()) => {
            let model = match args[2].as_str() {
                "bigram" => Fixture::Bigram,
                "residual" => Fixture::Residual,
                "contextual" => Fixture::Contextual,
                _ => {
                    return Err(Error::Request(
                        "model must be bigram, residual, or contextual",
                    ));
                }
            };
            match args[1].as_str() {
                "cpu" if args.len() == 3 => run_model(&Cpu, "cpu", model),
                "cpu" => Err(Error::Request("device index applies only to CUDA")),
                "cuda" => {
                    let ordinal = device(args.get(3))?;
                    #[cfg(feature = "cuda")]
                    {
                        run_model(&rustilio_engine::cuda::Cuda::new(ordinal)?, "cuda", model)
                    }
                    #[cfg(not(feature = "cuda"))]
                    {
                        let _ = ordinal;
                        Err(no_cuda())
                    }
                }
                _ => Err(Error::Request("backend must be cpu or cuda")),
            }
        }
        Some("text") if (4..=5).contains(&args.len()) => {
            if args[1] != "cpu" {
                return Err(Error::Request("SmolLM2 text completion requires CPU"));
            }
            let max_new = args.get(4).map_or(Ok(16), |s| {
                s.parse::<usize>()
                    .map_err(|_| Error::Request("max-new must be a nonnegative integer"))
            })?;
            #[cfg(feature = "smollm2")]
            {
                let model =
                    rustilio_engine::smollm2::SmolLm2::load(std::path::Path::new(&args[2]))?;
                let (text, output) = model.complete(&args[3], max_new)?;
                println!("{text}");
                eprintln!(
                    "backend=cpu tokens={} stop={:?}",
                    output.tokens.len(),
                    output.stop
                );
                Ok(())
            }
            #[cfg(not(feature = "smollm2"))]
            {
                let _ = max_new;
                Err(Error::Backend(
                    "text completion requires rebuilding with --features smollm2".into(),
                ))
            }
        }
        Some("bank-ceiling") if (3..=4).contains(&args.len()) => {
            #[cfg(feature = "smollm2")]
            {
                bank_probe::run_bank_ceiling(args)
            }
            #[cfg(not(feature = "smollm2"))]
            {
                Err(Error::Backend(
                    "bank-ceiling requires rebuilding with --features smollm2".into(),
                ))
            }
        }
        Some("native-text" | "native-text-stream") if args.len() == 7 => {
            #[cfg(all(feature = "strata-native-index", feature = "inkling2-tokenizer"))]
            {
                run_native_text(args, args[0] == "native-text-stream")
            }
            #[cfg(not(all(feature = "strata-native-index", feature = "inkling2-tokenizer")))]
            {
                Err(Error::Backend("native CPU text requires rebuilding with --features strata-native-index,inkling2-tokenizer".into()))
            }
        }
        Some("inspect-gguf") if args.len() == 2 => {
            #[cfg(feature = "gguf")]
            {
                use rustilio_engine::gguf::Index;
                let index = Index::inspect(std::path::Path::new(&args[1]))?;
                let mut kinds = std::collections::BTreeMap::new();
                for tensor in index.tensors.values() {
                    *kinds.entry(tensor.kind() as u32).or_insert(0u64) += 1;
                }
                println!(
                    "{}",
                    serde_json::json!({
                        "scope": "gguf_v3_index_only",
                        "architecture": index.architecture(),
                        "index_data_offset": index.data_offset,
                        "alignment": index.alignment,
                        "metadata_fields": index.metadata.len(),
                        "tensors": index.tensors.len(),
                        "ggml_types": kinds,
                    })
                );
                Ok(())
            }
            #[cfg(not(feature = "gguf"))]
            {
                Err(Error::Backend(
                    "GGUF inspection requires rebuilding with --features gguf".into(),
                ))
            }
        }
        Some("plan-qwen36") if args.len() == 2 => {
            #[cfg(feature = "gguf")]
            {
                use rustilio_engine::{gguf::Index, qwen36_memory};
                let index = Index::inspect(std::path::Path::new(&args[1]))?;
                let plan = qwen36_memory::inspect(&index)?;
                println!(
                    "{}",
                    serde_json::to_string(&plan).map_err(|e| Error::Backend(e.to_string()))?
                );
                Ok(())
            }
            #[cfg(not(feature = "gguf"))]
            {
                Err(Error::Backend(
                    "Qwen3.6 planning requires rebuilding with --features gguf".into(),
                ))
            }
        }
        Some("serve-qwen36") if (3..=6).contains(&args.len()) => {
            #[cfg(feature = "local-chat-api")]
            {
                let port = args.get(3).map_or(Ok(8080), |s| {
                    s.parse::<u16>()
                        .map_err(|_| Error::Request("port must be an unsigned 16-bit integer"))
                })?;
                let context = args.get(4).map_or(Ok(128), |s| {
                    s.parse::<usize>()
                        .ok()
                        .filter(|&n| n > 0)
                        .ok_or(Error::Request("context must be a positive integer"))
                })?;
                // The listener declares backend=cpu and refuses a requested
                // device by name instead of silently staying on the host.
                let ordinal = declared_device(args.get(5))?;
                rustilio_engine::local_chat_api::serve_verified_model(
                    std::path::Path::new(&args[1]),
                    std::path::Path::new(&args[2]),
                    port,
                    context,
                    ordinal,
                )
            }
            #[cfg(not(feature = "local-chat-api"))]
            {
                Err(Error::Backend(
                    "local chat requires rebuilding with --features local-chat-api".into(),
                ))
            }
        }
        Some("serve-minicpm5") if (3..=7).contains(&args.len()) => {
            #[cfg(feature = "local-chat-api")]
            {
                let port = args.get(3).map_or(Ok(8080), |s| {
                    s.parse::<u16>()
                        .map_err(|_| Error::Request("port must be an unsigned 16-bit integer"))
                })?;
                let context = args.get(4).map_or(Ok(256), |s| {
                    s.parse::<usize>()
                        .ok()
                        .filter(|&n| n > 0)
                        .ok_or(Error::Request("context must be a positive integer"))
                })?;
                let max_new = args.get(5).map_or(Ok(96), |s| {
                    s.parse::<usize>()
                        .ok()
                        .filter(|&n| n > 0)
                        .ok_or(Error::Request("max-new must be a positive integer"))
                })?;
                match args.get(6) {
                    // A cell was requested: it runs on the device or the run
                    // stops. Nothing here serves the CPU test-phase backend
                    // under the device lane's name.
                    Some(value) => {
                        let ordinal = value
                            .parse::<usize>()
                            .map_err(|_| Error::Request("device must be a non-negative integer"))?;
                        #[cfg(feature = "cuda")]
                        {
                            rustilio_engine::local_chat_api::serve_verified_minicpm5_device(
                                std::path::Path::new(&args[1]),
                                std::path::Path::new(&args[2]),
                                port,
                                context,
                                max_new,
                                ordinal,
                            )
                        }
                        #[cfg(not(feature = "cuda"))]
                        {
                            // No device arm in this build: the CPU listener
                            // declares its backend and refuses the index by name.
                            rustilio_engine::local_chat_api::serve_verified_minicpm5(
                                std::path::Path::new(&args[1]),
                                std::path::Path::new(&args[2]),
                                port,
                                context,
                                max_new,
                                Some(ordinal),
                            )
                        }
                    }
                    None => rustilio_engine::local_chat_api::serve_verified_minicpm5(
                        std::path::Path::new(&args[1]),
                        std::path::Path::new(&args[2]),
                        port,
                        context,
                        max_new,
                        None,
                    ),
                }
            }
            #[cfg(not(feature = "local-chat-api"))]
            {
                Err(Error::Backend(
                    "MiniCPM5 local chat requires rebuilding with --features local-chat-api".into(),
                ))
            }
        }
        Some("serve-qwen35") if (3..=6).contains(&args.len()) => {
            #[cfg(all(feature = "local-chat-api", feature = "cuda"))]
            {
                let port = args.get(3).map_or(Ok(8080), |s| {
                    s.parse::<u16>()
                        .map_err(|_| Error::Request("port must be an unsigned 16-bit integer"))
                })?;
                let context =
                    args.get(4)
                        .map_or(Ok(rustilio_engine::local_chat_api::MAX_CONTEXT), |s| {
                            s.parse::<usize>()
                                .ok()
                                .filter(|&n| n > 0)
                                .ok_or(Error::Request("context must be a positive integer"))
                        })?;
                let ordinal = device(args.get(5))?;
                let settings = rustilio_engine::local_chat_api::Settings::load(context)
                    .map_err(Error::Backend)?;
                rustilio_engine::local_chat_api::serve_verified_qwen35(
                    std::path::Path::new(&args[1]),
                    std::path::Path::new(&args[2]),
                    port,
                    settings,
                    ordinal,
                )
            }
            #[cfg(not(all(feature = "local-chat-api", feature = "cuda")))]
            {
                Err(Error::Backend(
                    "Qwen3.8 local chat requires rebuilding with --features local-chat-api,cuda"
                        .into(),
                ))
            }
        }
        Some("check-cuda") if args.len() <= 2 => {
            let ordinal = device(args.get(1))?;
            #[cfg(feature = "cuda")]
            {
                check_cuda(ordinal)
            }
            #[cfg(not(feature = "cuda"))]
            {
                let _ = ordinal;
                Err(no_cuda())
            }
        }
        Some("compile-ptx") if args.len() == 1 => {
            #[cfg(feature = "cuda")]
            {
                print!("{}", rustilio_engine::cuda::compile_ada_ptx()?);
                Ok(())
            }
            #[cfg(not(feature = "cuda"))]
            {
                Err(no_cuda())
            }
        }
        None | Some("-h" | "--help") => {
            println!("{USAGE}");
            Ok(())
        }
        _ => Err(Error::Request(
            "unknown command or wrong number of arguments; see --help",
        )),
    }
}

#[cfg(feature = "smollm2")]
mod bank_probe;

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("error: {err}");
            ExitCode::FAILURE
        }
    }
}
