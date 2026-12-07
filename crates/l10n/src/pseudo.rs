//! Pseudo language `qps`: every text is about 40 percent longer and uses
//! accented letters, so screenshots reveal cut-off texts and hard-coded strings.

/// Pseudo-localize a text value. Fluent placeables (`{ ... }`) stay untouched.
pub fn pseudolocalize(text: &str) -> String {
    let mut out = String::with_capacity(text.len() * 2);
    let mut depth = 0u32;
    let mut letters = 0usize;
    for c in text.chars() {
        match c {
            '{' => {
                depth += 1;
                out.push(c);
            }
            '}' => {
                depth = depth.saturating_sub(1);
                out.push(c);
            }
            _ if depth > 0 => out.push(c),
            _ => {
                if c.is_alphanumeric() {
                    letters += 1;
                }
                out.push(accent(c));
            }
        }
    }
    let pad = (letters * 4).div_ceil(10);
    let lead = out.len() - out.trim_start().len();
    let (indent, body) = out.split_at(lead);
    format!("{indent}[{body} {}]", "~".repeat(pad.max(1)))
}

fn accent(c: char) -> char {
    match c {
        'a' => 'á',
        'e' => 'é',
        'i' => 'í',
        'o' => 'ö',
        'u' => 'ü',
        'c' => 'ç',
        'n' => 'ñ',
        'y' => 'ý',
        'A' => 'Å',
        'E' => 'É',
        'I' => 'Î',
        'O' => 'Ø',
        'U' => 'Ü',
        'C' => 'Ç',
        'N' => 'Ñ',
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_placeables() {
        let p = pseudolocalize("Need { $needed } coins");
        assert!(p.contains("{ $needed }"));
        assert!(p.starts_with("[Ñééd"));
    }
}
