# Vendored `gemm`, `pulp` and `tokenizers`: `paste` replaced by `pastey`

These directories hold the crates.io sources of the `gemm` 0.19.0 family,
`pulp` 0.22.3 and `tokenizers` 0.23.2. Each `Cargo.toml` has exactly one
change: the `paste` dependency is renamed to the maintained `pastey` package

```toml
[dependencies.paste]
package = "pastey"
version = "=0.2.4"
```

The Rust sources are unchanged, and the macro is still used through the
`paste` name, so no call site changes. `Cargo.toml.orig` is left as published;
the per-crate `Cargo.lock` files are omitted because a path dependency does
not use them.

| Crate | crates.io archive sha256 |
| --- | --- |
| gemm 0.19.0 | `aa0673db364b12263d103b68337a68fbecc541d6f6b61ba72fe438654709eacb` |
| gemm-c32 0.19.0 | `086936dbdcb99e37aad81d320f98f670e53c1e55a98bee70573e83f95beb128c` |
| gemm-c64 0.19.0 | `20c8aeeeec425959bda4d9827664029ba1501a90a0d1e6228e48bef741db3a3f` |
| gemm-common 0.19.0 | `88027625910cc9b1085aaaa1c4bc46bb3a36aad323452b33c25b5e4e7c8e2a3e` |
| gemm-f16 0.19.0 | `e3df7a55202e6cd6739d82ae3399c8e0c7e1402859b30e4cb780e61525d9486e` |
| gemm-f32 0.19.0 | `02e0b8c9da1fbec6e3e3ab2ce6bc259ef18eb5f6f0d3e4edf54b75f9fd41a81c` |
| gemm-f64 0.19.0 | `056131e8f2a521bfab322f804ccd652520c79700d81209e9d9275bbdecaadc6a` |
| pulp 0.22.3 | `046aa45b989642ec2e4717c8e72d677b13edd831a4d3b6cf37d9a3e54912496a` |
| tokenizers 0.23.2 | `7afbf6e88718afcc138bad01d6ccc3051dbbc3b2ce9793d8b8a3aeb610969cfc` |

`paste` 1.0.15 is unmaintained. The advisory ignore list is empty, so the
crate must leave the graph rather than be suppressed. `pastey` is the
maintained successor. Vendoring the manifests keeps the build offline and
the patch reviewable; no git dependency is added.
