use rustilio_engine::{
    Backend, Cpu, Error, Result, Runtime,
    fixtures::{BOS, Fixture},
};
#[cfg(feature = "cuda")]
use rustilio_engine::{Matrix, Model, PreparedModel, check_parity};
use std::process::ExitCode;

const USAGE: &str = "Usage:\n  rustilio-engine run <cpu|cuda> <bigram|residual|contextual> [device-index]\n  rustilio-engine check-cuda [device-index]\n  rustilio-engine compile-ptx\n\nCUDA commands require cargo --features cuda. compile-ptx emits Ada (compute_89) PTX without a GPU.";

fn device(value: Option<&String>) -> Result<usize> {
    value.map_or(Ok(0), |v| {
        v.parse()
            .map_err(|_| Error::Request("device index must be a nonnegative integer"))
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

#[cfg(not(feature = "cuda"))]
fn no_cuda() -> Error {
    Error::Backend("this binary was built without CUDA; rebuild with --features cuda".into())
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
