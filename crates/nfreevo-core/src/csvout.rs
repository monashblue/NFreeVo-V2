//! CSV for Excel: UTF-8 with BOM, CRLF line ends, quotes doubled.
//! A cell that starts with = + - @ gets a leading apostrophe so a spreadsheet
//! does not run it as a formula (quotes come from user text).

const BOM: &str = "\u{feff}";

fn cell(field: &str) -> String {
    let safe = if field.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        format!("'{field}")
    } else {
        field.to_string()
    };
    if safe.contains([',', '"', '\n', '\r', ';']) {
        format!("\"{}\"", safe.replace('"', "\"\""))
    } else {
        safe
    }
}

pub fn csv_document(header: &[&str], rows: &[Vec<String>]) -> String {
    let mut out = String::from(BOM);
    let line = |fields: Vec<String>| fields.join(",") + "\r\n";
    out.push_str(&line(header.iter().map(|h| cell(h)).collect()));
    for row in rows {
        out.push_str(&line(row.iter().map(|f| cell(f)).collect()));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes_commas_and_newlines() {
        let rows = vec![vec!["a,b".to_string(), "dia bilang \"ya\"".to_string(), "baris\ndua".to_string()]];
        let csv = csv_document(&["x", "y", "z"], &rows);
        assert_eq!(csv, "\u{feff}x,y,z\r\n\"a,b\",\"dia bilang \"\"ya\"\"\",\"baris\ndua\"\r\n");
    }

    #[test]
    fn formula_cells_are_defused() {
        let rows = vec![vec!["=1+1".to_string(), "-5".to_string(), "aman".to_string()]];
        assert_eq!(csv_document(&["a", "b", "c"], &rows), "\u{feff}a,b,c\r\n'=1+1,'-5,aman\r\n");
    }

    #[test]
    fn empty_rows_give_header_only() {
        assert_eq!(csv_document(&["x"], &[]), "\u{feff}x\r\n");
    }
}
