//! Declarative drawing tools. The module only describes its tools; the host
//! places the anchors and draws, so nothing here runs per drawing.
//!
//! To customize a tool, edit its positions, labels, colors and fills.

mod channels;
mod levels;
mod zones;

use cvd_indicator_sdk::wasm::WASM_ABI_VERSION;
use cvd_indicator_sdk::{
    DrawingExtend, DrawingKind, DrawingLabel, DrawingOp, DrawingPackage, DrawingPart, DrawingTool,
};

fn tool(id: &str, name: &str, anchors: &[&str], kind: DrawingKind, color: &str) -> DrawingTool {
    DrawingTool {
        id: id.into(),
        name: name.into(),
        anchors: anchors.iter().map(|a| a.to_string()).collect(),
        kind,
        color: color.into(),
        width: 2,
    }
}

/// A level `bps` / 10000 of the way from the first anchor's price to anchor `to`.
/// A nonzero `fill` shades back to the previous part at that opacity percent.
fn level(to: u8, bps: i32, extend: DrawingExtend, label: DrawingLabel, color: &str, fill: u8) -> DrawingPart {
    DrawingPart { op: DrawingOp::Level, from: 0, to, via: 0, bps, extend, label, color: color.into(), width: 2, fill }
}

/// A line through the first two anchors, shifted `bps` / 10000 of the way to
/// anchor `via`. Use 0 for both to connect the anchors directly.
/// A nonzero `fill` shades back to the previous part at that opacity percent.
fn line(via: u8, bps: i32, extend: DrawingExtend, label: DrawingLabel, color: &str, fill: u8) -> DrawingPart {
    DrawingPart { op: DrawingOp::Line, from: 0, to: 1, via, bps, extend, label, color: color.into(), width: 2, fill }
}

/// One line from the first anchor through the second, continued to the right.
fn trend_line() -> DrawingTool {
    let ray = line(0, 0, DrawingExtend::Right, DrawingLabel::Price, "#c2410c", 0);
    tool("trend", "Trend Line", &["start", "end"], DrawingKind::Geometry(vec![ray]), "#c2410c")
}

pub fn package() -> DrawingPackage {
    DrawingPackage {
        id: "drawing_tools".into(),
        name: "Drawing Tools".into(),
        version: env!("CARGO_PKG_VERSION").into(),
        abi: WASM_ABI_VERSION,
        tools: vec![
            tool("horizontal", "Horizontal Line", &["price"], DrawingKind::Horizontal, "#2563eb"),
            trend_line(),
            levels::retracement(),
            channels::parallel(),
            zones::risk_reward(),
            zones::range_box(),
            levels::extension(),
            channels::two_sided(),
            levels::ladder(),
        ],
    }
}

cvd_indicator_sdk::export_drawing_tools!(package);

#[cfg(test)]
mod tests;
