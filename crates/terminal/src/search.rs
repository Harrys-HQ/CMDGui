/// A case-insensitive match within the visible terminal grid.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchMatch {
    pub row: u16,
    pub col_start: u16,
    pub col_end: u16,
}

/// Finds all case-insensitive occurrences of `query` across visible rows.
pub fn find_matches(
    screen: &vt100::Screen,
    rows: u16,
    cols: u16,
    query: &str,
) -> Vec<SearchMatch> {
    let needle = query.trim().to_lowercase();
    if needle.is_empty() {
        return Vec::new();
    }

    let mut matches = Vec::new();
    for row in 0..rows {
        let mut line = String::with_capacity(cols as usize);
        for col in 0..cols {
            let ch = screen
                .cell(row, col)
                .and_then(|c| c.contents().chars().next())
                .unwrap_or(' ');
            line.push(ch);
        }

        let lower = line.to_lowercase();
        let mut start_byte = 0;
        while let Some(rel) = lower[start_byte..].find(&needle) {
            let byte_pos = start_byte + rel;
            let col_start = lower[..byte_pos].chars().count() as u16;
            let match_chars = needle.chars().count() as u16;
            matches.push(SearchMatch {
                row,
                col_start,
                col_end: col_start.saturating_add(match_chars),
            });
            start_byte = byte_pos + needle.len().max(1);
        }
    }

    matches
}

/// A parsed file path target (with optional `:line[:col]`) extracted from terminal text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileTarget {
    pub path: String,
    pub line: Option<u32>,
    pub col: Option<u32>,
}

/// Extracts a `file[:line[:col]]` target covering `col` on a row string, if any.
pub fn extract_file_target_at(row_text: &str, col: usize) -> Option<FileTarget> {
    let bytes = row_text.as_bytes();
    let char_indices: Vec<(usize, char)> = row_text.char_indices().collect();
    if col >= char_indices.len() {
        return None;
    }

    let is_delim = |c: char| {
        c.is_whitespace() || matches!(c, '"' | '\'' | '<' | '>' | '(' | ')' | '[' | ']' | ',')
    };
    if is_delim(char_indices[col].1) {
        return None;
    }

    let mut start_idx = col;
    while start_idx > 0 && !is_delim(char_indices[start_idx - 1].1) {
        start_idx -= 1;
    }
    let mut end_idx = col + 1;
    while end_idx < char_indices.len() && !is_delim(char_indices[end_idx].1) {
        end_idx += 1;
    }

    let start_byte = char_indices[start_idx].0;
    let end_byte = if end_idx < char_indices.len() {
        char_indices[end_idx].0
    } else {
        bytes.len()
    };
    let token = row_text[start_byte..end_byte].trim_end_matches([':', '.', ';']);
    if token.is_empty() || token.starts_with("http://") || token.starts_with("https://") {
        return None;
    }

    // Split optional :line[:col] from the end (preserving Windows drive prefix like C:\...)
    let mut path_part = token;
    let mut line_num: Option<u32> = None;
    let mut col_num: Option<u32> = None;

    if let Some((head, tail)) = token.rsplit_once(':')
        && let Ok(n) = tail.parse::<u32>()
        && head.len() > 1
    {
        if let Some((head2, mid)) = head.rsplit_once(':')
            && let Ok(l) = mid.parse::<u32>()
            && head2.len() > 1
        {
            path_part = head2;
            line_num = Some(l);
            col_num = Some(n);
        } else {
            path_part = head;
            line_num = Some(n);
        }
    }

    let looks_like_path = path_part.contains('/')
        || path_part.contains('\\')
        || path_part
            .rsplit_once('.')
            .is_some_and(|(_, ext)| !ext.is_empty() && ext.len() <= 6 && ext.chars().all(|c| c.is_ascii_alphanumeric()));

    looks_like_path.then(|| FileTarget {
        path: path_part.to_string(),
        line: line_num,
        col: col_num,
    })
}

/// Extracts an `http://` or `https://` URL covering `col` on a row string, if any.
pub fn extract_url_at(row_text: &str, col: usize) -> Option<String> {
    for prefix in ["https://", "http://"] {
        let mut search_from = 0;
        while let Some(rel) = row_text[search_from..].find(prefix) {
            let start = search_from + rel;
            let end = row_text[start..]
                .find(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | '<' | '>' | ')' | ']'))
                .map(|off| start + off)
                .unwrap_or(row_text.len());

            let char_start = row_text[..start].chars().count();
            let char_end = row_text[..end].chars().count();
            if col >= char_start && col < char_end {
                return Some(row_text[start..end].to_string());
            }
            search_from = end.max(start + 1);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::num::NonZeroU16;

    #[test]
    fn find_matches_locates_case_insensitive_hits() {
        let mut parser = vt100::Parser::new(
            NonZeroU16::new(5).unwrap(),
            NonZeroU16::new(40).unwrap(),
            0,
        );
        parser.process(b"Hello World\r\nhello again");
        let hits = find_matches(parser.screen(), 5, 40, "HELLO");
        assert_eq!(hits.len(), 2);
        assert_eq!(hits[0], SearchMatch { row: 0, col_start: 0, col_end: 5 });
        assert_eq!(hits[1], SearchMatch { row: 1, col_start: 0, col_end: 5 });
    }

    #[test]
    fn extract_url_at_finds_http_and_https_links() {
        let line = "Open https://github.com/Harrys-HQ/CMDGui now";
        assert_eq!(
            extract_url_at(line, 10).as_deref(),
            Some("https://github.com/Harrys-HQ/CMDGui")
        );
        assert_eq!(extract_url_at(line, 1), None);
    }

    #[test]
    fn extract_file_target_at_parses_paths_and_line_cols() {
        let line = "error at crates/terminal/src/pty.rs:42:10 in build";
        let target = extract_file_target_at(line, 15).expect("extract file target");
        assert_eq!(target.path, "crates/terminal/src/pty.rs");
        assert_eq!(target.line, Some(42));
        assert_eq!(target.col, Some(10));

        let win = r"  --> C:\Users\HarrysHQ\main.rs:12";
        let win_target = extract_file_target_at(win, 12).expect("extract win target");
        assert_eq!(win_target.path, r"C:\Users\HarrysHQ\main.rs");
        assert_eq!(win_target.line, Some(12));
        assert_eq!(win_target.col, None);
    }
}
