//! Text put into a page written without a template.

/// `text` as a page shows it: nothing of it is read as a tag, nor ends the
/// attribute it is in.
pub fn escaped(text: &str) -> String {
    let mut written = String::with_capacity(text.len());
    for letter in text.chars() {
        match letter {
            '&' => written.push_str("&amp;"),
            '<' => written.push_str("&lt;"),
            '>' => written.push_str("&gt;"),
            '"' => written.push_str("&quot;"),
            '\'' => written.push_str("&#039;"),
            letter => written.push(letter),
        }
    }
    written
}
