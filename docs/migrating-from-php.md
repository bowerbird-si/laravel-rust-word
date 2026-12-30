# Migrating from PHP

This package currently defines the behaviour to test. Document APIs are still planned.

## Planned differences

Use HTML output with a separate renderer for PDF. The RTF writer will represent supplementary
characters as two signed UTF-16 units. Word output will use whole twips for page dimensions,
numeric review IDs, explicit style identifiers, bookmark names for page references and numeric
scatter coordinates. Template operations will replace whole marker paragraphs, remove all
vertical continuations on deletion and remove a table when its last row disappears.
