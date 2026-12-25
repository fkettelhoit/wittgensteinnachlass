use crate::parse::{CoverData, Paragraph};
use std::collections::HashSet;

const WIDTH: f64 = 1600.0;
const HEIGHT: f64 = 2400.0;
const CELL: f64 = 32.0;
const COLS: usize = (WIDTH / CELL) as usize;
const ROWS: usize = (HEIGHT / CELL) as usize;

const TITLE_FONT_SIZE: f64 = 132.0;
const TITLE_ROW: usize = 28; // 920px / 33 ≈ 28
const TITLE_COL: usize = 3;
const TITLE_LINE_STEP: usize = 4; // 4×35=140px per word line

/// The line below the title on the covers of the Genetic texts.
pub const GENETIC: &str = "Genetic text";
const GENETIC_FONT_SIZE: f64 = 72.0;
const GENETIC_ROWS: usize = 3; // 3×32 = 96px below the title's last line

const BRANDING_FONT_SIZE: f64 = TITLE_FONT_SIZE;
const BRANDING_ROW: usize = 7; // 240px / 35 ≈ 7

// Colors from site stylesheet (:root variables)
const COLOR_HEADING: &str = "#000"; // --color-heading
const COLOR_TEXT: &str = "#444"; // --color-text
const COLOR_MARGIN: &str = "#bbb"; // --color-margin

/// The intended fill colour for a text group, identified by its `aria-label`. Some Inkscape
/// versions (e.g. 1.1 on CI) drop the source `fill` during text-to-path, so the covers tool
/// re-applies it from here. The branding lines (see `render_text_svg`) use the margin colour;
/// the title uses the heading colour. Only the branding's exact labels count, so that a title
/// line that happens to start with "Wittgenstein" stays in the heading colour.
pub fn text_group_fill(aria_label: &str) -> &'static str {
    if aria_label == "Writings" || aria_label == "Wittgenstein\u{2019}s" {
        COLOR_MARGIN
    } else {
        COLOR_HEADING
    }
}

const CIRCLE_FILL: &str = "#fbcba4"; // color for filled circles
const BORDER_CIRCLE_R: f64 = 4.0;
const CIRCLE_STROKE_WIDTH: f64 = 6.0;

/// Approximate width of a character in SangBleu Empire Bold at title size.
const CHAR_WIDTH_RATIO: f64 = 0.57;

/// Generate a minimal SVG containing only the text elements and font references, with
/// `genetic` also the line for the cover of the Genetic text.
/// This SVG is meant to be processed by Inkscape's --export-text-to-path.
pub fn render_text_svg(
    title: &str,
    genetic: bool,
    font_bold_path: &str,
    font_regular_path: &str,
    embed_font_face: bool,
) -> String {
    let words = title_lines(title);

    let mut svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{WIDTH}" height="{HEIGHT}" viewBox="0 0 {WIDTH} {HEIGHT}">
"#
    );

    // Embed the fonts via @font-face for renderers that honour `src: url(file://…)`
    // (e.g. macOS Inkscape). On headless Linux, Inkscape rejects this rule ("font face
    // rule limited support") and resolving by family name via fontconfig is required —
    // and a failing @font-face for the same family shadows the fontconfig font, so it
    // must be omitted there (the fonts are registered with fontconfig instead).
    if embed_font_face {
        svg.push_str(&format!(
            r#"<style>
  @font-face {{
    font-family: "SangBleu Empire";
    src: url("file://{font_bold_path}") format("truetype");
    font-weight: 700;
    font-style: normal;
  }}
  @font-face {{
    font-family: "SangBleu Empire";
    src: url("file://{font_regular_path}") format("truetype");
    font-weight: 400;
    font-style: normal;
  }}
</style>
"#
        ));
    }

    // Title text
    let x = TITLE_COL as f64 * CELL;
    let mut y = TITLE_ROW as f64 * CELL + TITLE_FONT_SIZE * 0.85;
    for word in &words {
        let escaped = xml_escape(word);
        svg.push_str(&format!(
            r#"<g aria-label="{escaped}"><text x="{x}" y="{y:.0}" font-family="SangBleu Empire, TeX Gyre Pagella, serif" font-size="{TITLE_FONT_SIZE}" font-weight="700" fill="{COLOR_HEADING}">{escaped}</text></g>
"#,
        ));
        y += TITLE_LINE_STEP as f64 * CELL;
    }
    if genetic {
        let y = y - (TITLE_LINE_STEP - GENETIC_ROWS) as f64 * CELL;
        svg.push_str(&format!(
            r#"<g aria-label="{GENETIC}"><text x="{x}" y="{y:.0}" font-family="SangBleu Empire, TeX Gyre Pagella, serif" font-size="{GENETIC_FONT_SIZE}" font-weight="400" fill="{COLOR_HEADING}">{GENETIC}</text></g>
"#,
        ));
    }

    // Branding text
    let brand_x = TITLE_COL as f64 * CELL;
    let brand_y = BRANDING_ROW as f64 * CELL + BRANDING_FONT_SIZE * 0.85;
    svg.push_str(&format!(
        r#"<g aria-label="Wittgenstein&#x2019;s"><text x="{brand_x}" y="{brand_y:.0}" font-family="SangBleu Empire, TeX Gyre Pagella, serif" font-size="{BRANDING_FONT_SIZE}" font-weight="400" fill="{COLOR_MARGIN}">Wittgenstein&#x2019;s</text></g>
"#
    ));
    let brand_y2 = brand_y + BRANDING_FONT_SIZE * 1.1;
    svg.push_str(&format!(
        r#"<g aria-label="Writings"><text x="{brand_x}" y="{brand_y2:.0}" font-family="SangBleu Empire, TeX Gyre Pagella, serif" font-size="{BRANDING_FONT_SIZE}" font-weight="400" fill="{COLOR_MARGIN}">Writings</text></g>
"#
    ));

    svg.push_str("</svg>\n");
    svg
}

