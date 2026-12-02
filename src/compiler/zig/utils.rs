/// Escape a plain (unquoted) string as a Zig string literal.
pub fn zig_escape_string(inner: &str) -> String {
    let mut out = String::from("\"");
    let mut chars = inner.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '\\' => {
                let next = chars.next();
                match next {
                    Some('n') => out.push_str("\\n"),
                    Some('t') => out.push_str("\\t"),
                    Some('r') => out.push_str("\\r"),
                    Some('0') => out.push_str("\\x00"),
                    Some('\\') => out.push_str("\\\\"),
                    Some('"') => out.push_str("\\\""),
                    Some('\'') => out.push('\''),
                    Some('x') => {
                        let mut hex = String::new();
                        while hex.len() < 2 {
                            match chars.peek() {
                                Some(&c) if c.is_ascii_hexdigit() => {
                                    hex.push(c);
                                    chars.next();
                                }
                                _ => break,
                            }
                        }
                        if let Ok(byte) = u8::from_str_radix(&hex, 16) {
                            out.push_str(&format!("\\x{:02x}", byte));
                        } else {
                            out.push_str("\\\\x");
                        }
                    }
                    Some(other) => {
                        out.push_str("\\\\");
                        out.push(other);
                    }
                    None => out.push_str("\\\\"),
                }
            }
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            ch if (ch as u32) < 0x20 || (ch as u32) == 0x7f => {
                out.push_str(&format!("\\x{:02x}", ch as u32));
            }
            ch => out.push(ch),
        }
    }
    out.push('"');
    out
}
