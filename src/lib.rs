//! Typed MathML models generated from the Ruby MML source declarations.

// The generated recursive MathML models exceed the default trait-resolution
// depth when the PyO3 handle checks Send/Sync.
#![recursion_limit = "1024"]

pub const MODEL_MANIFEST: &[u8] = include_bytes!("../model/manifest.json");

#[cfg(any(feature = "v3", feature = "v4"))]
mod ruby_xml;

#[cfg(feature = "python")]
pub mod python;
#[cfg(feature = "ruby")]
pub mod ruby;
#[cfg(feature = "v3")]
pub(crate) mod transport;
pub mod v3;

#[cfg(feature = "v4")]
pub mod v4;
