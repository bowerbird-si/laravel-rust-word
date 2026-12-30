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

A limit of -1 replaces every occurrence. A positive limit applies separately to the body and each header and footer. Use literal text for values. The package escapes XML characters and converts line endings into Word line breaks.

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

## Next

See [Migrating from PHP](migrating-from-php.md) for the behavioural contract.
