use super::*;
use crate::qwen_vocab::TEXT_IDS;
use std::io::Read;

#[test]
fn text_gate_withholds_fragmented_control_and_incomplete_scalars() {
    let new = || SafeText::from_markers(vec!["<think>".into(), "</think>".into()]);
    let mut got = Vec::new();
    let mut gate = new();
    {
        let mut emit = |s: &str| {
            got.push(s.to_string());
            Ok(())
        };
        gate.send("Hello <thi", false, &mut emit).unwrap();
        assert!(matches!(
            gate.send("Hello <think>", false, &mut emit),
            Err(StreamFailure::Inference(Failure::UnsupportedOutput))
        ));
    }
    assert_eq!(got, ["Hello "]);

    got.clear();
    let mut gate = new();
    {
        let mut emit = |s: &str| {
            got.push(s.to_string());
            Ok(())
        };
        gate.send("ok\u{FFFD}", false, &mut emit).unwrap();
        gate.send("ok✓<th", false, &mut emit).unwrap();
        gate.send("ok✓<the", false, &mut emit).unwrap();
        gate.send("ok✓<the", true, &mut emit).unwrap();
    }
    assert_eq!(got, ["ok", "✓", "<the"]);

    let mut gate = new();
    let mut emit = |_: &str| -> io::Result<()> { panic!("incomplete marker cannot escape") };
    assert!(matches!(
        gate.send("</thi", true, &mut emit),
        Err(StreamFailure::Inference(Failure::UnsupportedOutput))
    ));
}

#[test]
fn json_and_stream_share_the_terminal_answer_only_verdict() {
    let markers = vec!["<think>".to_string(), "</think>".to_string()];
    let longest = longest_marker(&markers);
    let table = [
        ("hello", false),
        ("hello <think>", true),
        ("hello <think", true),
        ("x</think", true),
        ("ends with <", true),
        ("<", true),
        ("a < b", false),
        ("<think>ok</think>", true),
        ("price <10 and <20", false),
    ];
    for (text, expect_reject) in table {
        // JSON surface: whole-text policy.
        let json_rejects =
            contains_marker(text, &markers) || marker_prefix_hold(text, &markers, longest) != 0;
        // Stream surface: SafeText at terminal.
        let mut gate = SafeText::from_markers(markers.clone());
        let mut emit = |_: &str| Ok(());
        let stream_rejects = matches!(
            gate.send(text, true, &mut emit),
            Err(StreamFailure::Inference(Failure::UnsupportedOutput))
        );
        assert_eq!(json_rejects, stream_rejects, "verdict split for {text:?}");
        assert_eq!(json_rejects, expect_reject, "policy drift for {text:?}");
    }
}

#[test]
fn answer_only_rejects_control_and_reserved_rows() {
    assert!(TEXT_IDS.contains(&0));
    assert!(TEXT_IDS.contains(&248043));
    assert!(!TEXT_IDS.contains(&248044));
    assert!(!TEXT_IDS.contains(&248069));
    // Reserved output rows without raw-tokenizer entries.
    assert!(!TEXT_IDS.contains(&248070));
    assert!(!TEXT_IDS.contains(&248319));
    assert!(!TEXT_IDS.contains(&248320));
}