/// Returns (svg_string, paragraphs_placed).
/// `text_paths` contains pre-rendered <g aria-label="..."><path .../></g> groups
/// extracted from Inkscape's text-to-path output. The cover of a Genetic text (`genetic`)
/// has the same circles, which leave room for its line below the title.
pub fn render_cover(data: &CoverData, text_paths: &str, genetic: bool) -> (String, usize) {
    let mut svg_bg = Circles::default(); // halos (behind everything)
    let mut svg_fg = Circles::default(); // circles

    let words = title_lines(&data.title);

    // Build title cell occupation map (with fuzzy margin)
    let title_cells = compute_title_cells(&words, genetic);

    // Branding area
    let branding_cells = compute_branding_cells(data.subtitle.is_some());

    // Walk grid left-to-right, top-to-bottom. For each position that isn't
    // excluded (title, branding), place the next paragraph's circle.
    // This preserves reading order — the cover is a sequential visualization
    // of the remarks in the text. Empty positions get border-style circles.
    let mut para_iter = data.paragraphs.iter().peekable();
    let mut placed = 0;

    let mut skipped = 0;
    for row in 0..ROWS {
        for col in 0..COLS {
            if title_cells.contains(&(row, col)) || branding_cells.contains(&(row, col)) {
                skipped += 1;
            }
        }
    }

    let total_lines = (data.paragraphs.len() + skipped) / COLS;
    let start_row = ROWS.saturating_sub(total_lines) / 2;

    for row in 0..ROWS {
        for col in 0..COLS {
            if title_cells.contains(&(row, col)) || branding_cells.contains(&(row, col)) {
                continue;
            }

            let cx = col as f64 * CELL + CELL / 2.0;
            let cy = row as f64 * CELL + CELL / 2.0;

            if row >= start_row {
                if let Some(para) = para_iter.next() {
                    let r = circle_radius(para.len);
                    let (class, has_halo) = circle_class(para);

                    if has_halo {
                        svg_bg.push(cx, cy, r + 5.0, "h");
                    }

                    svg_fg.push(cx, cy, r, class);
                    placed += 1;
                    continue;
                }
            }
            // Fill remaining positions with border-style circles
            svg_fg.push(cx, cy, BORDER_CIRCLE_R, "b");
        }
    }
    let (svg_bg, svg_fg) = (svg_bg.finish(), svg_fg.finish());

    // Assemble SVG
    let mut svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{WIDTH}" height="{HEIGHT}" viewBox="0 0 {WIDTH} {HEIGHT}">
<style>
.h{{fill:{CIRCLE_FILL};stroke:{CIRCLE_FILL};stroke-width:6}}
.f{{fill:{CIRCLE_FILL};stroke:{COLOR_TEXT};stroke-width:6}}
.s{{fill:{COLOR_TEXT};stroke:{COLOR_TEXT};stroke-width:6}}
.o{{fill:none;stroke:{COLOR_TEXT};stroke-width:{CIRCLE_STROKE_WIDTH}}}
.b{{fill:none;stroke:{COLOR_TEXT};stroke-width:2}}
</style>
<rect width="100%" height="100%" fill="white"/>
"#
    );

    svg.push_str(&svg_bg);
    svg.push_str(&svg_fg);
    svg.push_str(text_paths);
    svg.push_str("</svg>\n");
    (svg, placed)
}

