# Fill a Word template

```toml
[dependencies]
laravel-rust-word = { git = "https://github.com/bowerbird-si/laravel-rust-word" }
```

Fill a template in memory. An existing DOCX file can supply the bytes instead.

```rust
//! Fill a DOCX template in memory.
use laravel_rust_word::{Document, Template};

fn main() -> std::io::Result<()> {
    let mut doc = Document::default();
    doc.section().text("Order ${number}");
    let mut template = Template::open(&doc.docx()?)?;
    template.set_value("number", "A-42", -1)?;
    let bytes = template.save()?;
    println!("Created {} bytes", bytes.len());
    Ok(())
}
```

A limit of -1 replaces every occurrence. A positive limit applies separately to the body and each header and footer. With a positive limit, `$0` and `\0` insert the matched placeholder. Use `-1` for literal dollar signs and backslashes. The package escapes XML characters and converts line endings into Word line breaks.

## Build a document for download

Create a document, add a section, and append text as in the first two lines of the example function. Serialize it before sending any headers. Return the resulting bytes as the response body with these headers.

```http
Content-Type: application/vnd.openxmlformats-officedocument.wordprocessingml.document
Content-Disposition: attachment; filename="order.docx"
```

Choose the filename in your application. Treat templates as trusted files. Editing keeps unrelated parts, which may contain external links and embedded objects.

## Laravel downloads and storage

Set `WORD_FORMAT` to `Word2007`, `ODText`, `RTF` or `HTML`. The default is `Word2007`. Supply a filename stem using letters, digits, hyphens and underscores. The download method adds the extension.

Enable the `laravel` feature. Read configuration with `WordConfig::from_env(env)`. In a handler, return `cfg.download(&doc, "order")?`. To save a copy on an application disk, use `cfg.store(&disk, "orders/order.docx", &doc).await?`.

## Repeat a block from a file

Put `${items}` and `${/items}` in separate paragraphs. Between them, put `${qty} × ${item}`. Each set of values produces one copy of the interior. Placeholders outside the block stay untouched.

```rust
use laravel_rust_word::Template;

fn fill_order() -> std::io::Result<()> {
    let mut order = Template::open_file("order-template.docx")?;
    order.fill_block("items", &[
        &[("item", "Pen"), ("qty", "2")],
        &[("item", "Book"), ("qty", "1")],
    ])?;
    order.save_as("order.docx")
}
```

The package writes a private temporary file in the destination directory and renames it into place after serialization. Choose both paths in your application.

## Images and repeated values

Use `set_image` to replace one image and `set_images` to replace several. Pass an application-owned supplier of PNG, JPEG or GIF bytes. A name such as `${logo:60x40}` requests a box in pixels. The image keeps its proportions by default. A missing name never calls the supplier. If there are fewer option records than names, the first source supplies the remaining names. An error leaves the batch uncommitted.

Block names and delimiters are literal. A block name matches regardless of case, and the markers must be in the main document. `clone_block` reports whether it found the block. The ordinary text replacement methods also search headers and footers.

## Convert a document

Read a document through `Format::read` and select DOCX, ODT, HTML or RTF on the writer. Word 97 is input only. Use template editing when you need untouched Word parts to survive. A conversion reconstructs the content model and can lose page layout, drawing details and embedded objects.

The DOCX reader accepts DOCM, DOTX and DOTM main parts. Writing the imported model creates a new DOCX without VBA. Saving an edited template preserves unrelated parts and can retain VBA. Use trusted templates.

The reader unwraps content controls and takes the first markup compatibility choice, or the fallback if no choice exists. Grouped text boxes share a frame. A page break or text box sharing a paragraph with text becomes a separate block. Links keep HTTP, HTTPS, mail, telephone and bookmark targets. Other links become plain text.

Missing notes and unreadable embedded images are skipped. Unsupported chart and settings details can be omitted. Package integrity checks still apply to optional parts. Invalid XML in a part the reader uses, forbidden directives, checksum errors and resource limits can stop the import. Templates carry custom XML parts through as bytes.

The binary DOC reader extracts the main Word 97–2003 story and direct bold formatting. It keeps field results, drops object and note markers, and turns cell, row and column boundaries into paragraphs. It omits secondary stories and embedded objects. Word 6/95 and encrypted documents are unsupported.

HTML skips print headers and footers by default. Set `HtmlOptions::include_headers_and_footers` to include the default stories in header and footer elements around each section. Fields display their stored result. Page counters without a result stay empty. Formulas use MathML with a readable alternative in HTML, an embedded formula in ODT and linear text in RTF. ODT and HTML use nested lists. RTF records list levels and numbering in the document list table.

## What survives a conversion

A DOCX import keeps the stored text of fields. When writing DOCX, PAGE, NUMPAGES, SECTIONPAGES, DATE, TIME, SEQ, TOC and STYLEREF can still update. HYPERLINK can update when the target passes the link checks. Nested fields and fields spanning paragraphs become their stored text. REF and PAGEREF also become text because the reader does not recreate their bookmark targets. Other unsupported instructions, including FILENAME, become ordinary text. Notes omit pictures and keep the stored text of page fields. A field without stored text can therefore disappear. Fields created by your application keep their instructions.

Pictures, page breaks, text boxes, ruby text, formulas and ODT page or date fields can split a paragraph into blocks. The fragments keep the paragraph style, alignment, indentation and spacing. Only the first keeps the list number, bookmark and page break before the paragraph. A comment range can cross a picture or page break.

Each top-level HTML list has its own counter, including when two lists share a format and start value. DOCX and ODT store identical picture bytes once. See [document limits](security.md#package-read-limits) for photo and long-document settings.

- ODT imports text, tables and lists. It can flatten text frames and lose page styles, tracked changes and drawing positions.
- HTML imports a subset of HTML and CSS. Scripts and layout rules do not run. Remote images are skipped unless the application supplies the bytes.
- RTF imports text and selected formatting. It skips body pictures and field instructions, and refuses code pages 65001, 932, 437 and 10000.
- DOCX and binary DOC have the limits described above. Keep the original file if you need to preserve every part.

## Saving and filling templates

Files saved to a local path use mode `0600`. Saving replaces the destination with a temporary file created beside it. Batch replacement reads the original placeholders once. A value containing `${city}` stays literal even if the same batch sets `city`. The last value for a duplicate name wins.

Field arguments `name`, `format` and `macro_name` are raw instruction text. Set them in application code. Never use user input for them.

## Next

See [Migrating from PHP](migrating-from-php.md) for the behavioural contract.
