//! Questions to the user on the console. Every question defaults to No (CLI-2).

use std::io::{BufRead, IsTerminal, Write};

/// Environment variable that makes a piped stdin count as interactive. It exists so tests can
/// drive the prompt; a script that wants no prompt passes `--yes`.
pub const ASSUME_INTERACTIVE: &str = "RETIME_ASSUME_INTERACTIVE";

/// True when stdin is a terminal (or the test variable is set).
pub fn interactive() -> bool {
    std::io::stdin().is_terminal() || std::env::var_os(ASSUME_INTERACTIVE).is_some()
}

/// Asks `question` and reads one line. Only `y` or `yes` (any case) answers Yes; an empty line,
/// anything else and the end of input answer No.
pub fn confirm(input: &mut impl BufRead, out: &mut impl Write, question: &str) -> bool {
    let _ = write!(out, "{question} [y/N] ");
    let _ = out.flush();
    let mut line = String::new();
    match input.read_line(&mut line) {
        Ok(n) if n > 0 => matches!(line.trim().to_ascii_lowercase().as_str(), "y" | "yes"),
        _ => false,
    }
}

/// `confirm` on the real stdin and stderr.
pub fn ask(question: &str) -> bool {
    let stdin = std::io::stdin();
    confirm(&mut stdin.lock(), &mut std::io::stderr().lock(), question)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn answer(text: &str) -> (bool, String) {
        let mut out = Vec::new();
        let r = confirm(
            &mut Cursor::new(text.as_bytes().to_vec()),
            &mut out,
            "Write 3 files?",
        );
        (r, String::from_utf8(out).expect("utf8"))
    }

    #[test]
    fn the_default_answer_is_no() {
        assert!(!answer("\n").0, "an empty line is No");
        assert!(!answer("").0, "the end of input is No");
        assert!(!answer("n\n").0);
        assert!(!answer("maybe\n").0);
        assert!(!answer("yep\n").0);
    }

    #[test]
    fn only_y_and_yes_answer_yes() {
        assert!(answer("y\n").0);
        assert!(answer("Y\r\n").0);
        assert!(answer(" yes \n").0);
        assert!(answer("YES\n").0);
    }

    #[test]
    fn the_question_shows_the_default() {
        assert_eq!(answer("\n").1, "Write 3 files? [y/N] ");
    }
}
