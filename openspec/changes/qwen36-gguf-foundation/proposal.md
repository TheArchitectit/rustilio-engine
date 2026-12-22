# Read a real Strata-family GGUF and verify its first CPU operators

Use the exact Qwen3.6 Unsloth UD-Q4_K_XL pack offered by Strata v0.2.38. Implement an explicitly bounded local GGUF v3 index plus checked row projection, without building a second generation loop or claiming this full model runs. Test the actual manifest and mixed-precision rows against independent GGUF and numerical references without having to provision a GPU or acquire the entire model.
