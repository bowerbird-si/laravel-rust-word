//! Document-owned sections, paragraphs and direct formatting.
use crate::Table;
/// PhpWord document. Start with `Document::default()`.
#[derive(Default, Debug, Clone)]
pub struct Document {
    /// Document-local default typography and paper.
    pub defaults: crate::Defaults,
    /// Normal paragraph style.
    pub normal: Option<crate::ParagraphFormat>,
    /// Named style registrations.
    pub styles: Vec<crate::Style>,
    /// Editing and display preferences.
    pub settings: crate::Settings,
    /// Descriptive metadata.
    pub properties: crate::Properties,
    /// Named sequences in registration order.
    pub numbering: Vec<crate::Numbering>,
    /// Advisory Word editing mode. No encryption.
    pub editing: Option<String>,
    /// Sections in display order.
    pub sections: Vec<Section>,
    /// Named character styles in registration order.
    pub fonts: Vec<(String, Font)>,
}
impl Document {
    /// Append a section as in addSection, e.g. `doc.section().text("Hello")`.
    pub fn section(&mut self) -> &mut Section {
        let section = self.sections.push_mut(Section::default());
        if !self.defaults.paper.is_empty() && section.page.paper(&self.defaults.paper).is_err() {
            section.page.width = 0;
        }
        section
    }
    /// Register a named font once, e.g. `doc.font("Body", Font::default())`.
    pub fn font(&mut self, name: &str, font: Font) -> usize {
        if let Some(i) = self.fonts.iter().position(|(n, _)| n == name) {
            return i + 1;
        }
        self.fonts.push((name.into(), font));
        self.fonts.len()
    }
}
/// Section layout in twips. `Page::default()` selects portrait A4.
#[derive(Debug, Clone)]
pub struct Page {
    /// Border colour.
    pub border_color: String,
    /// Width in eighths of a point.
    pub border_size: Option<u16>,
    /// Printed line numbers.
    pub line_numbering: Option<crate::LineNumbering>,
    /// Binding space in twips.
    pub gutter: u32,
    /// Header distance from edge.
    pub header_height: u32,
    /// Footer distance from edge.
    pub footer_height: u32,
    /// Section break type.
    pub break_type: String,
    /// Vertical alignment.
    pub vertical: String,
    /// Page number restart.
    pub number_start: Option<u32>,
    /// Paper width.
    pub width: u32,
    /// Paper height.
    pub height: u32,
    /// Top, right, bottom and left margins.
    pub margins: [u32; 4],
    /// Equal-width column count.
    pub columns: u16,
    /// Column spacing.
    pub gap: u32,
}
impl Default for Page {
    fn default() -> Self {
        Self {
            width: 11906,
            gutter: 0,
            header_height: 720,
            footer_height: 720,
            break_type: String::new(),
            vertical: String::new(),
            number_start: None,
            border_size: None,
            border_color: String::new(),
            line_numbering: None,
            height: 16838,
            margins: [1440; 4],
            columns: 1,
            gap: 720,
        }
    }
}
/// Section returned by `doc.section()`.
#[derive(Default, Debug, Clone)]
pub struct Section {
    /// Section-local note settings.
    pub note_numbering: Option<crate::NoteNumbering>,
    /// First-page header.
    pub first_header: Vec<Paragraph>,
    /// Even-page header.
    pub even_header: Vec<Paragraph>,
    /// First-page footer.
    pub first_footer: Vec<Paragraph>,
    /// Even-page footer.
    pub even_footer: Vec<Paragraph>,
    /// Section style.
    pub page: Page,
    /// Body paragraphs.
    pub paragraphs: Vec<Paragraph>,
    /// Default header.
    pub header: Vec<Paragraph>,
    /// Default footer.
    pub footer: Vec<Paragraph>,
}
impl Section {
    /// Append a text run, e.g. `section.paragraph().push("Hi", font)`.
    pub fn paragraph(&mut self) -> &mut Paragraph {
        self.paragraphs.push_mut(Paragraph::default())
    }
    /// Add standalone text, e.g. `section.text("Hi")`.
    pub fn text(&mut self, text: &str) -> &mut Paragraph {
        self.paragraph().push(text, Font::default())
    }
}
/// A TextRun. Use `Paragraph::default()` for an empty paragraph.
#[derive(Default, Debug, Clone)]
pub struct Paragraph {
    /// Position of an imported block within the text runs.
    #[doc(hidden)]
    pub item_at: usize,
    /// Earlier blocks in this paragraph, consumed during import.
    #[doc(hidden)]
    pub pending: Vec<(usize, Paragraph)>,
    /// Text imported directly without a run or paragraph wrapper.
    pub plain_text: bool,
    /// A drawing was encountered with image loading disabled.
    pub skipped_image: bool,
    /// Standalone shape or connector.
    pub shape: Option<Box<crate::Shape>>,
    /// Office attachment with preview.
    pub object: Option<Box<crate::Object>>,
    /// Table of contents placeholder.
    pub toc: Option<Box<crate::Toc>>,
    /// Cached page for this heading, zero if unknown.
    pub known_page: u32,
    /// Legacy form field before the text runs.
    pub form: Option<Box<crate::FormField>>,
    /// Structured control before the text runs.
    pub control: Option<Box<crate::Control>>,
    /// Standalone pronunciation paragraph.
    pub ruby: Option<Box<crate::Ruby>>,
    /// Unevaluated Word instruction.
    pub instruction: Option<Box<crate::Instruction>>,
    /// Named bookmark paragraph boundary.
    pub bookmark: String,
    /// Braced field instructions from trusted application text.
    pub preserve: String,
    /// Imported live field instructions and their cached run ranges.
    #[doc(hidden)]
    pub imported_fields: Vec<(usize, usize, String)>,
    /// A framed story.
    pub text_box: Option<Box<crate::TextBox>>,
    /// Numbered or bulleted list membership.
    pub list: Option<Box<crate::ListItem>>,
    /// Picture in the current story.
    pub picture: Option<Box<crate::Picture>>,
    /// Heading depth or zero for document title.
    pub heading: Option<u8>,
    /// Simple Word field.
    pub field: Option<crate::Field>,
    /// A page break paragraph.
    pub page_break: bool,
    /// An empty break paragraph.
    pub text_break: bool,
    /// Direct paragraph properties.
    pub format: Box<crate::ParagraphFormat>,
    /// Optional table block preceding the paragraph content.
    pub table: Option<Box<Table>>,
    /// Ordered Office Math expression.
    pub formula: Vec<crate::Atom>,
    /// Optional inline DrawingML chart.
    pub chart: Option<Box<crate::Chart>>,
    /// Named paragraph style.
    pub style: Option<String>,
    /// Inline text in insertion order.
    pub runs: Vec<Run>,
}
impl Paragraph {
    /// Append inline text as in addText, e.g. `p.push("Hi", Font::default())`.
    pub fn push(&mut self, text: &str, font: Font) -> &mut Self {
        self.runs.push(Run {
            html_link: false,
            note: None,
            comment: None,
            revision: None,
            link: None,
            line_break: false,
            text: text.into(),
            font: Box::new(font),
        });
        self
    }
}
/// Text with character formatting. See `Paragraph::push`.
#[derive(Debug, Clone)]
pub struct Run {
    /// Keep paragraph and run formatting on an imported hyperlink.
    pub html_link: bool,
    /// Reference to a separate note story.
    pub note: Option<Box<crate::Note>>,
    /// Range beginning at this run.
    pub comment: Option<Box<crate::Comment>>,
    /// Tracked insertion or deletion.
    pub revision: Option<Box<crate::Revision>>,
    /// Hyperlink destination, when present.
    pub link: Option<Box<crate::Link>>,
    /// Render as a soft break.
    pub line_break: bool,
    /// Literal Unicode content.
    pub text: String,
    /// Character properties.
    pub font: Box<Font>,
}
/// Font style. `Font::default()` inherits all properties.
#[derive(PartialEq, Default, Debug, Clone)]
pub struct Font {
    /// Latin run language.
    pub lang: String,
    /// Optional run shading.
    pub shading: Option<crate::Shading>,
    /// Right-to-left script direction.
    pub rtl: bool,
    /// Explicit left-to-right text direction for HTML.
    pub ltr: bool,
    /// Suppress display of this run.
    pub hidden: bool,
    /// Disable proofing of this run.
    pub no_proof: bool,
    /// Width as a percentage, zero for inherited.
    pub scale: i16,
    /// Character spacing in twips.
    pub spacing: i16,
    /// Kerning threshold in points.
    pub kerning: i16,
    /// Baseline displacement in half points.
    pub position: i16,
    /// Superscript or subscript.
    pub vertical: Option<String>,
    /// Named Word highlight colour.
    pub highlight: Option<String>,
    /// Double strikeout.
    pub double_strike: bool,
    /// Small capitals.
    pub small_caps: Option<bool>,
    /// Full capitals.
    pub all_caps: Option<bool>,
    /// Named character style.
    pub style: Option<String>,
    /// Typeface.
    pub name: Option<String>,
    /// Point size.
    pub size: Option<f64>,
    /// Six-digit RGB.
    pub colour: Option<String>,
    /// Bold override.
    pub bold: Option<bool>,
    /// Italic override.
    pub italic: Option<bool>,
    /// Strikeout override.
    pub strike: Option<bool>,
    /// Word underline style.
    pub underline: Option<String>,
}

#[test]
fn model_sizes() {
    let p = std::mem::size_of::<Paragraph>();
    let r = std::mem::size_of::<Run>();
    assert!(p < 300 && r < 150, "paragraph {p}, run {r}");
    println!("paragraph {p}, run {r}");
}
