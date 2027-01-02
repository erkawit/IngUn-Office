use crate::formats::AppId;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextAlign {
    Left,
    Center,
    Right,
    Justify,
    /// จัดคำกระจายแบบไทย (Word `w:jc="thaiDistribute"`): every line but the last is
    /// filled by spreading space over all characters.
    ThaiDistribute,
    /// กระจาย (Word `w:jc="distribute"`): like ThaiDistribute but the last line is filled too.
    Distribute,
}

impl Default for TextAlign {
    fn default() -> Self {
        Self::Left
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParagraphStyle {
    pub font_family: String,
    pub font_size: f32,
    pub color: String,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub align: TextAlign,
    pub line_height: f32,
    #[serde(default)]
    pub space_before: f32,
    pub space_after: f32,
    pub heading_level: u8,
}

impl Default for ParagraphStyle {
    fn default() -> Self {
        Self {
            font_family: "TH SarabunPSK".to_string(),
            font_size: 16.0,
            color: "#111827".to_string(),
            bold: false,
            italic: false,
            underline: false,
            align: TextAlign::ThaiDistribute,
            line_height: 1.08,
            space_before: 0.0,
            space_after: 0.0,
            heading_level: 0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeanRun {
    pub text: String,
    #[serde(default)]
    pub bold: bool,
    #[serde(default)]
    pub italic: bool,
    #[serde(default)]
    pub underline: bool,
    #[serde(default)]
    pub underline_dotted: bool,
    #[serde(default)]
    pub font_family: Option<String>,
    #[serde(default)]
    pub font_size: Option<f32>,
    #[serde(default)]
    pub color: Option<String>,
    #[serde(default)]
    pub letter_spacing_pt: Option<f32>,
    #[serde(default)]
    pub is_tab: bool,
    #[serde(default)]
    pub is_break: bool,
    #[serde(default)]
    pub image_data_url: Option<String>,
    #[serde(default)]
    pub image_width_px: Option<f32>,
    #[serde(default)]
    pub image_height_px: Option<f32>,
    #[serde(default)]
    pub image_floating: bool,
    #[serde(default)]
    pub image_offset_x_px: Option<f32>,
    #[serde(default)]
    pub image_offset_y_px: Option<f32>,
    #[serde(default)]
    pub image_behind_doc: bool,
    #[serde(default)]
    pub image_rel_h: Option<String>,
    /// How a floating picture sits with the text, as in Word's "Wrap Text":
    /// "square", "topbottom" or none (in front of or behind the text).
    #[serde(default)]
    pub image_wrap: Option<String>,
    #[serde(default)]
    pub strike: bool,
    /// Highlight colour as CSS hex (`#ffff00`).
    #[serde(default)]
    pub highlight: Option<String>,
    /// `superscript` or `subscript`.
    #[serde(default)]
    pub vert_align: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeanTabStop {
    pub pos_pt: f32,
    #[serde(default)]
    pub align: String,
    #[serde(default)]
    pub leader: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeanFloatingBox {
    pub offset_x_px: f32,
    pub offset_y_px: f32,
    pub width_px: f32,
    pub height_px: f32,
    #[serde(default)]
    pub is_line: bool,
    #[serde(default)]
    pub has_border: bool,
    #[serde(default)]
    pub behind_doc: bool,
    #[serde(default)]
    pub paragraphs: Vec<KeanParagraph>,
    /// Which text box of the original paragraph this is (0 = its first text box), so an
    /// edit can be written back into that box. None for lines and for new boxes.
    #[serde(default)]
    pub source_box: Option<usize>,
    /// The editor changed this box (text, position, size, border or layer).
    #[serde(default)]
    pub changed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeanParagraph {
    pub id: String,
    pub text: String,
    pub style: ParagraphStyle,
    #[serde(default)]
    pub indent_left_pt: f32,
    #[serde(default)]
    pub indent_right_pt: f32,
    #[serde(default)]
    pub first_line_pt: f32,
    #[serde(default)]
    pub tab_stops: Vec<KeanTabStop>,
    #[serde(default)]
    pub floating_boxes: Vec<KeanFloatingBox>,
    #[serde(default)]
    pub runs: Vec<KeanRun>,
    #[serde(default)]
    pub page_break_before: bool,
    /// Position of this paragraph among the top-level paragraphs and tables of the
    /// original `word/document.xml` (set when the document was opened from a .docx).
    #[serde(default)]
    pub source_index: Option<usize>,
    /// True when the editor reports the paragraph untouched since it was opened, so the
    /// writer can copy Word's original XML for it byte for byte.
    #[serde(default)]
    pub source_unchanged: bool,
    /// Text boxes of the original paragraph (by `source_box`) that the user deleted.
    #[serde(default)]
    pub deleted_boxes: Vec<usize>,
    /// Pictures of the original paragraph that the user moved, resized or rewrapped.
    #[serde(default)]
    pub image_edits: Vec<KeanImageEdit>,
}

/// A change to a floating picture of the opened file, written back into its own XML so
/// the rest of Word's markup is kept. `source` counts the paragraph's pictures in order
/// (the `data-img` the editor shows them with). Sizes and positions are in CSS pixels;
/// the file's values move by the difference from `orig` (what was shown when opened).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct KeanImageEdit {
    pub source: usize,
    /// The picture is written anew in the runs (for example now in line with text):
    /// drop the original.
    #[serde(default)]
    pub remove: bool,
    #[serde(default)]
    pub x_px: f32,
    #[serde(default)]
    pub y_px: f32,
    #[serde(default)]
    pub w_px: f32,
    #[serde(default)]
    pub h_px: f32,
    /// x, y, width, height when the file was opened.
    #[serde(default)]
    pub orig: [f32; 4],
    #[serde(default)]
    pub behind: bool,
    /// "square", "topbottom" or "none".
    #[serde(default)]
    pub wrap: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeanTableCell {
    pub paragraphs: Vec<KeanParagraph>,
    #[serde(default = "default_span")]
    pub colspan: usize,
    #[serde(default = "default_span")]
    pub rowspan: usize,
    #[serde(default)]
    pub vmerge_continue: bool,
    #[serde(default)]
    pub bg: Option<String>,
    #[serde(default)]
    pub border_all: bool,
    #[serde(default)]
    pub border_top: Option<String>,
    #[serde(default)]
    pub border_right: Option<String>,
    #[serde(default)]
    pub border_bottom: Option<String>,
    #[serde(default)]
    pub border_left: Option<String>,
    #[serde(default)]
    pub width_pct: Option<f32>,
    /// Row and cell position of this cell in the original table (`<w:tr>` index, `<w:tc>`
    /// index inside the row), set by the editor for cells that came from the opened file.
    #[serde(default)]
    pub source_row: Option<usize>,
    #[serde(default)]
    pub source_col: Option<usize>,
    /// True when the editor reports this cell untouched since the document was opened.
    #[serde(default)]
    pub source_unchanged: bool,
}

fn default_span() -> usize {
    1
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeanTable {
    pub id: String,
    pub rows: Vec<Vec<String>>,
    #[serde(default)]
    pub rich_rows: Vec<Vec<KeanTableCell>>,
    #[serde(default)]
    pub col_widths_pct: Vec<f32>,
    #[serde(default)]
    pub width_pt: Option<f32>,
    #[serde(default)]
    pub indent_pt: f32,
    #[serde(default = "default_true")]
    pub has_borders: bool,
    /// See `KeanParagraph::source_index`.
    #[serde(default)]
    pub source_index: Option<usize>,
    #[serde(default)]
    pub source_unchanged: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum KeanBlock {
    Paragraph(KeanParagraph),
    Table(KeanTable),
    /// A hard page break (Word `<w:br w:type="page"/>`) that is not part of a paragraph
    /// from the original file.
    PageBreak,
    /// Where Word's last layout started a new page (`w:lastRenderedPageBreak`). Used only to
    /// paginate the editor like Word; it is never written back as a break.
    SoftPageBreak,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeanPageMargins {
    pub top_cm: f32,
    pub right_cm: f32,
    pub bottom_cm: f32,
    pub left_cm: f32,
}

impl Default for KeanPageMargins {
    fn default() -> Self {
        // ระเบียบสำนักนายกรัฐมนตรี ว่าด้วยงานสารบรรณ
        Self {
            top_cm: 2.5,
            right_cm: 2.0,
            bottom_cm: 2.0,
            left_cm: 3.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeanDocument {
    pub title: String,
    pub author: String,
    pub page_size: String,
    #[serde(default)]
    pub margins: KeanPageMargins,
    #[serde(default)]
    pub sarabun_type: Option<String>,
    pub paragraphs: Vec<KeanParagraph>,
    pub tables: Vec<KeanTable>,
    #[serde(default)]
    pub blocks: Vec<KeanBlock>,
    #[serde(default)]
    pub rendered_html: Option<String>,
    #[serde(default)]
    pub page_count_estimate: usize,
    #[serde(default)]
    pub image_count: usize,
    #[serde(default)]
    pub garuda_detected: bool,
    pub source_format: String,
    /// The original .docx package (base64) the document was opened from. When present,
    /// saving keeps every part of the original file (styles, headers and footers,
    /// numbering, section settings, fonts, untouched paragraphs) and only rewrites what
    /// was edited.
    #[serde(default)]
    pub source_docx_b64: Option<String>,
}

impl Default for KeanDocument {
    fn default() -> Self {
        let p = KeanParagraph {
            id: "p1".to_string(),
            text: "ยินดีต้อนรับสู่ IngUn Kean (เขียน) โปรแกรมจัดการเอกสารที่รองรับการตัดคำภาษาไทยตามแบบพจนานุกรมราชบัณฑิตยสถาน และการจัดคำกระจายแบบไทยอย่างสวยงาม".to_string(),
            style: ParagraphStyle::default(),
            indent_left_pt: 0.0,
            indent_right_pt: 0.0,
            first_line_pt: 36.0,
            tab_stops: Vec::new(),
            floating_boxes: Vec::new(),
            runs: Vec::new(),
            page_break_before: false,
            source_index: None,
            source_unchanged: false,
            deleted_boxes: Vec::new(),
            image_edits: Vec::new(),
        };
        Self {
            title: "เอกสารใหม่ - IngUn Kean".to_string(),
            author: "ผู้ใช้งาน IngUn Office".to_string(),
            page_size: "A4".to_string(),
            margins: KeanPageMargins::default(),
            sarabun_type: Some("เอกสารทั่วไปตามระเบียบงานสารบรรณ".to_string()),
            blocks: vec![KeanBlock::Paragraph(p.clone())],
            paragraphs: vec![p],
            tables: Vec::new(),
            rendered_html: None,
            page_count_estimate: 1,
            image_count: 0,
            garuda_detected: false,
            source_format: "docx".to_string(),
            source_docx_b64: None,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct KidCell {
    pub raw: String,
    pub value: String,
    #[serde(default)]
    pub bold: bool,
    #[serde(default)]
    pub italic: bool,
    #[serde(default)]
    pub color: Option<String>,
    #[serde(default)]
    pub bg: Option<String>,
    /// None is Excel's General alignment: numbers right, text left.
    #[serde(default)]
    pub align: Option<TextAlign>,
    #[serde(default)]
    pub wrap_thai: bool,
    #[serde(default)]
    pub num_fmt: Option<String>,
    #[serde(default)]
    pub font_size: Option<f32>,
    #[serde(default)]
    pub has_border: bool,
    /// top, center or bottom (None is Excel's default, bottom).
    #[serde(default)]
    pub valign: Option<String>,
    #[serde(default)]
    pub underline: bool,
    #[serde(default)]
    pub font_family: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KidMerge {
    pub start_row: usize,
    pub start_col: usize,
    pub end_row: usize,
    pub end_col: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KidSheet {
    pub name: String,
    /// Key is cell address like "A1", "B2"
    pub cells: BTreeMap<String, KidCell>,
    #[serde(default)]
    pub merges: Vec<KidMerge>,
    #[serde(default)]
    pub col_widths: BTreeMap<usize, f32>,
    #[serde(default)]
    pub row_heights: BTreeMap<usize, f32>,
    #[serde(default)]
    pub max_row: usize,
    #[serde(default)]
    pub max_col: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KidWorkbook {
    pub title: String,
    pub author: String,
    pub sheets: Vec<KidSheet>,
    pub source_format: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SlideElementKind {
    Text,
    Shape,
    Badge,
    ChartPlaceholder,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SlideElement {
    pub id: String,
    pub kind: SlideElementKind,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub text: String,
    pub bg_color: String,
    pub text_color: String,
    pub font_size: f32,
    pub bold: bool,
    pub align: TextAlign,
    pub border_radius: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KuiSlide {
    pub id: String,
    pub title: String,
    pub background: String,
    pub notes: String,
    pub elements: Vec<SlideElement>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KuiDeck {
    pub title: String,
    pub author: String,
    pub slides: Vec<KuiSlide>,
    pub source_format: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PdfSourceApp {
    MicrosoftWord,
    MicrosoftExcel,
    MicrosoftPowerPoint,
    IngUnKean,
    IngUnKid,
    IngUnKui,
    Unknown,
}

impl PdfSourceApp {
    pub fn display_name(&self) -> &'static str {
        match self {
            Self::MicrosoftWord => "Microsoft Word",
            Self::MicrosoftExcel => "Microsoft Excel",
            Self::MicrosoftPowerPoint => "Microsoft PowerPoint",
            Self::IngUnKean => "IngUn Kean (เขียน)",
            Self::IngUnKid => "IngUn Kid (คิด)",
            Self::IngUnKui => "IngUn Kui (คุย)",
            Self::Unknown => "โปรแกรม PDF ทั่วไป",
        }
    }

    pub fn recommended_editor(&self) -> AppId {
        match self {
            Self::MicrosoftWord | Self::IngUnKean => AppId::Kean,
            Self::MicrosoftExcel | Self::IngUnKid => AppId::Kid,
            Self::MicrosoftPowerPoint | Self::IngUnKui | Self::Unknown => AppId::Kui,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PdfTextBlock {
    pub id: String,
    pub page: usize,
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub editable: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PdfInspectResult {
    pub pdf_version: String,
    pub page_count: usize,
    pub title: Option<String>,
    pub author: Option<String>,
    pub creator: Option<String>,
    pub producer: Option<String>,
    pub subject: Option<String>,
    pub source_app: PdfSourceApp,
    pub source_display_name: String,
    pub recommended_editor: AppId,
    pub confidence: String,
    pub edit_strategy: String,
    pub blocks: Vec<PdfTextBlock>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LegacyInspectResult {
    pub extension: String,
    pub container_type: String,
    pub file_size: u64,
    pub signature_hex: String,
    pub valid_header: bool,
    pub extracted_strings: Vec<String>,
    pub guidance_th: String,
}