/// The circles of a cover, drawn as a few <path>s rather than a <circle> each: a run of
/// consecutive circles of the same class is one path, each circle in it two arcs. This
/// keeps the order they are painted in (where circles overlap) while sparing the browser
/// thousands of elements per cover to parse and lay out, which on the home page (with
/// some 30 covers) blocked the main thread for hundreds of milliseconds on slower machines.
#[derive(Default)]
struct Circles {
    svg: String,
    class: &'static str,
    d: String,
}

impl Circles {
    /// Adds a circle, its radius rounded to 0.1.
    fn push(&mut self, cx: f64, cy: f64, r: f64, class: &'static str) {
        if class != self.class {
            self.flush();
            self.class = class;
        }
        let r = (r * 10.0).round() / 10.0;
        let (x, r, d) = (num(cx - r), num(r), num(2.0 * r));
        self.d.push_str(&format!(
            "M{x} {}a{r} {r} 0 1 0 {d} 0a{r} {r} 0 1 0 -{d} 0",
            num(cy)
        ));
    }

    fn flush(&mut self) {
        if !self.d.is_empty() {
            self.svg.push_str(&format!("<path class=\"{}\" d=\"{}\"/>\n", self.class, self.d));
            self.d.clear();
        }
    }

    fn finish(mut self) -> String {
        self.flush();
        self.svg
    }
}

/// A coordinate to one decimal, without a trailing ".0".
fn num(x: f64) -> String {
    let s = format!("{x:.1}");
    match s.strip_suffix(".0") {
        Some(int) if int != "-0" => int.to_string(),
        Some(_) => "0".to_string(),
        None => s,
    }
}

/// Circle radius based on paragraph length, capped to stay within cell.
fn circle_radius(len: usize) -> f64 {
    let r = (len as f64 + 1.0).ln().powi(2) / 4.0;
    r.min(CELL * 0.42) // cap at ~17px
}

/// The widest a title line may be, in grid cells (of 50): wide enough for a short word or
/// two next to a long one ("über die Farben", "Letzte Schriften"), narrow enough to leave
/// a band of circles to the right of the title.
const TITLE_MAX_COLS: f64 = 38.0;

/// Short words that open a line with the word after them rather than end one:
/// articles, prepositions and conjunctions (German and English).
const PARTICLES: &[&str] = &[
    "a", "am", "an", "and", "auf", "by", "das", "dem", "den", "der", "des", "die", "ein",
    "eine", "for", "für", "im", "in", "mit", "of", "on", "the", "to", "und", "vom", "von",
    "zu", "zum", "zur", "über",
];

fn is_particle(word: &str) -> bool {
    PARTICLES.contains(&word.to_lowercase().as_str())
}

/// Split the title into its lines on the cover.
///
/// A spaced en dash separates the work from its part ("… der Mathematik – I App III"): it
/// is dropped and the part starts a line of its own (an unspaced one, as in "1914–1916",
/// is kept). Otherwise the lines are filled up to `TITLE_MAX_COLS`, where a short word
/// (`PARTICLES`) keeps to the word after it, so that it opens a line ("über die" /
/// "Grundlagen" / "der Mathematik") and never ends one, unless the two together are too
/// wide for any line. Long hyphenated words break after their hyphens
/// ("Logico-" / "Philosophicus"), document ids ("Ms-101") don't.
fn title_lines(title: &str) -> Vec<String> {
    let mut lines = Vec::new();
    for part in title.split(" \u{2013} ") {
        // Pieces of words, each with whether it follows the previous one without a space.
        let mut pieces: Vec<(&str, bool)> = Vec::new();
        for word in part.split_whitespace() {
            if word.chars().count() > 10 && word.contains('-') {
                let mut start = 0;
                for (i, c) in word.char_indices() {
                    if c == '-' && i + 1 < word.len() {
                        pieces.push((&word[start..=i], start > 0));
                        start = i + 1;
                    }
                }
                pieces.push((&word[start..], start > 0));
            } else {
                pieces.push((word, false));
            }
        }

        // Units that are kept on one line where possible: a run of particles together
        // with the word after it.
        let mut units: Vec<Vec<(&str, bool)>> = Vec::new();
        let mut pending: Vec<(&str, bool)> = Vec::new();
        for piece in pieces {
            pending.push(piece);
            if !is_particle(piece.0) {
                units.push(std::mem::take(&mut pending));
            }
        }
        if !pending.is_empty() {
            units.push(pending);
        }

        let mut line = String::new();
        for unit in units {
            let text = join_pieces(&unit);
            let joined = if line.is_empty() {
                text.clone()
            } else if unit[0].1 {
                format!("{line}{text}")
            } else {
                format!("{line} {text}")
            };
            if text_cols(&joined) <= TITLE_MAX_COLS {
                line = joined;
                continue;
            }
            if !line.is_empty() {
                lines.push(std::mem::take(&mut line));
            }
            if text_cols(&text) <= TITLE_MAX_COLS || unit.len() == 1 {
                line = text;
            } else {
                // Too wide even for a line of its own: the particles, then the word.
                let (word, particles) = unit.split_last().unwrap();
                lines.push(join_pieces(particles));
                line = word.0.to_string();
            }
        }
        if !line.is_empty() {
            lines.push(line);
        }
    }
    lines
}

