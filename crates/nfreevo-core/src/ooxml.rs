//! XML parts for a minimal .xlsx and .docx. The caller zips them in the order given.

pub struct Part {
    pub path: &'static str,
    pub xml: String,
}

pub enum Cell {
    Text(String),
    Num(i64),
}

pub enum Block {
    Title(String),
    Heading(String),
    Label(String),
    Body(String),
}

const DECL: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n";
const REL_NS: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
const OFFICE_REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const CONTENT_TYPES_NS: &str = "http://schemas.openxmlformats.org/package/2006/content-types";
/// Excel rejects a cell longer than this.
const MAX_CELL_CHARS: usize = 32767;

/// Escapes text for XML and drops characters XML 1.0 cannot hold.
fn esc(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\t' | '\n' | '\r' => out.push(c),
            c if (c as u32) < 0x20 || c == '\u{fffe}' || c == '\u{ffff}' => {}
            c => out.push(c),
        }
    }
    out
}

fn part(path: &'static str, body: String) -> Part {
    Part { path, xml: format!("{DECL}{body}") }
}

fn root_rels(target: &str) -> String {
    format!(
        "<Relationships xmlns=\"{REL_NS}\"><Relationship Id=\"rId1\" Type=\"{OFFICE_REL}/officeDocument\" Target=\"{target}\"/></Relationships>"
    )
}

/// A, B, ... Z, AA, AB, ... for a zero-based column index.
fn column_name(mut index: usize) -> String {
    let mut name = Vec::new();
    loop {
        name.push(b'A' + (index % 26) as u8);
        if index < 26 {
            break;
        }
        index = index / 26 - 1;
    }
    name.reverse();
    String::from_utf8(name).unwrap_or_default()
}

fn text_cell(reference: &str, style: u8, text: &str) -> String {
    let clipped: String = text.chars().take(MAX_CELL_CHARS).collect();
    format!("<c r=\"{reference}\" t=\"inlineStr\" s=\"{style}\"><is><t xml:space=\"preserve\">{}</t></is></c>", esc(&clipped))
}

/// One sheet: bold frozen header row, wrapped text cells, numbers kept as numbers.
pub fn xlsx_parts(sheet_name: &str, header: &[&str], rows: &[Vec<Cell>]) -> Vec<Part> {
    let mut data = String::new();
    data.push_str("<row r=\"1\">");
    for (i, h) in header.iter().enumerate() {
        data.push_str(&text_cell(&format!("{}1", column_name(i)), 1, h));
    }
    data.push_str("</row>");
    for (n, row) in rows.iter().enumerate() {
        data.push_str(&format!("<row r=\"{}\">", n + 2));
        for (i, cell) in row.iter().enumerate() {
            let reference = format!("{}{}", column_name(i), n + 2);
            match cell {
                Cell::Text(t) => data.push_str(&text_cell(&reference, 2, t)),
                Cell::Num(v) => data.push_str(&format!("<c r=\"{reference}\"><v>{v}</v></c>")),
            }
        }
        data.push_str("</row>");
    }
    let cols = format!("<cols><col min=\"1\" max=\"{}\" width=\"30\" customWidth=\"1\"/></cols>", header.len().max(1));
    let main_ns = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
    let sheet = format!(
        "<worksheet xmlns=\"{main_ns}\"><sheetViews><sheetView workbookViewId=\"0\"><pane ySplit=\"1\" topLeftCell=\"A2\" activePane=\"bottomLeft\" state=\"frozen\"/></sheetView></sheetViews>{cols}<sheetData>{data}</sheetData></worksheet>"
    );
    vec![
        part(
            "[Content_Types].xml",
            format!(
                "<Types xmlns=\"{CONTENT_TYPES_NS}\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Override PartName=\"/xl/workbook.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml\"/><Override PartName=\"/xl/worksheets/sheet1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml\"/><Override PartName=\"/xl/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml\"/></Types>"
            ),
        ),
        part("_rels/.rels", root_rels("xl/workbook.xml")),
        part(
            "xl/workbook.xml",
            format!(
                "<workbook xmlns=\"{main_ns}\" xmlns:r=\"{OFFICE_REL}\"><sheets><sheet name=\"{}\" sheetId=\"1\" r:id=\"rId1\"/></sheets></workbook>",
                esc(sheet_name)
            ),
        ),
        part(
            "xl/_rels/workbook.xml.rels",
            format!(
                "<Relationships xmlns=\"{REL_NS}\"><Relationship Id=\"rId1\" Type=\"{OFFICE_REL}/worksheet\" Target=\"worksheets/sheet1.xml\"/><Relationship Id=\"rId2\" Type=\"{OFFICE_REL}/styles\" Target=\"styles.xml\"/></Relationships>"
            ),
        ),
        part(
            "xl/styles.xml",
            format!(
                "<styleSheet xmlns=\"{main_ns}\"><fonts count=\"2\"><font><sz val=\"11\"/><name val=\"Calibri\"/></font><font><b/><sz val=\"11\"/><name val=\"Calibri\"/></font></fonts><fills count=\"2\"><fill><patternFill patternType=\"none\"/></fill><fill><patternFill patternType=\"gray125\"/></fill></fills><borders count=\"1\"><border><left/><right/><top/><bottom/><diagonal/></border></borders><cellStyleXfs count=\"1\"><xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"0\"/></cellStyleXfs><cellXfs count=\"3\"><xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"0\" xfId=\"0\"/><xf numFmtId=\"0\" fontId=\"1\" fillId=\"0\" borderId=\"0\" xfId=\"0\" applyFont=\"1\"/><xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"0\" xfId=\"0\" applyAlignment=\"1\"><alignment vertical=\"top\" wrapText=\"1\"/></xf></cellXfs><cellStyles count=\"1\"><cellStyle name=\"Normal\" xfId=\"0\" builtinId=\"0\"/></cellStyles></styleSheet>"
            ),
        ),
        part("xl/worksheets/sheet1.xml", sheet),
    ]
}

