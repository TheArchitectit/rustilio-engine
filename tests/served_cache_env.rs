// spec: product-efficiency-17
//! The served cache reads the process environment: `served_cache()` is the call
//! the Qwen3.6 and MiniCPM5 listeners make, so the keys and the pair rule are
//! exercised through it here rather than only through a resolver beside it.
use rustilio_engine::residency::{ENV_SSD_BYTES, ENV_SSD_PATH, served_cache};

#[test]
fn the_served_cache_reads_the_declared_pair_from_the_process_environment() {
    let directory = std::env::temp_dir().join(format!(
        "rustilio-served-cache-{}-{}",
        std::process::id(),
        std::thread::current().name().unwrap_or("test")
    ));
    std::fs::create_dir_all(&directory).expect("a temporary directory");
    let tier = directory.join("tier.bin").display().to_string();

    // SAFETY: this test binary holds one test, so no other thread reads the
    // environment while these two keys are set, read and cleared here.
    unsafe {
        std::env::remove_var(ENV_SSD_PATH);
        std::env::remove_var(ENV_SSD_BYTES);
    }
    assert_eq!(
        served_cache()
            .expect("no declared pair is the disabled default")
            .borrow()
            .ssd_budget(),
        0
    );

    // SAFETY: same single-test reasoning as the clear above.
    unsafe {
        std::env::set_var(ENV_SSD_PATH, &tier);
        std::env::set_var(ENV_SSD_BYTES, "4194304");
    }
    assert_eq!(
        served_cache()
            .expect("the declared pair attaches")
            .borrow()
            .ssd_budget(),
        4 << 20
    );

    // A ceiling read without its path is refused by the same call, so the two
    // names above are the pair the settings surface validates and not two
    // independent switches.
    // SAFETY: same single-test reasoning as the clear above.
    unsafe { std::env::remove_var(ENV_SSD_PATH) };
    let refused = match served_cache() {
        Ok(_) => panic!("a ceiling with no path was served as a tier"),
        Err(error) => error.to_string(),
    };
    assert!(refused.contains("must be set together"), "{refused}");

    // SAFETY: same single-test reasoning as the clear above.
    unsafe { std::env::remove_var(ENV_SSD_BYTES) };
    assert_eq!(
        served_cache()
            .expect("nothing declared is the default again")
            .borrow()
            .ssd_budget(),
        0
    );
    let _ = std::fs::remove_dir_all(&directory);
}
