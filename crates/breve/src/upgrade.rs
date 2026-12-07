//! Older Breve text rewritten in the current version (stories 113, 117 and 119).

use crate::parse::{ErrorKind, ParseError};

/// `text` in the current version: each bare dynamic of 0.1 bracketed where
/// it stands and an older `breve 0.x` line made current, the rest kept as
/// written. Text that still does not read is refused with its errors.
pub fn upgrade(text: &str) -> Result<String, Vec<ParseError>> {
    let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
    if let Some(line) = lines
        .iter_mut()
        .find(|l| !l.trim().is_empty() && !l.trim_start().starts_with('%'))
        && matches!(line.trim_end(), "breve 0.1" | "breve 0.2" | "breve 0.3")
    {
        *line = format!("breve {}", crate::language_version());
    }
    loop {
        let joined = joined(&lines, text);
        let errors = match crate::parse(&joined) {
            Ok(_) => return Ok(joined),
            Err(errors) => errors,
        };
        let mut fixed = false;
        for e in &errors {
            if let ErrorKind::BareDynamic { found, write } = &e.kind
                && let Some(line) = lines.get_mut(e.line - 1)
                && let Some(at) = line.char_indices().nth(e.column - 1).map(|(i, _)| i)
                && line[at..].starts_with(found.as_str())
            {
                line.replace_range(at..at + found.len(), write);
                fixed = true;
            }
        }
        if !fixed {
            return Err(errors);
        }
    }
}

/// The lines again, ending as `text` did.
fn joined(lines: &[String], text: &str) -> String {
    let mut out = lines.join("\n");
    if text.ends_with('\n') {
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bare_dynamics_are_bracketed_where_they_stand() {
        let old = "breve 0.1\n\ninstrument Vn name=\"Violin\" clef=treble\n\n% the opening\nbar 1 key=C meter=4/4\nVn:   mf C5/4 cresc( D5  E5 sfz F5 cresc)\nVn dyn: @1 p @3 ff\n";
        assert_eq!(
            upgrade(old).unwrap(),
            "breve 0.4\n\ninstrument Vn name=\"Violin\" clef=treble\n\n% the opening\nbar 1 key=C meter=4/4\nVn:   <mf> C5/4 cresc( D5  E5 <sfz> F5 cresc)\nVn dyn: @1 <p> @3 <ff>\n"
        );
    }

    #[test]
    fn older_text_gets_the_current_version_line_and_current_is_kept() {
        let text = "breve 0.2\n\ninstrument Vn name=\"Violin\" clef=treble\n\nbar 1 key=C meter=4/4\nVn: <p> C5/1\n";
        let current = text.replace("breve 0.2", "breve 0.4");
        assert_eq!(upgrade(text).unwrap(), current);
        assert_eq!(upgrade(&text.replace("0.2", "0.3")).unwrap(), current);
        assert_eq!(upgrade(&current).unwrap(), current);
        let fragment = "bar 3 key=C meter=4/4\nVn: f C5/1";
        assert_eq!(
            upgrade(fragment).unwrap(),
            "bar 3 key=C meter=4/4\nVn: <f> C5/1"
        );
    }

    #[test]
    fn other_errors_are_refused() {
        let errors = upgrade("breve 0.1\n\ninstrument Vn name=\"Violin\" clef=treble\n\nbar 1 key=C meter=4/4\nVn: mf C5/1 X\n").unwrap_err();
        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0].line, 6);
    }
}
