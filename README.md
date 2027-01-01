# MathML models for Rust

This package provides generated MathML v3 and v4 models and native XML
codecs through the Lutaml XML runtime, Moxml, and Leptris. The original
Ruby model declaration bundles and their source identities are included.

The default `v3` feature exposes `mml_rs::v3::from_xml(&[u8])` and
`mml_rs::v3::to_xml(&Math)`. Enable `v4` for the corresponding v4 API.
Both return the underlying Lutaml contract result and preserve its typed
failures.

Build the versions independently with `cargo test --no-default-features
--features v3 --test native_xml` and the corresponding `v4` command.
The XML codecs use the complete source graph. Enable `model-serde`
when you also need Serde traits for the generated model structs.

The current source candidate is verified with the exact local
`lutaml-rs` runtime recorded in `model/codegen.json`, supplied through a
Cargo patch. Remote dependency resolution awaits that runtime revision.

To regenerate the native sources, build the `mml-xml-codegen` binary of the
`lutaml-rs` revision pinned in `Cargo.toml` (recorded in `model/codegen.json`)
with the `generator` and `xml` features. Pass each `model/mathml-vN.bundle.json`
and the corresponding `src/generated_xml/vN` directory to that binary. The provenance file
records the generated hashes for both versions.

The `snapshots` feature compiles the generated presence-aware snapshot impls
(`mml_rs::v3::snapshots`, `mml_rs::v4::snapshots`); the profile is
mml-typed-model-snapshot-v1, with absent fields omitted and present empty
values retained. The `python-extension` feature (with `v3` and `v4`) builds
the PyO3 tier: `runtime_info`, `parse` returning an owned model handle for
both MathML versions, its `snapshot()` and `to_xml()`, and the structured
native error. The native subcrate shares the same snapshot impls for the C
ABI. Native parser and writer field helpers use bounded recursive frames.
Default Rust-thread depth16/64 acceptance and parser-limit refusals at128/256
are recorded with the native source provenance.

The Cargo archive contains the Rust model/XML library. The complete Git source
archive also includes the native subcrate for paired Python/FFI builds.
