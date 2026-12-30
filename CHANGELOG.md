# Changelog

All notable changes to this package. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow the package standards'
versioning rules: while the version is `0.x`, a minor release may break, a patch never does.

## [Unreleased]

### Changed

- Restart each imported HTML list and preserve numbering across adjacent ODT items.
- Count distinct pictures once and allow larger documents through configurable limits.
- Keep paragraph styles and comment ranges across pictures and page breaks.
- Use stored text for nested fields and fields spanning paragraphs.
- Apply document limits to repeated parts and reuse numbering definitions.
- Keep text around inline items and stored results of imported fields.
- Replace template names in one pass and save local files with mode `0600`.

### Added

- The package scaffold, document specification and PHP conformance corpus.
