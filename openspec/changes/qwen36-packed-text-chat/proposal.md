# Qwen3.6 packed text chat and termination

Give the checked Qwen3.6 model an explicit text-only chat input path instead of asking callers to assemble protocol markers as raw text. Preserve raw generation. Match the actual pinned packed template for accepted requests and use the shared runtime for token, context and chat terminator handling. Keep real model chat proof and upstream end-to-end execution separate from template and fixture gates.
