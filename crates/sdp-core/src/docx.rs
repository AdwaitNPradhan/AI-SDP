use std::io::{Cursor, Read as _};

use quick_xml::Reader;
use quick_xml::events::Event;

use crate::StoreError;

/// Largest `word/document.xml` we inflate; client documents are untrusted (zip bombs).
pub const MAX_DOCUMENT_XML: u64 = 32 * 1024 * 1024;

/// Paragraph text of `word/document.xml` as Markdown: Heading1-3 become `#`-`###`,
/// numbered or bulleted paragraphs become `- `. Tables, images and comments are skipped.
pub fn docx_to_markdown(bytes: &[u8]) -> Result<String, StoreError> {
    let bad = |e: &dyn std::fmt::Display| StoreError::Json(format!("not a readable .docx: {e}"));
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|e| bad(&e))?;
    let mut xml = String::new();
    // Cap what is actually inflated; the size the archive declares can lie.
    zip.by_name("word/document.xml").map_err(|e| bad(&e))?.take(MAX_DOCUMENT_XML + 1).read_to_string(&mut xml)?;
    if xml.len() as u64 > MAX_DOCUMENT_XML {
        return Err(bad(&"word/document.xml is too large"));
    }

    let mut reader = Reader::from_str(&xml);
    let mut paras: Vec<String> = Vec::new();
    let (mut text, mut prefix, mut in_t) = (String::new(), "", false);
    loop {
        match reader.read_event().map_err(|e| bad(&e))? {
            Event::Start(e) | Event::Empty(e) => match e.name().as_ref() {
                "w:p" => (text, prefix) = (String::new(), ""),
                "w:t" => in_t = true,
                "w:numPr" => prefix = "- ",
                "w:pStyle" => {
                    if let Some(v) = e.try_get_attribute("w:val").ok().flatten() {
                        prefix = match v.value.as_ref() {
                            "Heading1" | "Title" => "# ",
                            "Heading2" => "## ",
                            "Heading3" => "### ",
                            _ => prefix,
                        };
                    }
                }
                _ => {}
            },
            Event::Text(e) if in_t => text.push_str(&e.xml10_content()),
            Event::GeneralRef(r) if in_t => {
                let name: &str = r.as_ref();
                if let Some(c) = r.resolve_char_ref().map_err(|e| bad(&e))? {
                    text.push(c);
                } else if let Some(s) = quick_xml::escape::resolve_predefined_entity(name) {
                    text.push_str(s);
                }
            }
            Event::End(e) => match e.name().as_ref() {
                "w:t" => in_t = false,
                "w:p" => {
                    // Take the text so a stray or nested close cannot emit it twice.
                    let t = std::mem::take(&mut text);
                    if !t.trim().is_empty() {
                        paras.push(format!("{prefix}{}", t.trim()));
                    }
                }
                _ => {}
            },
            Event::Eof => break,
            _ => {}
        }
    }
    Ok(if paras.is_empty() { String::new() } else { paras.join("\n\n") + "\n" })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write as _;

    /// Builds a minimal .docx in memory. `style` is "" (plain), "list", or a style id like "Heading1".
    fn build_docx(paras: &[(&str, &str)]) -> Vec<u8> {
        let mut body = String::new();
        for (style, text) in paras {
            let ppr = match *style {
                "" => String::new(),
                "list" => r#"<w:pPr><w:numPr><w:ilvl w:val="0"/><w:numId w:val="1"/></w:numPr></w:pPr>"#.to_string(),
                s => format!(r#"<w:pPr><w:pStyle w:val="{s}"/></w:pPr>"#),
            };
            // Split the text over two runs to prove runs are joined.
            let (a, b) = text.split_at(text.find(' ').unwrap_or(text.len()));
            body.push_str(&format!(
                r#"<w:p>{ppr}<w:r><w:t xml:space="preserve">{a}</w:t></w:r><w:r><w:t>{b}</w:t></w:r></w:p>"#
            ));
        }
        body.push_str("<w:p></w:p>");
        let xml = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>{body}</w:body></w:document>"#
        );
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        zip.start_file("word/document.xml", zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(xml.as_bytes()).unwrap();
        zip.finish().unwrap().into_inner()
    }

    #[test]
    fn converts_headings_lists_and_text() {
        let doc = build_docx(&[("Heading1", "Goals"), ("", "Ship fast."), ("list", "Login")]);
        assert_eq!(docx_to_markdown(&doc).unwrap(), "# Goals\n\nShip fast.\n\n- Login\n");
    }

    #[test]
    fn heading_levels_and_entities() {
        let doc = build_docx(&[("Heading2", "Scope"), ("Heading3", "A &amp; B")]);
        assert_eq!(docx_to_markdown(&doc).unwrap(), "## Scope\n\n### A & B\n");
    }

    #[test]
    fn rejects_non_docx() {
        assert!(docx_to_markdown(b"not a zip").is_err());
    }

    #[test]
    fn oversized_document_is_refused() {
        let pad = " ".repeat(MAX_DOCUMENT_XML as usize + 1);
        let xml = format!("<w:document><w:body><w:p><w:r><w:t>x</w:t></w:r></w:p>{pad}</w:body></w:document>");
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        zip.start_file("word/document.xml", zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(xml.as_bytes()).unwrap();
        let doc = zip.finish().unwrap().into_inner();
        assert!(doc.len() < 1_000_000, "fixture should be a small compressed file");
        assert!(docx_to_markdown(&doc).unwrap_err().to_string().contains("too large"));
    }

    #[test]
    fn nested_paragraph_closes_do_not_repeat_text() {
        let text = "x".repeat(1000);
        let closes = "</w:p>".repeat(500);
        let xml = format!(
            "<w:document><w:body>{}<w:r><w:t>{text}</w:t></w:r>{closes}</w:body></w:document>",
            "<w:p>".repeat(500)
        );
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        zip.start_file("word/document.xml", zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(xml.as_bytes()).unwrap();
        let md = docx_to_markdown(&zip.finish().unwrap().into_inner()).unwrap();
        assert_eq!(md, format!("{text}\n"));
    }
}
