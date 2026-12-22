//! Web links and Windows paths in note text (`parseTextLinks` in src/lib/tauriApi.ts, no Win32).

/// `(start, end, target)` as byte offsets into `text`. UNC paths are left out:
/// `sync::open_url` refuses them, so underlining one would be a dead control.
pub fn parse_links(text: &str) -> Vec<(usize, usize, &str)> {
    let drive = |s: &str| {
        let b = s.as_bytes();
        b.len() > 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && b[2] == b'\\'
    };
    let trim = |s: &str| s.trim_end_matches(['.', ',', ';', ':', '!', '?', ')', ']', '}', '"', '\'']).len();
    let mut out = Vec::new();
    let mut i = 0;
    while i < text.len() {
        let rest = &text[i..];
        let mut step = rest.chars().next().map_or(1, char::len_utf8);
        if let Some(q) = rest.strip_prefix('"').filter(|q| drive(q)) {
            if let Some(end) = q.find(['"', '\r', '\n']).filter(|&e| q.as_bytes()[e] == b'"') {
                step = end + 2;
                out.push((i, i + step, q[..end].trim()));
            }
        } else if rest.starts_with("http://") || rest.starts_with("https://") {
            let end = rest.find(|c: char| c.is_whitespace() || "<>\"".contains(c)).unwrap_or(rest.len());
            let len = trim(&rest[..end]);
            step = end;
            if len > rest.find("://").map_or(0, |p| p + 3) {
                out.push((i, i + len, &rest[..len]));
            }
        } else if drive(rest) && !text[..i].ends_with(|c: char| c.is_ascii_alphanumeric()) {
            let end = rest.find(|c: char| c.is_whitespace() || "\"<>|*?".contains(c)).unwrap_or(rest.len());
            let len = trim(&rest[..end]);
            step = end;
            if len >= 4 {
                out.push((i, i + len, &rest[..len]));
            }
        }
        i += step;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_and_paths() {
        let targets = |s| parse_links(s).into_iter().map(|l| l.2).collect::<Vec<_>>();
        assert_eq!(targets("lihat https://a.id/x, ya"), ["https://a.id/x"]);
        assert_eq!(targets("di C:\\data\\a.txt."), ["C:\\data\\a.txt"]);
        assert_eq!(targets("\"D:\\Berkas Saya\\a.pdf\" é"), ["D:\\Berkas Saya\\a.pdf"]);
        assert!(targets("https:// abcC:\\x \\\\server\\share é").is_empty());
    }
}
