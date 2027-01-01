//! Parallel lines: a base line through two anchors, offset towards a third.

use cvd_indicator_sdk::{DrawingExtend, DrawingKind, DrawingLabel, DrawingTool};

use crate::{line, tool};

/// A base line, an outer line through the pivot and a middle line between them.
pub fn parallel() -> DrawingTool {
    tool(
        "channel",
        "Parallel Channel",
        &["start", "end", "pivot"],
        DrawingKind::Geometry(vec![
            line(0, 0, DrawingExtend::Right, DrawingLabel::Price, "#e11d48", 0),
            line(2, 5000, DrawingExtend::Right, DrawingLabel::None, "#4f46e5", 10),
            line(2, 10000, DrawingExtend::Right, DrawingLabel::Price, "#059669", 10),
        ]),
        "#e11d48",
    )
}

/// Lines on both sides of the base: one opposite the pivot, one through it and
/// one at twice its distance.
pub fn two_sided() -> DrawingTool {
    tool(
        "bilateral",
        "Two-Sided Channel",
        &["start", "end", "pivot"],
        DrawingKind::Geometry(vec![
            line(2, -10000, DrawingExtend::Right, DrawingLabel::None, "#c026d3", 0),
            line(0, 0, DrawingExtend::Right, DrawingLabel::Price, "#e11d48", 0),
            line(2, 10000, DrawingExtend::Right, DrawingLabel::Price, "#059669", 0),
            line(2, 20000, DrawingExtend::Right, DrawingLabel::None, "#0284c7", 0),
        ]),
        "#c026d3",
    )
}
