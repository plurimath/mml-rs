//! The binding transport: the parse-and-serialize round trip both hosts
//! call, on a dedicated thread with a large stack (the XML codecs recurse
//! per document nesting level, and a stack overflow inside a magnus/PyO3
//! call aborts the host). wasm has no thread support and runs inline.

pub const ABI_VERSION: u32 = 1;

/// Parse +input+ at +version+ and serialize it back through the Ruby gem's
/// XML conventions; a refusal carries the codec's message.
pub fn round_trip(version: u32, xml: &str) -> Result<String, String> {
    #[cfg(target_arch = "wasm32")]
    return round_trip_inline(version, xml);
    #[cfg(not(target_arch = "wasm32"))]
    {
        let xml = xml.to_owned();
        let handle = std::thread::Builder::new()
            .stack_size(256 * 1024 * 1024)
            .spawn(move || round_trip_inline(version, &xml))
            .map_err(|e| format!("cannot start the parse worker: {e}"))?;
        match handle.join() {
            Ok(reply) => reply,
            Err(_) => Err("the parse worker panicked".to_string()),
        }
    }
}

fn round_trip_inline(version: u32, xml: &str) -> Result<String, String> {
    match version {
        3 => crate::v3::from_xml(xml.as_bytes())
            .and_then(|math| crate::v3::to_xml(&math))
            .map_err(|e| e.to_string()),
        #[cfg(feature = "v4")]
        4 => crate::v4::from_xml(xml.as_bytes())
            .and_then(|math| crate::v4::to_xml(&math))
            .map_err(|e| e.to_string()),
        other => Err(format!("unsupported MathML version {other}")),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_v3_document_round_trips_to_the_gem_conventions() {
        let xml = "<math><mi>x</mi></math>";
        let reply = super::round_trip(3, xml).expect("round trip");
        assert!(reply.contains("xmlns"), "{reply}");
        let refused = super::round_trip(3, "<math><mi>");
        assert!(refused.is_err());
        assert!(super::round_trip(9, xml).is_err());
    }
}
