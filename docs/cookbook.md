# Document recipes

Fill an order with repeating lines, store a copy before returning a Laravel response, or convert an uploaded DOCX file to ODT.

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

## Save and download an order

Enable the `laravel` feature and register `download` as a GET handler in Laravel for Rust. Configure a writable `local` disk. This example uses a fixed order number. Choose a unique storage key for each real order.

```rust
use laravel::{http::Download, storage};
use laravel_rust_word::{Document, WordConfig};

pub async fn download() -> laravel::Result<Download> {
    let mut doc = Document::default();
    doc.section().text("Order A-42");
    let cfg = WordConfig::default();
    let disk = storage::disk("local")?;
    cfg.store(&disk, "orders/A-42.docx", &doc).await?;
    Ok(cfg.download(&doc, "A-42")?)
}
```

The handler saves the document before building the response. A storage error stops the download. Pass a filename without its extension to the download method.

## Convert an upload to ODT

Validate the multipart request with a required `laravel::http::UploadedFile` field. Read its bytes with `bytes().await?` and pass the byte slice to the converter.

Pass a DOCX reader and a writable destination. Use the [upload limits](security.md#package-read-limits) when accepting files from users.

```rust
fn convert(upload: impl std::io::Read, output: impl std::io::Write) -> std::io::Result<()> {
    use laravel_rust_word::{Format, Writer};

    let doc = Format::Word2007.read(upload)?;
    let writer = Writer { format: Format::ODText, ..Writer::default() };
    writer.write(&doc, output)?;
    Ok(())
}
```

The conversion creates a new file. Keep the DOCX when you need its original layout, macros or embedded objects.
