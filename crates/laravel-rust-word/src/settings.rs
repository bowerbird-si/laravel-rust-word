use crate::{
    docx::{invalid, literal, prop},
    parts::WORDNS,
    template::parse,
};
use std::io;
/// Editing and display preferences for one document.
#[derive(Clone, Debug, Default)]
pub struct Settings {
    /// Set via Settings::set_editing_password.
    pub verifier: crate::EditingVerifier,
    /// Zoom percentage (zero selects 100).
    pub zoom: u16,
    /// Zoom preset.
    pub zoom_mode: String,
    /// Mirror the left and right page margins.
    pub mirror_margins: Option<bool>,
    /// Enable automatic hyphenation.
    pub auto_hyphenation: Option<bool>,
    /// Exclude capitalized words.
    pub do_not_hyphenate_caps: Option<bool>,
    /// Hide spelling indicators.
    pub hide_spelling_errors: bool,
    /// Hide grammar indicators.
    pub hide_grammatical_errors: bool,
    /// Enable revision tracking.
    pub track_revisions: bool,
    /// Disable move tracking.
    pub do_not_track_moves: bool,
    /// Disable formatting tracking.
    pub do_not_track_formatting: bool,
    /// Use different even-page headers.
    pub even_and_odd_headers: bool,
    /// Booklet printing.
    pub book_fold_printing: bool,
    /// Refresh fields on open.
    pub update_fields: bool,
    /// Office compatibility level, default 12.
    pub compatibility: u16,
    /// Consecutive hyphen limit.
    pub consecutive_hyphen_limit: Option<u32>,
    /// Hyphenation zone in twips.
    pub hyphenation_zone: Option<u32>,
    /// Decimal separator.
    pub decimal_symbol: String,
    /// List separator.
    pub list_separator: String,
    /// Latin, East Asian, and bidi languages.
    pub language: [String; 3],
    /// Spelling state.
    pub spelling: String,
    /// Grammar state.
    pub grammar: String,
    /// Revision display flags.
    pub view: Option<RevisionView>,
}
/// Revision display options.
#[derive(Clone, Debug, Default)]
pub struct RevisionView {
    /// Show markup.
    pub markup: bool,
    /// Show comments.
    pub comments: bool,
    /// Show insertions and deletions.
    pub ins_del: bool,
    /// Show formatting.
    pub formatting: bool,
    /// Show ink annotations.
    pub ink_annotations: bool,
}
fn flag(x: &mut String, k: &str, v: bool) {
    x.push_str(&format!(r#"<w:{k} w:val="{v}"/>"#));
}
impl Settings {
    pub(crate) fn xml(&self, editing: Option<&str>) -> io::Result<Vec<u8>> {
        let zoom = if self.zoom == 0 { 100 } else { self.zoom };
        let mut x = format!(r#"<w:settings xmlns:w="{WORDNS}"><w:zoom w:percent="{zoom}""#);
        match self.zoom_mode.as_str() {
            "" => {}
            v @ ("none" | "fullPage" | "bestFit" | "textFit") => x.push_str(&format!(r#" w:val="{v}""#)),
            _ => return Err(invalid("invalid zoom")),
        }
        x.push_str("/>");
        if let Some(b) = self.mirror_margins {
            flag(&mut x, "mirrorMargins", b);
        }
        flag(&mut x, "hideSpellingErrors", self.hide_spelling_errors);
        flag(&mut x, "hideGrammaticalErrors", self.hide_grammatical_errors);
        if !self.spelling.is_empty() || !self.grammar.is_empty() {
            x.push_str(r#"<w:proofState w:spelling=""#);
            literal(&mut x, &self.spelling)?;
            x.push_str(r#"" w:grammar=""#);
            literal(&mut x, &self.grammar)?;
            x.push_str(r#""/>"#);
        }
        if let Some(v) = &self.view {
            x.push_str(&format!(r#"<w:revisionView w:markup="{}" w:comments="{}" w:insDel="{}" w:formatting="{}" w:inkAnnotations="{}"/>"#,v.markup,v.comments,v.ins_del,v.formatting,v.ink_annotations));
        }
        flag(&mut x, "trackRevisions", self.track_revisions);
        flag(&mut x, "doNotTrackMoves", self.do_not_track_moves);
        flag(&mut x, "doNotTrackFormatting", self.do_not_track_formatting);
        if let Some(mode) = editing {
            if !matches!(
                mode,
                "none" | "comments" | "readOnly" | "forms" | "trackedChanges"
            ) {
                return Err(invalid("invalid editing mode"));
            }
            x.push_str(&format!(
                r#"<w:documentProtection w:edit="{mode}" w:enforcement="1"{}/>"#,
                self.verifier.attributes()
            ));
        }
        prop(&mut x, "defaultTabStop", Some("708"))?;
        if let Some(b) = self.auto_hyphenation {
            flag(&mut x, "autoHyphenation", b);
        }
        if let Some(n) = self.consecutive_hyphen_limit {
            prop(&mut x, "consecutiveHyphenLimit", Some(&n.to_string()))?;
        }
        prop(
            &mut x,
            "hyphenationZone",
            Some(&self.hyphenation_zone.unwrap_or(425).to_string()),
        )?;
        if let Some(b) = self.do_not_hyphenate_caps {
            flag(&mut x, "doNotHyphenateCaps", b);
        }
        flag(&mut x, "evenAndOddHeaders", self.even_and_odd_headers);
        flag(&mut x, "bookFoldPrinting", self.book_fold_printing);
        prop(&mut x, "characterSpacingControl", Some("doNotCompress"))?;
        flag(&mut x, "updateFields", self.update_fields);
        let mode = if self.compatibility == 0 {
            12
        } else {
            self.compatibility
        };
        x.push_str(&format!(r#"<w:compat><w:compatSetting w:name="compatibilityMode" w:uri="http://schemas.microsoft.com/office/word" w:val="{mode}"/></w:compat><w:themeFontLang"#));
        for (k, v) in ["val", "eastAsia", "bidi"].into_iter().zip(&self.language) {
            if k == "val" || !v.is_empty() {
                x.push_str(&format!(" w:{k}=\""));
                literal(&mut x, if v.is_empty() { "en-US" } else { v })?;
                x.push('"');
            }
        }
        x.push_str("/>");
        prop(
            &mut x,
            "decimalSymbol",
            Some(if self.decimal_symbol.is_empty() {
                "."
            } else {
                &self.decimal_symbol
            }),
        )?;
        prop(
            &mut x,
            "listSeparator",
            Some(if self.list_separator.is_empty() {
                ";"
            } else {
                &self.list_separator
            }),
        )?;
        x.push_str("</w:settings>");
        Ok(x.into_bytes())
    }
    pub(crate) fn read(&mut self, bytes: Option<&Vec<u8>>) -> io::Result<()> {
        let Some(bytes) = bytes else { return Ok(()) };
        let doc = parse(bytes)?;
        for n in doc
            .root_element()
            .children()
            .filter(|n| n.tag_name().namespace() == Some(WORDNS))
        {
            let attr = |k: &str| n.attribute((WORDNS, k)).unwrap_or_default();
            let val = attr("val");
            let b = !matches!(val, "false" | "off" | "0");
            match n.tag_name().name() {
                "zoom" => {
                    self.zoom = attr("percent").parse().unwrap_or(100);
                    self.zoom_mode = val.into();
                }
                "hideSpellingErrors" => self.hide_spelling_errors = b,
                "hideGrammaticalErrors" => self.hide_grammatical_errors = b,
                "mirrorMargins" => self.mirror_margins = Some(b),
                "autoHyphenation" => self.auto_hyphenation = Some(b),
                "doNotHyphenateCaps" => self.do_not_hyphenate_caps = Some(b),
                "trackRevisions" => self.track_revisions = b,
                "doNotTrackMoves" => self.do_not_track_moves = b,
                "doNotTrackFormatting" => self.do_not_track_formatting = b,
                "evenAndOddHeaders" => self.even_and_odd_headers = b,
                "bookFoldPrinting" => self.book_fold_printing = b,
                "updateFields" => self.update_fields = b,
                "themeFontLang" => self.language = [val.into(), attr("eastAsia").into(), attr("bidi").into()],
                "decimalSymbol" => self.decimal_symbol = val.into(),
                "listSeparator" => self.list_separator = val.into(),
                _ => {}
            }
        }
        Ok(())
    }
}
