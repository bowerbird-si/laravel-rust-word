//! Independent Rust implementation of the behaviour of phpoffice/phpword: create Word documents,
//! fill DOCX templates, and read and convert DOCX, ODT, RTF, HTML and Word 97 files.
//!
//! Upstream: <https://github.com/PHPOffice/PHPWord>
//!
//! ```
//! assert_eq!(laravel_rust_word::version(), env!("CARGO_PKG_VERSION"));
//! ```
#![forbid(unsafe_code)]
#![deny(missing_docs)]

/// The version of this crate.
///
/// ```
/// assert!(!laravel_rust_word::version().is_empty());
/// ```
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[cfg(test)]
mod tests {
    #[test]
    fn version_is_set() {
        assert_eq!(super::version(), env!("CARGO_PKG_VERSION"));
    }
}
mod conversion;
pub use conversion::{colour, convert, html_rgb};
mod document;
pub use document::*;

mod controls;
mod docx;
mod factory;
pub use factory::{Format, Writer};
mod drawing;
pub use drawing::{Object, Outline, Shape};
mod toc;
pub use toc::Toc;
mod notes;
pub use controls::{Control, FormField, Revision, Ruby};
pub use notes::{Comment, Note, NoteNumbering};
mod styles;
pub use styles::{Defaults, Style};
mod layout;
pub use layout::LineNumbering;
mod instruction;
pub use instruction::Instruction;
mod helpers;
pub use helpers::{control_escapes, decimal, drawing, unicode_controls, utf8};
mod protection;
mod settings;
pub use protection::EditingVerifier;
pub use settings::{RevisionView, Settings};
mod metadata;
mod preserve;
pub use metadata::{Properties, Property};
mod textbox;
pub use textbox::TextBox;
mod numbering;
pub use numbering::{Level, ListItem, Numbering};
mod picture;
pub use picture::{Frame, Picture};
mod parts;
mod template;
pub use template::Template;
mod export;
mod html;
pub use export::HtmlOptions;
pub use html::{HtmlImport, HtmlResolver};
#[cfg(test)]
mod compatibility_tests;
mod reader;
pub use reader::ReadOptions;

mod odparts;
mod odt;
mod odwrite;

mod chart;
mod legacy;
mod richtext;
mod rtf;
pub use chart::{Chart, DataLabels, Series};
mod math;
pub use math::Atom;
#[cfg(feature = "laravel")]
mod adapter;
#[cfg(feature = "laravel")]
pub use adapter::WordConfig;
mod table;
mod tableformat;
pub use table::{Cell, Table};
pub use tableformat::{CellFormat, RowFormat, Shading, TableFormat, TablePosition};
mod complex;
mod media;
pub use media::ImageOptions;
mod files;
mod repair;

mod paragraph;
pub use paragraph::{Indentation, ParagraphFormat, TabStop};

mod limits;
pub use limits::{LimitError, PackageLimits};
mod page;

mod encoding;
pub use encoding::TextEncoding;

mod block;
pub use block::Field;

mod link;
pub use link::Link;