fn join_pieces(pieces: &[(&str, bool)]) -> String {
    let mut s = String::new();
    for (i, (text, attached)) in pieces.iter().enumerate() {
        if i > 0 && !attached {
            s.push(' ');
        }
        s.push_str(text);
    }
    s
}

/// Approximate width of a title line in grid cells (SangBleu Empire Bold at title size).
fn text_cols(text: &str) -> f64 {
    let cols_per_char = (CHAR_WIDTH_RATIO * TITLE_FONT_SIZE) / CELL;
    text.chars()
        .map(|c| match c {
            'i' | 'l' | '-' | '1' | ' ' | '.' | ',' => 0.5,
            'T' => 1.0,
            'm' | 'w' => 1.2,
            c if c.is_uppercase() => 1.2,
            _ => 1.0,
        })
        .map(|w| w * cols_per_char)
        .sum()
}

/// Compute which grid cells the title text occupies (with margins), and with `genetic` the
/// line below it.
fn compute_title_cells(words: &[String], genetic: bool) -> HashSet<(usize, usize)> {
    let mut cells = HashSet::new();
    if genetic {
        let row = TITLE_ROW + words.len() * TITLE_LINE_STEP;
        let cols = (text_cols(GENETIC) * GENETIC_FONT_SIZE / TITLE_FONT_SIZE).ceil() as usize + 1;
        for r in row..=row + GENETIC_ROWS {
            for c in TITLE_COL - 1..=TITLE_COL + cols {
                cells.insert((r, c));
            }
        }
    }
    for (i, word) in words.iter().enumerate() {
        let row = TITLE_ROW + i * TITLE_LINE_STEP;
        let word_cols = text_cols(word).ceil() as usize + 1;

        // Mark cells with 1-cell margin around each word line
        for r in row.saturating_sub(1)..=(row + TITLE_LINE_STEP).min(ROWS - 1) {
            for c in TITLE_COL.saturating_sub(1)..=(TITLE_COL + word_cols + 1).min(COLS - 1) {
                cells.insert((r, c));
            }
        }
    }
    cells
}

/// Compute cells reserved for the branding text in the top-left.
/// Each line gets its own width, with a margin row below "Writings".
fn compute_branding_cells(_has_subtitle: bool) -> HashSet<(usize, usize)> {
    let mut cells = HashSet::new();
    let line1_end = 30 + TITLE_COL;
    let line2_end = 19 + TITLE_COL;

    let start_col = TITLE_COL.saturating_sub(1);
    let r0 = BRANDING_ROW; // first line starts here

    // "Wittgenstein\u2019s" text + bottom margin (one extra row above for top padding)
    for r in (r0.saturating_sub(1))..(r0 + 5) {
        for c in start_col..line1_end.min(COLS) {
            cells.insert((r, c));
        }
    }
    // "Writings" text (starts ~4 rows after first line)
    let r1 = r0 + 4;
    for r in r1..(r1 + 6) {
        for c in start_col..line2_end.min(COLS) {
            cells.insert((r, c));
        }
    }
    cells
}

/// Determine circle CSS class based on paragraph content.
/// Returns (class_name, has_halo).
fn circle_class(para: &Paragraph) -> (&'static str, bool) {
    if para.question_marks <= para.periods && para.periods > 0 {
        ("f", true) // filled with halo
    } else if para.has_bold {
        ("s", false) // solid dark
    } else {
        ("o", false) // hollow/open
    }
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(title: &str) -> String {
        title_lines(title).join(" / ")
    }

    #[test]
    fn title_lines_keep_short_words_with_the_next_and_parts_apart() {
        assert_eq!(lines("Tagebücher 1914–1916"), "Tagebücher / 1914–1916");
        assert_eq!(
            lines("Bemerkungen über die Grundlagen der Mathematik – I App III"),
            "Bemerkungen / über die / Grundlagen / der Mathematik / I App III"
        );
        assert_eq!(
            lines("Letzte Schriften über die Philosophie der Psychologie – II MS 169"),
            "Letzte Schriften / über die / Philosophie / der Psychologie / II MS 169"
        );
        assert_eq!(lines("Bemerkungen über die Farben"), "Bemerkungen / über die Farben");
        assert_eq!(lines("Tractatus Logico-Philosophicus"), "Tractatus Logico- / Philosophicus");
        assert_eq!(lines("Ms-101"), "Ms-101");
    }
}
