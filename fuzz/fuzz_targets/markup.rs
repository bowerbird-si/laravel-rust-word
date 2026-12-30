#![no_main]
use laravel_rust_word::Document;
use libfuzzer_sys::fuzz_target;
fuzz_target!(|data: &[u8]| {
    let _ = Document::from_rtf(data);
    if let Ok(s) = std::str::from_utf8(data) {
        let _ = Document::from_html(s);
    }
});
