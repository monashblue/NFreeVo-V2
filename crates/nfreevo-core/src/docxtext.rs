//! Plain text from the `word/document.xml` of a .docx file.
//! One line per paragraph; tabs and line breaks are kept; deleted text and fields are skipped.

fn decode_entities(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let decoded = rest.find(';').filter(|&end| end <= 10).and_then(|end| {
            let name = &rest[1..end];
            let ch = match name {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                _ => name.strip_prefix('#').and_then(|num| {
                    match num.strip_prefix(['x', 'X']) {
                        Some(hex) => u32::from_str_radix(hex, 16).ok(),
                        None => num.parse().ok(),
                    }
                    .and_then(char::from_u32)
                }),
            };
            ch.map(|c| (c, end))
        });
        match decoded {
            Some((c, end)) => {
                out.push(c);
                rest = &rest[end + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

pub fn document_xml_to_text(xml: &str) -> String {
    let mut out = String::new();
    let mut in_text = false;
    let mut rest = xml;
    while let Some(lt) = rest.find('<') {
        if in_text {
            out.push_str(&decode_entities(&rest[..lt]));
        }
        rest = &rest[lt + 1..];
        let Some(gt) = rest.find('>') else { break };
        let tag = &rest[..gt];
        rest = &rest[gt + 1..];
        let closing = tag.starts_with('/');
        let self_closing = tag.ends_with('/');
        let name = tag
            .trim_start_matches('/')
            .split(|c: char| c.is_whitespace() || c == '/')
            .next()
            .unwrap_or("");
        match (name, closing) {
            ("w:t", false) => in_text = !self_closing,
            ("w:t", true) => in_text = false,
            ("w:tab", false) => out.push('\t'),
            ("w:br" | "w:cr", false) => out.push('\n'),
            ("w:p", true) => out.push('\n'),
            ("w:p", false) if self_closing => out.push('\n'),
            _ => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paragraphs_tabs_and_breaks() {
        let xml = r#"<w:body><w:p><w:pPr><w:pStyle w:val="x"/></w:pPr><w:r><w:t>Satu</w:t></w:r><w:r><w:tab/><w:t xml:space="preserve"> dua</w:t></w:r></w:p><w:p/><w:p><w:r><w:t>Tiga</w:t><w:br/><w:t>empat</w:t></w:r></w:p></w:body>"#;
        assert_eq!(document_xml_to_text(xml), "Satu\t dua\n\nTiga\nempat\n");
    }

    #[test]
    fn entities_and_skipped_text() {
        let xml = "<w:p><w:r><w:t>A &amp; B &lt;c&gt; &#233; &#x1F600; &bogus;</w:t></w:r><w:del><w:r><w:delText>hapus</w:delText></w:r></w:del><w:instrText>FIELD</w:instrText></w:p>";
        assert_eq!(document_xml_to_text(xml), "A & B <c> \u{e9} \u{1F600} &bogus;\n");
    }

    #[test]
    fn broken_input_does_not_panic() {
        assert_eq!(document_xml_to_text("<w:p><w:t>abc"), "");
        assert_eq!(document_xml_to_text("tanpa tag"), "");
        assert_eq!(document_xml_to_text("<w:p><w:t>x</w:t></w:p"), "x");
    }
}
