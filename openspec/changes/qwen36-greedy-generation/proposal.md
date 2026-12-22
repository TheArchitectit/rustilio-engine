# Real tokenizer-driven Qwen3.6 greedy continuation

Connect the verified base decoder and packed vocabulary head to the existing shared Rust generation loop. Independently decode real raw text, choose a next ID, feed it back, and prove the actual generated continuation and stop metadata. The selected-range CPU gate does not substitute for a whole-file install, actual device run or another engine's end-to-end result.
