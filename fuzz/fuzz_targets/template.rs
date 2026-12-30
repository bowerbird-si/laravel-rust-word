#![no_main]
use laravel_rust_word::Document;
use libfuzzer_sys::fuzz_target;
use laravel_rust_word::Template;
fuzz_target!(|data: &[u8]| {
    let mut doc = Document::default();
    doc.section().text(&String::from_utf8_lossy(data));
    if let Ok(mut t) = Template::open(data).or_else(|_| Template::open(&doc.docx()?)) {
        let _ = t.variables();
        let _ = t.set_value("x", "<&\r\n🌍", -1);
        let _ = t.clone_block("group", 2, true);
        let _ = t.clone_row("x", 2);
        let _ = t.delete_row("x");
        let _ = t.save();
    }
});
