# Product-tiers boundary declaration

This directory holds the REPO-002 product-tiers boundary declaration that the
AIGGP boundary gate (`check_boundary.py`) reads. RUSTILIO Engine declares an
**empty** product-tiers boundary: there is no enterprise, commercial or
proprietary tier anywhere in the tree, and there is no separate license grant
(`separate_grant: false`). The whole repository is BSD 3-Clause — see
[`../LICENSE`](../LICENSE).

The directory name and the manifest schema are fixed by the framework's gate
contract (OD-002: the product-tiers root is named `fleet-manager`); this
directory is a declaration, not a product. Every file under this root must be
listed in [`manifest.json`](manifest.json) — nothing else belongs here, and
open-core code must never reference this boundary (the allowed direction is
boundary -> core only).

Architect decision, 2026-12-25: BSD 3-Clause applied project-wide; the
boundary is declared empty of product-tier content. If a real product tier is
ever introduced, its code belongs under this root and must be declared in
`manifest.json` in the same change.
