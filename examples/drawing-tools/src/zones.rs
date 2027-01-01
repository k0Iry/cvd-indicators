//! Finite shaded zones that end at their anchors.

use cvd_indicator_sdk::{DrawingExtend, DrawingKind, DrawingLabel, DrawingTool};

use crate::{level, line, tool};

/// Two zones sharing the entry price. Each spans its own candles, so the target
/// and the stop can end at different times.
pub fn risk_reward() -> DrawingTool {
    tool(
        "risk_reward",
        "Risk Reward",
        &["entry", "target", "stop"],
        DrawingKind::Geometry(vec![
            level(1, 0, DrawingExtend::None, DrawingLabel::Price, "#64748b", 0),
            level(1, 10000, DrawingExtend::None, DrawingLabel::Price, "#16a34a", 14),
            level(2, 0, DrawingExtend::None, DrawingLabel::None, "#64748b", 0),
            level(2, 10000, DrawingExtend::None, DrawingLabel::Price, "#dc2626", 14),
        ]),
        "#64748b",
    )
}

/// The price range between two anchors, with a diagonal from start to end.
pub fn range_box() -> DrawingTool {
    tool(
        "range_box",
        "Range Box",
        &["start", "end"],
        DrawingKind::Geometry(vec![
            level(1, 0, DrawingExtend::None, DrawingLabel::Price, "#9333ea", 0),
            level(1, 10000, DrawingExtend::None, DrawingLabel::Price, "#0d9488", 12),
            line(0, 0, DrawingExtend::None, DrawingLabel::None, "#d97706", 0),
        ]),
        "#9333ea",
    )
}
