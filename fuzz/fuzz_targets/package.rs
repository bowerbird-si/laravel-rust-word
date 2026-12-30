#![no_main]
use laravel_rust_word::Document;
use libfuzzer_sys::fuzz_target;
fuzz_target!(|data: &[u8]| {
    let _ = Document::from_docx(data);
    let _ = Document::from_odt(data);
});
