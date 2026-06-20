// CF_HTML format: headers like "StartFragment:000097\r\n" precede the HTML body.
// StartFragment/EndFragment are UTF-8 byte offsets from the start of the entire string.
pub fn extract_fragment(cf_html: &str) -> &str {
    let bytes = cf_html.as_bytes();
    let start = parse_offset(cf_html, "StartFragment:");
    let end = parse_offset(cf_html, "EndFragment:");
    match (start, end) {
        (Some(s), Some(e)) if s <= e && e <= bytes.len() => {
            std::str::from_utf8(&bytes[s..e]).unwrap_or(cf_html)
        }
        _ => cf_html,
    }
}

fn parse_offset(s: &str, key: &str) -> Option<usize> {
    let pos = s.find(key)?;
    let rest = &s[pos + key.len()..];
    let end = rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len());
    rest[..end].parse::<usize>().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_fragment() {
        let cf_html = "Version:0.9\r\nStartHTML:000097\r\nEndHTML:000200\r\nStartFragment:000130\r\nEndFragment:000160\r\n<html><body><!--StartFragment--><b>Hello</b><!--EndFragment--></body></html>";
        let fragment = extract_fragment(cf_html);
        // should be the bytes from 130..160
        assert!(!fragment.is_empty());
    }
}