fn paragraph(style: &str, text: &str) -> String {
    let clean = esc(text).replace("\r\n", "\n").replace('\r', "\n");
    let runs: Vec<String> = clean.split('\n').map(|line| format!("<w:t xml:space=\"preserve\">{line}</w:t>")).collect();
    format!("<w:p><w:pPr><w:pStyle w:val=\"{style}\"/></w:pPr><w:r>{}</w:r></w:p>", runs.join("<w:br/>"))
}

pub fn docx_parts(blocks: &[Block]) -> Vec<Part> {
    let mut body = String::new();
    for b in blocks {
        body.push_str(&match b {
            Block::Title(t) => paragraph("Title", t),
            Block::Heading(t) => paragraph("Heading1", t),
            Block::Label(t) => paragraph("Label", t),
            Block::Body(t) => paragraph("Quote", t),
        });
    }
    let w_ns = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
    let document = format!(
        "<w:document xmlns:w=\"{w_ns}\"><w:body>{body}<w:sectPr><w:pgSz w:w=\"11906\" w:h=\"16838\"/><w:pgMar w:top=\"1440\" w:right=\"1440\" w:bottom=\"1440\" w:left=\"1440\" w:header=\"708\" w:footer=\"708\" w:gutter=\"0\"/></w:sectPr></w:body></w:document>"
    );
    let styles = format!(
        "<w:styles xmlns:w=\"{w_ns}\"><w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii=\"Calibri\" w:hAnsi=\"Calibri\" w:cs=\"Calibri\"/><w:sz w:val=\"22\"/><w:lang w:val=\"id-ID\"/></w:rPr></w:rPrDefault><w:pPrDefault><w:pPr><w:spacing w:after=\"120\" w:line=\"276\" w:lineRule=\"auto\"/></w:pPr></w:pPrDefault></w:docDefaults>\
<w:style w:type=\"paragraph\" w:default=\"1\" w:styleId=\"Normal\"><w:name w:val=\"Normal\"/><w:qFormat/></w:style>\
<w:style w:type=\"paragraph\" w:styleId=\"Title\"><w:name w:val=\"Title\"/><w:basedOn w:val=\"Normal\"/><w:next w:val=\"Normal\"/><w:qFormat/><w:pPr><w:spacing w:after=\"200\"/></w:pPr><w:rPr><w:b/><w:sz w:val=\"40\"/></w:rPr></w:style>\
<w:style w:type=\"paragraph\" w:styleId=\"Heading1\"><w:name w:val=\"heading 1\"/><w:basedOn w:val=\"Normal\"/><w:next w:val=\"Normal\"/><w:qFormat/><w:pPr><w:keepNext/><w:spacing w:before=\"360\" w:after=\"120\"/><w:outlineLvl w:val=\"0\"/></w:pPr><w:rPr><w:b/><w:sz w:val=\"30\"/></w:rPr></w:style>\
<w:style w:type=\"paragraph\" w:customStyle=\"1\" w:styleId=\"Label\"><w:name w:val=\"Label\"/><w:basedOn w:val=\"Normal\"/><w:next w:val=\"Quote\"/><w:pPr><w:keepNext/><w:spacing w:before=\"160\" w:after=\"40\"/></w:pPr><w:rPr><w:b/><w:sz w:val=\"20\"/></w:rPr></w:style>\
<w:style w:type=\"paragraph\" w:styleId=\"Quote\"><w:name w:val=\"Quote\"/><w:basedOn w:val=\"Normal\"/><w:qFormat/><w:pPr><w:ind w:left=\"567\"/></w:pPr></w:style></w:styles>"
    );
    vec![
        part(
            "[Content_Types].xml",
            format!(
                "<Types xmlns=\"{CONTENT_TYPES_NS}\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Override PartName=\"/word/document.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml\"/><Override PartName=\"/word/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml\"/></Types>"
            ),
        ),
        part("_rels/.rels", root_rels("word/document.xml")),
        part(
            "word/_rels/document.xml.rels",
            format!("<Relationships xmlns=\"{REL_NS}\"><Relationship Id=\"rId1\" Type=\"{OFFICE_REL}/styles\" Target=\"styles.xml\"/></Relationships>"),
        ),
        part("word/styles.xml", styles),
        part("word/document.xml", document),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn xml_of<'a>(parts: &'a [Part], path: &str) -> &'a str {
        &parts.iter().find(|p| p.path == path).unwrap().xml
    }

    #[test]
    fn column_names_roll_over_after_z() {
        assert_eq!(column_name(0), "A");
        assert_eq!(column_name(25), "Z");
        assert_eq!(column_name(26), "AA");
        assert_eq!(column_name(27), "AB");
        assert_eq!(column_name(701), "ZZ");
        assert_eq!(column_name(702), "AAA");
    }

    #[test]
    fn escaping_drops_control_characters() {
        assert_eq!(esc("a & <b> \"c\"\u{1}\u{b}\n"), "a &amp; &lt;b&gt; &quot;c&quot;\n");
    }

    #[test]
    fn xlsx_keeps_numbers_and_defuses_nothing_because_text_is_inline() {
        let rows = vec![vec![Cell::Text("=1+1 & lagi".into()), Cell::Num(7)]];
        let parts = xlsx_parts("Kutipan", &["Teks", "Jumlah"], &rows);
        let sheet = xml_of(&parts, "xl/worksheets/sheet1.xml");
        assert!(sheet.contains("<c r=\"A2\" t=\"inlineStr\" s=\"2\"><is><t xml:space=\"preserve\">=1+1 &amp; lagi</t></is></c>"));
        assert!(sheet.contains("<c r=\"B2\"><v>7</v></c>"));
        assert!(sheet.contains("<c r=\"B1\" t=\"inlineStr\" s=\"1\">"));
        assert!(xml_of(&parts, "xl/workbook.xml").contains("name=\"Kutipan\""));
        assert_eq!(parts[0].path, "[Content_Types].xml");
    }

    #[test]
    fn xlsx_clips_cells_over_the_excel_limit() {
        let rows = vec![vec![Cell::Text("é".repeat(MAX_CELL_CHARS + 50))]];
        let parts = xlsx_parts("Uji", &["Teks"], &rows);
        let sheet = xml_of(&parts, "xl/worksheets/sheet1.xml");
        assert_eq!(sheet.matches('é').count(), MAX_CELL_CHARS);
    }

    #[test]
    fn xlsx_with_no_rows_still_has_the_header() {
        let parts = xlsx_parts("Uji", &["A", "B"], &[]);
        let sheet = xml_of(&parts, "xl/worksheets/sheet1.xml");
        assert!(sheet.contains("<row r=\"1\">") && !sheet.contains("<row r=\"2\">"));
    }

    #[test]
    fn docx_splits_lines_with_breaks_and_escapes() {
        let parts = docx_parts(&[Block::Heading("Kopi & teh".into()), Block::Body("baris satu\nbaris <dua>".into())]);
        let doc = xml_of(&parts, "word/document.xml");
        assert!(doc.contains("<w:pStyle w:val=\"Heading1\"/></w:pPr><w:r><w:t xml:space=\"preserve\">Kopi &amp; teh</w:t></w:r>"));
        assert!(doc.contains("baris satu</w:t><w:br/><w:t xml:space=\"preserve\">baris &lt;dua&gt;</w:t>"));
        assert!(doc.ends_with("</w:body></w:document>"));
    }
}
