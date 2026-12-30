# Changelog

All notable changes to this package. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow the package standards'
versioning rules: while the version is `0.x`, a minor release may break, a patch never does.

## [Unreleased]

## [0.1.1] - 2026-12-30

### Fixed

- Reading DOCX tables uses less memory, especially for large grids of empty cells.

## [0.1.0] - 2026-12-30

### Added

- Fill DOCX templates with text, pictures, tables and charts. Repeat rows or blocks for each record.
- Build documents with sections, styles, lists, headers, footers, links and notes.
- Read and write DOCX, ODT, RTF and HTML. Extract the main text of Word 97–2003 DOC files.
- Return downloads from Laravel handlers and save documents to a configured disk.
- Set limits for uploads, expanded files, document content and pictures.
