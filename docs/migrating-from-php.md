# Migrating from PHP

Use a separate document or template instance per request. Names are case-sensitive. Pass -1 to replace every occurrence, or a positive number for a per-story limit.

| PHPWord | Rust |
| --- | --- |
| `addSection` | `section` |
| `addText` | `text` |
| `addTextRun` | `paragraph` |
| `getVariables` | `variables` |
| `setValue` | `set_value` |
| `setValues` | `set_values` |
| `cloneBlock` | `clone_block` |
| `cloneRow` | `clone_row` |
| `deleteRow` | `delete_row` |
| `setComplexValue` | `set_rich` |
| `setComplexBlock` | `set_table` |
| `setCheckbox` | `set_checkbox` |
| `setUpdateFields` | `set_update_fields` |

## Differences

Use literal unescaped values. Text is escaped by default. The HTML reader accepts HTML5 fragments. The RTF writer emits signed UTF-16 escapes. Word page dimensions round to integer twips. A block edit removes both marker paragraphs. A row deletion includes continuation rows and removes a table when the last row goes.

The readers focus on text. Keep the original file when you need to preserve unsupported features, including embedded objects. Editing restrictions are advisory. They do not encrypt documents.

## PDF

Pass exported HTML to an application renderer such as `laravel-rust-pdf`. The renderer controls fonts and pagination. Disable remote resource loading when rendering user content.
