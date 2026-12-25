# Traceability

- Live SSE delivery: the generation observer in `src/local_chat_api.rs`; the real live observation is in `tests/gguf.rs` `qwen36_generation::real_answer_only_chat_over_loopback_http`, driven by `scripts/check-qwen36-local-stream.sh` over `scripts/qwen36-answer-stream-ranges.tsv`.
- Controlled fixture cases: `tests/local_chat_api.rs` `text_frames_arrive_live_and_finish_with_exact_usage`, `inference_errors_do_not_finish_successfully` and `tcp_reset_stops_future_decode_and_does_not_end_server` cover framing, usage layout, error and reset boundaries; their text is fixture output.
- Token-limit termination is covered by a real stream run; context-limit and EOS termination await real stream runs, so the EOS scenario stays NOT_RUN.
- Local report: `docs/qa/2026-12-22-qwen36-local-api.md` and `docs/qwen36-local-stream.md`. Deployment, remote use and performance remain open.
