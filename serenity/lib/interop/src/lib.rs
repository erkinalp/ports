//! cc-interop in Rust: the interop file formats shared between CadCraft's apps (port of the shared `lib/interop` JS
//! library; the BimCraft copy is `app/interop/pcf.js`).
//!
//! - [`pcf`]: PCF piping component files — the plain-text file pipe-stress and isometric programs read and write
//!   (`read_pcf`, `write_pcf`, `connect`, `length_of`, `fmt`). DOM-free, no external dependencies.

#![forbid(unsafe_code)]
#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unimplemented,
    clippy::todo,
    clippy::unreachable,
    clippy::indexing_slicing
)]
#![deny(clippy::arithmetic_side_effects, clippy::cast_possible_truncation, clippy::cast_sign_loss, clippy::cast_possible_wrap)]

pub mod pcf;
