use super::package;
use cvd_indicator_sdk::abi::STATUS_OK;
use cvd_indicator_sdk::wasm::DrawingGlue;

/// Frozen wire form of the four original tools.
const ORIGINAL: &str = concat!(
    r##"{"id":"horizontal","name":"Horizontal Line","anchors":["price"],"##,
    r##""kind":"horizontal","color":"#2563eb","width":2},"##,
    r##"{"id":"trend","name":"Trend Line","anchors":["start","end"],"##,
    r##""kind":{"geometry":[{"op":"line","from":0,"to":1,"via":0,"bps":0,"##,
    r##""extend":"right","label":"price","color":"#c2410c","width":2,"fill":0}]},"##,
    r##""color":"#c2410c","width":2},"##,
    r##"{"id":"levels","name":"Fibonacci Retracement","anchors":["start","end"],"##,
    r##""kind":{"geometry":["##,
    r##"{"op":"level","from":0,"to":1,"via":0,"bps":0,"extend":"both","##,
    r##""label":"both","color":"#475569","width":2,"fill":0},"##,
    r##"{"op":"level","from":0,"to":1,"via":0,"bps":3820,"extend":"both","##,
    r##""label":"ratio","color":"#d946ef","width":2,"fill":0},"##,
    r##"{"op":"level","from":0,"to":1,"via":0,"bps":5000,"extend":"both","##,
    r##""label":"both","color":"#0891b2","width":2,"fill":12},"##,
    r##"{"op":"level","from":0,"to":1,"via":0,"bps":6180,"extend":"both","##,
    r##""label":"ratio","color":"#7c3aed","width":2,"fill":12},"##,
    r##"{"op":"level","from":0,"to":1,"via":0,"bps":10000,"extend":"both","##,
    r##""label":"both","color":"#334155","width":2,"fill":0}]},"##,
    r##""color":"#475569","width":2},"##,
    r##"{"id":"channel","name":"Parallel Channel","##,
    r##""anchors":["start","end","pivot"],"kind":{"geometry":["##,
    r##"{"op":"line","from":0,"to":1,"via":0,"bps":0,"extend":"right","##,
    r##""label":"price","color":"#e11d48","width":2,"fill":0},"##,
    r##"{"op":"line","from":0,"to":1,"via":2,"bps":5000,"extend":"right","##,
    r##""label":"none","color":"#4f46e5","width":2,"fill":10},"##,
    r##"{"op":"line","from":0,"to":1,"via":2,"bps":10000,"extend":"right","##,
    r##""label":"price","color":"#059669","width":2,"fill":10}]},"##,
    r##""color":"#e11d48","width":2}"##,
);

/// Op, [from, to, via], bps, extend, label, color, fill.
type Part = (&'static str, [u8; 3], i32, &'static str, &'static str, &'static str, u8);

/// Expected wire form of a geometry tool, written independently of the package.
fn wire(id: &str, name: &str, anchors: &[&str], parts: &[Part]) -> String {
    let anchors = anchors.join(r#"",""#);
    let color = parts[0].5;
    let parts: Vec<String> = parts
        .iter()
        .map(|(op, [from, to, via], bps, extend, label, color, fill)| {
            format!(
                r##"{{"op":"{op}","from":{from},"to":{to},"via":{via},"bps":{bps},"extend":"{extend}","label":"{label}","color":"{color}","width":2,"fill":{fill}}}"##
            )
        })
        .collect();
    let parts = parts.join(",");
    format!(
        r##"{{"id":"{id}","name":"{name}","anchors":["{anchors}"],"kind":{{"geometry":[{parts}]}},"color":"{color}","width":2}}"##
    )
}

#[test]
fn describes_the_exact_wire_package() {
    let ladder: Vec<Part> = (0..12).map(|i| ("level", [0, 1, 0], i * 1000, "both", "ratio", "#6366f1", 0)).collect();
    let added = [
        wire(
            "risk_reward",
            "Risk Reward",
            &["entry", "target", "stop"],
            &[
                ("level", [0, 1, 0], 0, "none", "price", "#64748b", 0),
                ("level", [0, 1, 0], 10000, "none", "price", "#16a34a", 14),
                ("level", [0, 2, 0], 0, "none", "none", "#64748b", 0),
                ("level", [0, 2, 0], 10000, "none", "price", "#dc2626", 14),
            ],
        ),
        wire(
            "range_box",
            "Range Box",
            &["start", "end"],
            &[
                ("level", [0, 1, 0], 0, "none", "price", "#9333ea", 0),
                ("level", [0, 1, 0], 10000, "none", "price", "#0d9488", 12),
                ("line", [0, 1, 0], 0, "none", "none", "#d97706", 0),
            ],
        ),
        wire(
            "extension",
            "Fibonacci Extension",
            &["start", "end"],
            &[
                ("level", [0, 1, 0], -2360, "both", "ratio", "#be123c", 0),
                ("level", [0, 1, 0], 0, "both", "ratio", "#475569", 0),
                ("level", [0, 1, 0], 10000, "both", "ratio", "#334155", 0),
                ("level", [0, 1, 0], 12720, "both", "ratio", "#0d9488", 0),
                ("level", [0, 1, 0], 16180, "both", "ratio", "#7c3aed", 12),
            ],
        ),
        wire(
            "bilateral",
            "Two-Sided Channel",
            &["start", "end", "pivot"],
            &[
                ("line", [0, 1, 2], -10000, "right", "none", "#c026d3", 0),
                ("line", [0, 1, 0], 0, "right", "price", "#e11d48", 0),
                ("line", [0, 1, 2], 10000, "right", "price", "#059669", 0),
                ("line", [0, 1, 2], 20000, "right", "none", "#0284c7", 0),
            ],
        ),
        wire("ladder", "12-Level Ladder", &["start", "end"], &ladder),
    ]
    .join(",");
    let expected = format!(
        r##"{{"id":"drawing_tools","name":"Drawing Tools","version":"1.2.0","abi":1,"tools":[{ORIGINAL},{added}]}}"##
    );

    let mut glue = DrawingGlue::new(package);
    assert_eq!(glue.describe(), STATUS_OK);
    assert_eq!(std::str::from_utf8(glue.result()).unwrap(), expected);
    assert_eq!(glue.create(b"{}"), STATUS_OK);
}
