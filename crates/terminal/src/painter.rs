use gpui_kit::{
    App, Bounds, Font, FontStyle, FontWeight, Hsla, Pixels, SharedString, TextAlign, TextRun,
    UnderlineStyle, Window, fill, font, point, px, size,
};

/// A single styled horizontal span on a terminal row.
#[derive(Clone)]
pub(crate) struct PaintedSpan {
    pub text: String,
    pub col_start: u16,
    pub cell_count: u16,
    pub fg: Hsla,
    pub bg: Option<Hsla>,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
}

/// Pre-extracted row data ready for direct GPU painting.
#[derive(Clone)]
pub(crate) struct PaintedRow {
    pub row_index: u16,
    pub spans: Vec<PaintedSpan>,
}

/// Measures the exact monospace advance width of `'M'` for the given font family and size.
pub(crate) fn measure_monospace_cell_width(
    font_family: &str,
    font_size: f32,
    window: &Window,
) -> f32 {
    let base_font = font(font_family.to_string());
    let run = TextRun {
        len: 1,
        font: base_font,
        color: Hsla::default(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let shaped = window
        .text_system()
        .shape_line("M".into(), px(font_size), &[run], None);
    f32::from(shaped.width).max(6.0)
}

fn sanitize_for_single_line(input: &str) -> String {
    if !input.chars().any(|c| c == '\n' || c == '\r' || c == '\0') {
        return input.to_string();
    }
    input
        .chars()
        .map(|c| {
            if c == '\n' || c == '\r' || c == '\0' {
                ' '
            } else {
                c
            }
        })
        .collect()
}

/// Paints all terminal rows directly into the window using `paint_quad` + `shape_line`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_terminal_rows(
    origin: gpui_kit::Point<Pixels>,
    rows: &[PaintedRow],
    font_family: &SharedString,
    font_size: f32,
    cell_width: f32,
    cell_height: f32,
    window: &mut Window,
    cx: &mut App,
) {
    let base_font = font(font_family.clone());
    let bold_font = Font {
        weight: FontWeight::BOLD,
        ..base_font.clone()
    };
    let italic_font = Font {
        style: FontStyle::Italic,
        ..base_font.clone()
    };
    let bold_italic_font = Font {
        weight: FontWeight::BOLD,
        style: FontStyle::Italic,
        ..base_font.clone()
    };

    let font_px = px(font_size);
    let cell_w_px = px(cell_width);
    let line_h_px = px(cell_height);
    let ox = f32::from(origin.x);
    let oy = f32::from(origin.y);

    for row in rows {
        let row_y = px(oy + row.row_index as f32 * cell_height);

        // 1. Paint background quads for cells with non-default backgrounds, selection, search, or cursor
        for span in &row.spans {
            if let Some(bg) = span.bg {
                let x = px(ox + span.col_start as f32 * cell_width);
                let w = px(span.cell_count as f32 * cell_width);
                window.paint_quad(fill(
                    Bounds {
                        origin: point(x, row_y),
                        size: size(w, line_h_px),
                    },
                    bg,
                ));
            }
        }

        // 2. Shape and paint the entire row in a single `shape_line` call
        let mut line_text = String::new();
        let mut runs: Vec<TextRun> = Vec::with_capacity(row.spans.len());

        for span in &row.spans {
            let clean = sanitize_for_single_line(&span.text);
            if clean.is_empty() {
                continue;
            }
            let run_font = match (span.bold, span.italic) {
                (true, true) => bold_italic_font.clone(),
                (true, false) => bold_font.clone(),
                (false, true) => italic_font.clone(),
                (false, false) => base_font.clone(),
            };
            let underline = span.underline.then_some(UnderlineStyle {
                color: Some(span.fg),
                thickness: px(1.0),
                wavy: false,
            });
            runs.push(TextRun {
                len: clean.len(),
                font: run_font,
                color: span.fg,
                background_color: None,
                underline,
                strikethrough: None,
            });
            line_text.push_str(&clean);
        }

        if line_text.is_empty() || runs.is_empty() {
            continue;
        }

        let shaped = window.text_system().shape_line(
            SharedString::from(line_text),
            font_px,
            &runs,
            Some(cell_w_px),
        );
        let _ = shaped.paint(
            point(origin.x, row_y),
            line_h_px,
            TextAlign::Left,
            None,
            window,
            cx,
        );
    }
}
