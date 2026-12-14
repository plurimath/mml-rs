//! Magnus bindings for the Ruby extension tier: `Mml::Native` carries the
//! transport queries and the parse-and-serialize round trips as module
//! functions. XML conventions stay in `v3`/`v4`; this module only moves
//! bytes.

use magnus::{function, Error, Module, RString, Ruby};

fn abi_version() -> u32 {
    crate::transport::ABI_VERSION
}

fn engine_version() -> String {
    env!("CARGO_PKG_VERSION").to_owned()
}

fn round_trip(version: u32, input: RString) -> Result<String, Error> {
    let xml = input.to_string()?;
    crate::transport::round_trip(version, &xml).map_err(|message| {
        Error::new(
            Ruby::get()
                .expect("the magnus init ran")
                .exception_runtime_error(),
            message,
        )
    })
}

fn v3_round_trip(input: RString) -> Result<String, Error> {
    round_trip(3, input)
}

#[cfg(feature = "v4")]
fn v4_round_trip(input: RString) -> Result<String, Error> {
    round_trip(4, input)
}

/// Defines `Mml::Native` on the running Ruby. `rb_define_module` reuses the
/// gem's `Mml` module when it is already defined.
pub fn init(ruby: &Ruby) -> Result<(), Error> {
    let native = ruby.define_module("Mml")?.define_module("Native")?;
    native.define_module_function("abi_version", function!(abi_version, 0))?;
    native.define_module_function("engine_version", function!(engine_version, 0))?;
    native.define_module_function("v3_round_trip", function!(v3_round_trip, 1))?;
    #[cfg(feature = "v4")]
    native.define_module_function("v4_round_trip", function!(v4_round_trip, 1))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn queries_match_the_transport() {
        assert_eq!(super::abi_version(), crate::transport::ABI_VERSION);
        assert!(!super::engine_version().is_empty());
    }
}
