//! Cheap text cleanup before chunking.

/// Join `word-\nword` when the continuation starts with a lowercase letter.
pub fn repair_hyphenation_linebreaks(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let chars: Vec<char> = text.chars().collect();
    let mut index = 0;
    while index < chars.len() {
        if chars[index] == '-'
            && index + 1 < chars.len()
            && (chars[index + 1] == '\n' || chars[index + 1] == '\r')
        {
            let mut next = index + 1;
            while next < chars.len() && (chars[next] == '\n' || chars[next] == '\r') {
                next += 1;
            }
            if next < chars.len() {
                let continuation = chars[next];
                if continuation.is_ascii_lowercase() {
                    index = next;
                    continue;
                }
            }
        }
        out.push(chars[index]);
        index += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn joins_linebreak_hyphenation() {
        let fixed = repair_hyphenation_linebreaks("approxi-\nmate value");
        assert_eq!(fixed, "approximate value");
    }

    #[test]
    fn keeps_em_dash_breaks() {
        let fixed = repair_hyphenation_linebreaks("end-\nStart");
        assert_eq!(fixed, "end-\nStart");
    }
}