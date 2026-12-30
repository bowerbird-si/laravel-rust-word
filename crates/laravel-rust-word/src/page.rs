use crate::{Page, docx::invalid};
use std::io;
impl Page {
    /// Reset dimensions to a portrait paper size, e.g. `page.paper("Legal")?`.
    pub fn paper(&mut self, name: &str) -> io::Result<()> {
        (self.width, self.height) = match name {
            "A3" => (16838, 23811),
            "A4" => (11906, 16838),
            "A5" => (8391, 11906),
            "B5" => (9978, 14173),
            "Letter" => (12240, 15840),
            "Legal" => (12240, 20160),
            "Folio" => (12240, 18720),
            _ => return Err(invalid("unknown paper size")),
        };
        Ok(())
    }
    /// Orient the current dimensions. Pass false for portrait.
    pub fn landscape(&mut self, enabled: bool) {
        if (self.width > self.height) != enabled {
            std::mem::swap(&mut self.width, &mut self.height);
        }
    }
}
