use std::fs;
use std::path::Path;

/// Build the CSS stylesheet with font references via file:// URLs.
pub fn build_css(font_dir: &Path, heading_font_dir: &Path, transcription_css: &Path) -> String {
    let shared_css = fs::read_to_string(transcription_css).unwrap_or_else(|e| {
        panic!(
            "Failed to read transcription CSS at {}: {}",
            transcription_css.display(),
            e
        )
    });
    let font_dir = fs::canonicalize(font_dir).expect("Failed to resolve font directory path");
    let heading_font_dir =
        fs::canonicalize(heading_font_dir).expect("Failed to resolve heading font directory path");
    let font_url = |dir: &Path, name: &str| -> String {
        let p = dir.join(name);
        format!("file://{}", p.display())
    };

    let regular = font_url(&font_dir, "texgyrepagella-regular.otf");
    let italic = font_url(&font_dir, "texgyrepagella-italic.otf");
    let bold = font_url(&font_dir, "texgyrepagella-bold.otf");
    let bold_italic = font_url(&font_dir, "texgyrepagella-bolditalic.otf");
    let math = font_url(&font_dir, "texgyrepagella-math.otf");

    let sbe_regular = font_url(&heading_font_dir, "SangBleuEmpire-Regular-WebS.woff2");
    let sbe_medium = font_url(&heading_font_dir, "SangBleuEmpire-Medium-WebS.woff2");
    let sbe_bold = font_url(&heading_font_dir, "SangBleuEmpire-Bold-WebS.woff2");
    let sbe_black = font_url(&heading_font_dir, "SangBleuEmpire-Black-WebS.woff2");

    format!(
        r#"
@font-face {{
  font-family: "TeX Gyre Pagella";
  src: url("{regular}") format("opentype");
  font-weight: 400;
  font-style: normal;
}}
@font-face {{
  font-family: "TeX Gyre Pagella";
  src: url("{italic}") format("opentype");
  font-weight: 400;
  font-style: italic;
}}
@font-face {{
  font-family: "TeX Gyre Pagella";
  src: url("{bold}") format("opentype");
  font-weight: 700;
  font-style: normal;
}}
@font-face {{
  font-family: "TeX Gyre Pagella";
  src: url("{bold_italic}") format("opentype");
  font-weight: 700;
  font-style: italic;
}}
@font-face {{
  font-family: "TeX Gyre Pagella Math";
  src: url("{math}") format("opentype");
  font-weight: 400;
  font-style: normal;
}}
@font-face {{
  font-family: "SangBleu Empire";
  src: url("{sbe_regular}") format("woff2");
  font-weight: 400;
  font-style: normal;
}}
@font-face {{
  font-family: "SangBleu Empire";
  src: url("{sbe_medium}") format("woff2");
  font-weight: 500;
  font-style: normal;
}}
@font-face {{
  font-family: "SangBleu Empire";
  src: url("{sbe_bold}") format("woff2");
  font-weight: 700;
  font-style: normal;
}}
@font-face {{
  font-family: "SangBleu Empire";
  src: url("{sbe_black}") format("woff2");
  font-weight: 900;
  font-style: normal;
}}

@page {{
  size: 160mm 240mm;
  margin: 25mm 20mm 30mm 31mm;

  @bottom-center {{
    content: counter(page);
    font-family: "TeX Gyre Pagella", serif;
    font-size: 10pt;
    color: #666;
  }}
}}

@page cover {{
  margin: 0;
  @bottom-center {{ content: none; }}
}}

@page blank {{
  @bottom-center {{ content: none; }}
}}

@page title {{
  @bottom-center {{ content: none; }}
}}

.cover-page {{
  page: cover;
  page-break-after: always;
  margin: 0;
  padding: 0;
}}

/* Full-bleed cover, sized with explicit absolute dimensions that match the @page size
   above (and the cover SVG's 2:3 ratio). WeasyPrint 61.x (Ubuntu/CI) renders SVG <img>
   sized via max-width/max-height/object-fit blank, so we set width/height directly — this
   renders identically on 61.x and current WeasyPrint. Keep in sync with @page size. */
.cover-page img {{
  display: block;
  width: 160mm;
  height: 240mm;
}}

.blank-page {{
  page: blank;
  page-break-after: always;
  height: 240mm;
}}

.title-page {{
  page: title;
  page-break-after: always;
  display: flex;
  flex-direction: column;
  justify-content: center;
  height: 180mm;
}}

.title-page h1 {{
  font-family: "SangBleu Empire", "TeX Gyre Pagella", serif;
  font-size: 40pt;
  font-weight: 700;
  text-align: left;
  margin: 0 0 0.4em 0;
  color: #000;
  line-height: 1.05;
  hyphens: none;
}}

/* Below the title of a Genetic text. */
.title-page .text {{
  font-family: "SangBleu Empire", "TeX Gyre Pagella", serif;
  font-size: 22pt;
  font-weight: 400;
  text-align: left;
  color: #000;
  margin: -0.3em 0 1.2em 0;
  line-height: 1.2;
}}

.title-page .author-first {{
  font-family: "SangBleu Empire", "TeX Gyre Pagella", serif;
  font-size: 22pt;
  font-weight: 400;
  text-align: left;
  color: #000;
  margin: 0;
  line-height: 1.2;
}}

.title-page .author-last {{
  font-family: "SangBleu Empire", "TeX Gyre Pagella", serif;
  font-size: 22pt;
  font-weight: 400;
  text-align: left;
  color: #000;
  margin: 0;
  line-height: 1.2;
}}

.content {{
  page-break-before: always;
}}

body {{
  margin: 0;
  padding: 0;
  font-family: "TeX Gyre Pagella", serif;
  font-size: 11pt;
  line-height: 1.6;
  text-align: justify;
  hyphens: auto;
  -webkit-hyphens: auto;
  color: #333;
  orphans: 2;
  widows: 2;
  counter-reset: page;
}}

/* Links, e.g. the references to other remarks, are underlined as on the site. */
a {{
  color: inherit;
  text-decoration: underline 0.05em #bbb;
  text-underline-offset: 0.2em;
}}

h1 {{
  font-family: "SangBleu Empire", "TeX Gyre Pagella", serif;
  font-size: 48pt;
  font-weight: 700;
  text-align: center;
  margin: 2em 0 1em 0;
  page-break-after: avoid;
}}

h2 {{
  font-family: "SangBleu Empire", "TeX Gyre Pagella", serif;
  font-size: 18pt;
  font-weight: 400;
  text-align: center;
  margin: 2em 0 1em 0;
  page-break-before: always;
  page-break-after: avoid;
}}

h3 {{
  float: left;
  clear: left;
  width: 21mm;
  margin-left: -27mm;
  margin-top: 0;
  margin-bottom: 0;
  padding-right: 0;
  font-family: "TeX Gyre Pagella", serif;
  font-size: 11pt;
  font-weight: 400;
  color: #bbb;
  text-align: right;
  line-height: 1.6;
}}

h3 a {{
  color: #bbb;
  text-decoration: none;
}}

/* Leave a gap between composite slip numbers (Ts-212) and the text.
   The longest joined page names (Ts-238) can still need a second line. */
h3 .long-fac {{
  font-size: 8pt;
  overflow-wrap: break-word;
}}

.remark {{
  /* A multi-line page reference can outlast the text beside it. Clear it
     before the next remark so stacked floats cannot displace the page body. */
  clear: left;
  break-inside: avoid;
}}

/* At the end of the book there is no following remark to clear the
   page label. Make room for all its lines before the final page break. */
.content > .remark:last-child::after {{
  content: "";
  display: block;
  clear: left;
}}

p {{
  margin: 0 0 1em 0;
  text-indent: 0;
}}

/* Consecutive remarks Wittgenstein crossed out as a whole (prepare.rs): fine diagonal lines
   behind the text, like the site's. They are an SVG because WeasyPrint rejects the site's
   gradient. The padding lets them reach a little beyond the text at the sides. */
.crossed-run {{
  clear: left; /* start below the page reference of the remark before */
  margin: 0 -2.4pt 1em;
  padding: 0 2.4pt;
  background: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='24' height='24' viewBox='0 0 24 24'%3E%3Cpath d='M-1 9L9 -1M-1 17L17 -1M-1 25L25 -1M7 25L25 7M15 25L25 15' stroke='%23e0e0e0' stroke-width='0.7'/%3E%3C/svg%3E")
    0 0 / 24pt 24pt;
}}

.crossed-run > :last-child,
.crossed-run > .remark:last-child > :last-child,
.crossed-run > .coded:last-child > :last-child,
.crossed-run > .remark:last-child > .coded:last-child > :last-child {{
  margin-bottom: 0;
}}

/* Text Wittgenstein wrote in code (tools/coded.py), like on the site: a tint as wide as the
   lines behind a crossed-out remark, which runs on to the next paragraph or remark in code. */
div.coded > p,
p:has(.fill) {{
  margin: 0 -2.4pt 1em;
  padding: 0 2.4pt;
}}

div.coded > p:has(.joined),
p:has(.fill):has(.joined) {{
  margin-bottom: 0;
  padding-bottom: 1em;
}}

/* Before the next remark, the page reference can be longer than the text: the tint fills the
   space beside it, too. */
.remark:has(.joined):has(+ .remark) {{
  display: flow-root;
  margin: 0 -2.4pt;
  padding: 0 2.4pt;
  background: rgba(128, 128, 128, 0.1);
}}

.remark:has(.joined):has(+ .remark) > .coded > p {{
  margin: 0;
  padding: 0 0 1em;
  background: none;
}}

.remark > p:has(.fill) {{
  background: #fff;
}}

/* A passage within a remark. The tint of successive lines joins up. */
p span.coded {{
  background: #f2f2f2; /* opaque, since successive lines overlap */
  padding: 2.4pt 2.4pt 5pt;
  margin: 0 -2.4pt;
  box-decoration-break: clone;
}}

/* In a remark mostly in code, it fills the lines. They are justified, so that only the last one
   (.rest) needs more, up to the edge of the paragraph, which cuts it off; so does the white of
   the first word in clear after a passage. */
p:has(.fill) {{
  position: relative;
  overflow: hidden;
}}

p span.rest,
p span.clear {{
  background: #f2f2f2;
  padding: 2.4pt 400pt 5pt 0;
  margin-right: -400pt;
}}

p span.clear {{
  background: #fff;
  padding-left: 2.4pt;
  margin-left: -2.4pt;
}}

p:has(.fill) > .joined {{
  position: absolute;
  bottom: 0;
  left: 0;
  right: 0;
  height: 1em;
  background: #f2f2f2;
}}

/* If it is also crossed out, the lines show through the tint, but for the words in clear (one,
   in Ms-126). */
.crossed-run p:has(.fill) {{
  background: rgba(128, 128, 128, 0.1);
}}

.crossed-run p span:is(.fill, .rest),
.crossed-run p:has(.fill) > .joined {{
  background: none;
}}

.crossed-run p span.clear {{
  padding-right: 2.4pt;
  margin-right: -2.4pt;
}}

hr {{
  border: none;
  border-top: 0.5pt solid #000;
  margin: 1.5em 0;
}}

blockquote {{
  margin: 0 0 1em 2em;
  font-style: italic;
}}

em, i {{
  font-style: italic;
}}

strong, b {{
  font-weight: 700;
}}

img {{
  max-width: 100%;
  height: auto;
}}
"#
    ) + "\n/* Shared transcription styles */\n"
        + &shared_css
}

/// Build the pandoc HTML template for weasyprint.
pub fn build_template() -> String {
    r#"<!DOCTYPE html>
<html lang="$lang$">
<head>
<meta charset="utf-8">
</head>
<body>
$if(cover-image)$
<div class="cover-page"><img src="$cover-image$"></div>
<div class="blank-page"></div>
$endif$
<div class="title-page">
<h1>$title$</h1>
$if(genetic)$
<p class="text">Genetic text</p>
$endif$
<p class="author-first">Ludwig</p>
<p class="author-last">Wittgenstein</p>
</div>
<div class="content">
$body$
</div>
</body>
</html>
"#
    .to_string()
}