#[test]
fn verified_pack_rejects_wrong_digest_and_later_rewrites() {
    use sha2::{Digest, Sha256};
    use std::os::unix::fs::MetadataExt;
    fn must_fail<T>(result: Result<T, Error>, what: &str) -> Error {
        match result {
            Err(e) => e,
            Ok(_) => panic!("{what}: must fail closed"),
        }
    }
    let dir = std::env::temp_dir().join(format!("rustilio-verified-pack-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("pack.bin");
    std::fs::write(&path, b"verified bytes").unwrap();
    let good_sha = format!("{:x}", Sha256::digest(b"verified bytes"));

    // Wrong digest and wrong size fail closed before any handle is issued.
    let err = must_fail(open_verified_pack(&path, 14, "00"), "wrong digest");
    assert!(matches!(err, Error::Request(_)), "{err:?}");
    let err = must_fail(open_verified_pack(&path, 15, &good_sha), "wrong size");
    assert!(matches!(err, Error::Request(_)), "{err:?}");

    let open = match open_verified_pack(&path, 14, &good_sha) {
        Ok(open) => open,
        Err(e) => panic!("right digest must verify: {e:?}"),
    };
    let original = std::fs::metadata(&path).unwrap();
    let mut got = String::new();
    match open() {
        Ok(mut f) => {
            let seen = f.file().metadata().unwrap();
            assert_eq!(
                (seen.dev(), seen.ino()),
                (original.dev(), original.ino()),
                "the factory must hand out the verified inode, not a path reopen"
            );
            f.read_to_string(&mut got).unwrap();
        }
        Err(e) => panic!("fresh open must succeed: {e:?}"),
    }
    assert_eq!(got, "verified bytes");

    // In-place rewrite with mtime restored fails closed — at the open-time
    // ctime check on the retained handle, or, if a coarse-timestamp tick
    // hides that, at the read when the served chunk is re-hashed. Either is
    // honest; at least one must fire.
    let before = original.modified().unwrap();
    {
        let mut w = std::fs::OpenOptions::new().write(true).open(&path).unwrap();
        w.write_all(b"tampered bytes").unwrap();
        w.set_modified(before).unwrap();
    }
    let rewritten = std::fs::metadata(&path).unwrap();
    assert_eq!(rewritten.len(), original.len(), "same size, same inode");
    let ino = rewritten.ino();
    assert_eq!(ino, original.ino(), "in-place rewrite keeps the inode");
    assert_eq!(
        rewritten.modified().unwrap(),
        before,
        "mtime was restored; rejection must come from ctime or the re-hashed read"
    );
    match open() {
        Err(err) => assert!(matches!(err, Error::Request(_)), "{err:?}"),
        Ok(mut pack) => {
            let mut sink = String::new();
            let err = pack
                .read_to_string(&mut sink)
                .expect_err("in-place rewrite must fail closed at the factory or the read");
            assert_eq!(err.kind(), std::io::ErrorKind::InvalidData, "{err:?}");
        }
    }

    // A pristine verified pack: same-size path swap onto a different inode
    // with mtime restored fails immediately on dev/ino identity alone.
    let swap_dir = dir.join("swap");
    std::fs::create_dir_all(&swap_dir).unwrap();
    let swap_path = swap_dir.join("pack.bin");
    std::fs::write(&swap_path, b"verified bytes").unwrap();
    let swap_open = match open_verified_pack(&swap_path, 14, &good_sha) {
        Ok(open) => open,
        Err(e) => panic!("right digest must verify: {e:?}"),
    };
    let swap_original = std::fs::metadata(&swap_path).unwrap();
    let before_swap = swap_original.modified().unwrap();
    let swap = swap_dir.join("other.bin");
    std::fs::write(&swap, b"tampered bytes").unwrap();
    {
        let w = std::fs::OpenOptions::new().write(true).open(&swap).unwrap();
        w.set_modified(before_swap).unwrap();
    }
    let replacement = std::fs::metadata(&swap).unwrap();
    let len = replacement.len();
    assert_eq!(len, swap_original.len(), "replacement must be same size");
    assert_eq!(
        replacement.modified().unwrap(),
        before_swap,
        "replacement mtime was restored"
    );
    assert_ne!(
        replacement.ino(),
        swap_original.ino(),
        "replacement must be a new inode"
    );
    std::fs::rename(&swap, &swap_path).unwrap();
    let err = must_fail(swap_open(), "same-size path swap");
    assert!(matches!(err, Error::Request(_)), "{err:?}");

    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
#[ignore = "requires the pinned official Qwen3.6 tokenizer.json (RUSTILIO_QWEN36_TOKENIZER)"]
fn every_control_marker_reencodes_to_its_own_id() {
    let path = std::env::var("RUSTILIO_QWEN36_TOKENIZER").unwrap();
    let tokenizer = QwenTokenizer::load(std::path::Path::new(&path)).unwrap();
    for (id, marker) in crate::qwen_vocab::CONTROL_IDS.zip(tokenizer.control_tokens()) {
        let enc = tokenizer.encode(&marker).unwrap();
        assert_eq!(enc, [id], "marker {marker:?}");
    }
}

#[test]
fn kv_type_is_a_settings_value_with_the_llama_cpp_names() {
    for name in ["F16", "Q8_0", "Q5_1", "Q5_0", "Q4_1", "Q4_0"] {
        assert_eq!(
            crate::local_chat_api::settings::Settings::new(256, None, Some(name))
                .unwrap()
                .kv
                .name(),
            name
        );
    }
    assert_eq!(
        crate::local_chat_api::settings::Settings::new(256, None, None)
            .unwrap()
            .kv
            .name(),
        "Q4_0"
    );
    for bad in ["Q16", "Q6_K", "q4_0"] {
        assert!(
            crate::local_chat_api::settings::Settings::new(256, None, Some(bad)).is_err(),
            "{bad}"
        );
    }
}

/// F-MW-06: the served row carries the adapter's own declaration. A listener
/// that declares the CPU reference is never reported as a device run, and the
/// declaration is the one `local_chat_api::device` supplies rather than a
/// literal in the formatter.
#[test]
fn a_reference_listener_never_reports_a_device_backend() {
    let mut life = Lifecycle::new();
    life.received();
    life.body_read();
    assert!(life.validated() && life.admitted() && life.running());
    let row = served::ServedRequest {
        req: "chatcmpl-probe",
        shape: "json",
        prompt_tokens: None,
        timeline: life.timeline(),
        first_content: None,
        facts: served::ServedFacts::default().declared_on(device::DECLARED),
        stop: None,
        generated_tokens: None,
    };
    let line = row.line();
    assert!(line.contains("backend=cpu "), "{line}");
    assert!(!line.contains("backend=cuda"), "{line}");
}
