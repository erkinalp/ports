# getrandom 0.2.17 with SerenityOS

The published getrandom 0.2.17 plus one backend, `src/serenity.rs` (`arc4random_buf` from SerenityOS's LibC), and one
branch for it in `src/lib.rs`. It is here because `rand_core` 0.6.4 (through `cc-live`, `x25519-dalek` and
`ed25519-dalek`) pulls getrandom 0.2 into the programs built for SerenityOS; the 0.3 copy in `../getrandom` does not
cover it. Wired by the `getrandom02` line of `[patch.crates-io]` in the workspace `Cargo.toml`. Licence: MIT OR Apache-2.0
(`LICENSE-MIT`, `LICENSE-APACHE`).
