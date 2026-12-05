fn is_identifier_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'$'
}

/// Where the identifier ending at `end` starts, if it is one: a word that does not start with a digit.
fn identifier_start(bytes: &[u8], end: usize) -> Option<usize> {
    let start = bytes[..end]
        .iter()
        .rposition(|&byte| !is_identifier_byte(byte))
        .map_or(0, |before| before + 1);
    (start < end && !bytes[start].is_ascii_digit()).then_some(start)
}

/// The end of the name before a `.` or `?.` at `dot`, or nothing when the dot follows anything else, like a call.
fn member_owner_end(bytes: &[u8], dot: usize) -> Option<usize> {
    let end = match dot.checked_sub(1) {
        Some(question) if bytes[question] == b'?' => question,
        _ => dot,
    };
    let previous = end.checked_sub(1)?;
    is_identifier_byte(bytes[previous]).then_some(end)
}

/// A chain like `user.profile?.name` ending at the word under `column`; a member of a call (`load().name`) is left
/// out. `column` is a byte offset that may land just after the word, as a pointer on a character's right half does.
pub fn expression_at(text: &str, column: usize) -> Option<String> {
    let bytes = text.as_bytes();
    let is_identifier_at = |at: usize| bytes.get(at).copied().is_some_and(is_identifier_byte);
    let at = match is_identifier_at(column) {
        true => column,
        false => column
            .checked_sub(1)
            .filter(|&before| is_identifier_at(before))?,
    };
    let word_end = bytes[at..]
        .iter()
        .position(|&byte| !is_identifier_byte(byte))
        .map_or(bytes.len(), |offset| at + offset);
    let mut start = identifier_start(bytes, word_end)?;
    while let Some(dot) = start.checked_sub(1).filter(|&dot| bytes[dot] == b'.') {
        start = identifier_start(bytes, member_owner_end(bytes, dot)?)?;
    }
    Some(text[start..word_end].to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    const LINE: &str = "  const name = this.user?.profile.name + load().total;";

    fn at(word: &str, offset: usize) -> Option<String> {
        expression_at(LINE, LINE.find(word).expect("the word") + offset)
    }

    #[test]
    fn takes_the_member_chain_up_to_the_hovered_word() {
        assert_eq!(at("user", 1).as_deref(), Some("this.user"));
        assert_eq!(at("profile", 0).as_deref(), Some("this.user?.profile"));
        assert_eq!(at("name +", 2).as_deref(), Some("this.user?.profile.name"));
    }

    #[test]
    fn reads_the_word_just_before_the_caret() {
        assert_eq!(at("this", 4).as_deref(), Some("this"));
    }

    #[test]
    fn skips_members_of_calls_numbers_and_blanks() {
        assert_eq!(at("total", 0), None);
        assert_eq!(expression_at("x = 42;", 5), None);
        assert_eq!(expression_at("a  =  b", 2), None);
        assert_eq!(expression_at("", 0), None);
    }
}
