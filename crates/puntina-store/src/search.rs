// SPDX-License-Identifier: GPL-3.0-or-later

/// Turns what the user typed into an FTS5 expression that matches the beginning
/// of every word, or `None` if there is nothing to search for.
///
/// Splitting on everything but letters and digits, as the FTS5 tokenizer does,
/// also keeps the operators of the FTS5 query language out of the expression.
pub(crate) fn expression(query: &str) -> Option<String> {
    let words: Vec<String> = query
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(|word| format!("\"{word}\"*"))
        .collect();
    (!words.is_empty()).then(|| words.join(" "))
}

#[cfg(test)]
mod tests {
    use super::expression;

    #[test]
    fn every_word_becomes_a_prefix() {
        assert_eq!(expression(" latte  pane ").as_deref(), Some("\"latte\"* \"pane\"*"));
    }

    #[test]
    fn query_syntax_is_not_interpreted() {
        assert_eq!(expression("a\" OR b*").as_deref(), Some("\"a\"* \"OR\"* \"b\"*"));
        assert_eq!(expression(" \"*-() "), None);
        assert_eq!(expression(""), None);
    }
}
