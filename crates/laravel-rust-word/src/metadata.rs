use crate::{
    docx::{Parts, invalid, literal},
    parts::RELNS,
    template::parse,
};
use std::{collections::HashSet, io};
const DC: &str = "http://purl.org/dc/elements/1.1/";
const CORE: &str = "http://schemas.openxmlformats.org/package/2006/metadata/core-properties";
const PROPS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/";
/// Standard document metadata with ordered custom properties.
#[derive(Default, Debug, Clone)]
pub struct Properties {
    /// Original author.
    pub creator: String,
    /// Document title.
    pub title: String,
    /// Description.
    pub description: String,
    /// Subject.
    pub subject: String,
    /// Keywords.
    pub keywords: String,
    /// Category.
    pub category: String,
    /// Last editor.
    pub last_modified_by: String,
    /// Company.
    pub company: String,
    /// Manager.
    pub manager: String,
    /// Named custom properties in insertion order.
    pub custom: Vec<(String, Property)>,
}
/// Typed document property.
#[derive(Debug, Clone)]
pub enum Property {
    /// Unicode string.
    Text(String),
    /// Signed four-byte integer.
    Integer(i32),
    /// Finite floating point value.
    Float(f64),
    /// Boolean.
    Bool(bool),
    /// UTC timestamp in Unix seconds.
    Date(i64),
}
fn element(x: &mut String, k: &str, v: &str) -> io::Result<()> {
    if !v.is_empty() {
        x.push_str(&format!("<{k}>"));
        literal(x, v)?;
        x.push_str(&format!("</{k}>"));
    }
    Ok(())
}
impl Properties {
    pub(crate) fn core(&self, odt: bool) -> io::Result<String> {
        let mut x = if odt {
            format!(
                r#"<office:document-meta xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:dc="{DC}" office:version="1.2"><office:meta>"#
            )
        } else {
            format!(r#"<cp:coreProperties xmlns:cp="{CORE}" xmlns:dc="{DC}">"#)
        };
        for (k, v) in [
            ("dc:creator", &self.creator),
            ("dc:title", &self.title),
            ("dc:description", &self.description),
            ("dc:subject", &self.subject),
        ] {
            element(&mut x, k, v)?;
        }
        if odt {
            x.push_str("</office:meta></office:document-meta>");
        } else {
            for (k, v) in [
                ("cp:keywords", &self.keywords),
                ("cp:category", &self.category),
                ("cp:lastModifiedBy", &self.last_modified_by),
            ] {
                element(&mut x, k, v)?;
            }
            x.push_str("</cp:coreProperties>");
        }
        Ok(x)
    }
    pub(crate) fn write(&self, parts: &mut Parts, types: &mut String) -> io::Result<()> {
        let mut rels = String::from_utf8(
            parts
                .remove("_rels/.rels")
                .ok_or_else(|| invalid("missing package relationships"))?,
        )
        .map_err(|_| invalid("invalid package relationships"))?;
        rels.truncate(rels.len() - "</Relationships>".len());
        let mut put = |name: &str, role: &str, mime: &str, text: String| {
            rels.push_str(&format!(
                r#"<Relationship Id="{name}" Type="{role}" Target="docProps/{name}.xml"/>"#
            ));
            types.push_str(&format!(r#"<Override PartName="/docProps/{name}.xml" ContentType="application/vnd.openxmlformats-{mime}+xml"/>"#));
            parts.insert(format!("docProps/{name}.xml"), text.into_bytes());
        };
        put(
            "core",
            "http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties",
            "package.core-properties",
            self.core(false)?,
        );
        let mut app = format!(r#"<Properties xmlns="{PROPS}extended-properties">"#);
        element(&mut app, "Company", &self.company)?;
        element(&mut app, "Manager", &self.manager)?;
        app.push_str("</Properties>");
        put(
            "app",
            &format!("{RELNS}/extended-properties"),
            "officedocument.extended-properties",
            app,
        );
        if !self.custom.is_empty() {
            let mut x =
                format!(r#"<Properties xmlns="{PROPS}custom-properties" xmlns:vt="{PROPS}docPropsVTypes">"#);
            let mut seen = HashSet::new();
            for (i, (name, v)) in self.custom.iter().enumerate() {
                if name.is_empty() || !seen.insert(name) {
                    return Err(invalid("invalid property name"));
                }
                x.push_str(&format!(
                    r#"<property fmtid="{{D5CDD505-2E9C-101B-9397-08002B2CF9AE}}" pid="{}" name=""#,
                    i + 2
                ));
                literal(&mut x, name)?;
                x.push_str("\">");
                let (tag, value) = match v {
                    Property::Text(t) => ("lpwstr", t.clone()),
                    Property::Integer(n) => ("i4", n.to_string()),
                    Property::Float(n) if n.is_finite() => ("r8", n.to_string()),
                    Property::Float(_) => return Err(invalid("invalid property number")),
                    Property::Bool(b) => ("bool", b.to_string()),
                    Property::Date(s) => {
                        let dt = time::OffsetDateTime::from_unix_timestamp(*s)
                            .map_err(|_| invalid("invalid property date"))?;
                        (
                            "filetime",
                            format!(
                                "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}+00:00",
                                dt.year(),
                                u8::from(dt.month()),
                                dt.day(),
                                dt.hour(),
                                dt.minute(),
                                dt.second()
                            ),
                        )
                    }
                };
                x.push_str(&format!("<vt:{tag}>"));
                literal(&mut x, &value)?;
                x.push_str(&format!("</vt:{tag}></property>"));
            }
            x.push_str("</Properties>");
            put(
                "custom",
                &format!("{RELNS}/custom-properties"),
                "officedocument.custom-properties",
                x,
            );
        }
        rels.push_str("</Relationships>");
        parts.insert("_rels/.rels".into(), rels.into_bytes());
        Ok(())
    }
    pub(crate) fn read(&mut self, bytes: Option<&Vec<u8>>) -> io::Result<()> {
        let Some(bytes) = bytes else { return Ok(()) };
        let doc = parse(bytes)?;
        for n in doc.descendants().filter(|n| n.is_element()) {
            let Some(v) = n.text() else { continue };
            let field = match (n.tag_name().namespace(), n.tag_name().name()) {
                (Some(DC), "creator") => &mut self.creator,
                (Some(DC), "title") => &mut self.title,
                (Some(DC), "description") => &mut self.description,
                (Some(DC), "subject") => &mut self.subject,
                (Some(CORE), "keywords") => &mut self.keywords,
                (Some(CORE), "category") => &mut self.category,
                (Some(CORE), "lastModifiedBy") => &mut self.last_modified_by,
                (
                    Some("http://schemas.openxmlformats.org/officeDocument/2006/extended-properties"),
                    "Company",
                ) => &mut self.company,
                (
                    Some("http://schemas.openxmlformats.org/officeDocument/2006/extended-properties"),
                    "Manager",
                ) => &mut self.manager,
                _ => continue,
            };
            *field = v.into();
        }
        Ok(())
    }
}
