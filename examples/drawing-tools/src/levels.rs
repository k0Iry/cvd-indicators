//! Price levels measured between two anchors and extended across the chart.

use cvd_indicator_sdk::{DrawingExtend, DrawingKind, DrawingLabel, DrawingTool};

use crate::{level, tool};

/// Five levels from the start price to the end price.
pub fn retracement() -> DrawingTool {
    tool(
        "levels",
        "Fibonacci Retracement",
        &["start", "end"],
        DrawingKind::Geometry(vec![
            level(1, 0, DrawingExtend::Both, DrawingLabel::Both, "#475569", 0),
            level(1, 3820, DrawingExtend::Both, DrawingLabel::Ratio, "#d946ef", 0),
            level(1, 5000, DrawingExtend::Both, DrawingLabel::Both, "#0891b2", 12),
            level(1, 6180, DrawingExtend::Both, DrawingLabel::Ratio, "#7c3aed", 12),
            level(1, 10000, DrawingExtend::Both, DrawingLabel::Both, "#334155", 0),
        ]),
        "#475569",
    )
}

/// The start-end move projected past both of its ends.
pub fn extension() -> DrawingTool {
    tool(
        "extension",
        "Fibonacci Extension",
        &["start", "end"],
        DrawingKind::Geometry(vec![
            level(1, -2360, DrawingExtend::Both, DrawingLabel::Ratio, "#be123c", 0),
            level(1, 0, DrawingExtend::Both, DrawingLabel::Ratio, "#475569", 0),
            level(1, 10000, DrawingExtend::Both, DrawingLabel::Ratio, "#334155", 0),
            level(1, 12720, DrawingExtend::Both, DrawingLabel::Ratio, "#0d9488", 0),
            level(1, 16180, DrawingExtend::Both, DrawingLabel::Ratio, "#7c3aed", 12),
        ]),
        "#be123c",
    )
}

/// Twelve evenly spaced levels, from 0% to 110% of the start-end move.
pub fn ladder() -> DrawingTool {
    let rungs =
        (0..12).map(|step| level(1, step * 1000, DrawingExtend::Both, DrawingLabel::Ratio, "#6366f1", 0)).collect();
    tool("ladder", "12-Level Ladder", &["start", "end"], DrawingKind::Geometry(rungs), "#6366f1")
}
