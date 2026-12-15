//! Lays a Script out as a vertical stack of text galleys for the Prompter window.

use std::sync::Arc;

use eframe::egui::{self, Galley};

use crate::script::Block;

/// Visual settings the layout depends on.
#[derive(Debug, Clone, Copy)]
pub struct TextStyle {
    pub font_size: f32,
    pub color: egui::Color32,
}

/// One laid-out block and its top edge, relative to the top of the Script.
pub struct Placed {
    pub top: f32,
    pub galley: Arc<Galley>,
}

/// The whole Script, laid out at one width.
pub struct ScriptLayout {
    pub blocks: Vec<Placed>,
    /// The scroll offset that puts the last line on the Reading line.
    pub end_offset: f32,
}

impl ScriptLayout {
    pub fn build(
        painter: &egui::Painter,
        blocks: &[Block],
        style: TextStyle,
        wrap_width: f32,
    ) -> Self {
        let gap = style.font_size * 0.6;
        let mut placed = Vec::with_capacity(blocks.len());
        let mut top = 0.0;
        let mut end_offset = 0.0;
        for block in blocks {
            let galley = layout_block(painter, block, style, wrap_width);
            if let Some(last_row) = galley.rows.last() {
                end_offset = top + last_row.rect().top();
            }
            let height = galley.size().y;
            placed.push(Placed { top, galley });
            top += height + gap;
        }
        Self {
            blocks: placed,
            end_offset,
        }
    }
}

fn layout_block(
    painter: &egui::Painter,
    block: &Block,
    style: TextStyle,
    wrap_width: f32,
) -> Arc<Galley> {
    match block {
        Block::Paragraph(text) => painter.layout(
            text.clone(),
            egui::FontId::proportional(style.font_size),
            style.color,
            wrap_width,
        ),
    }
}
