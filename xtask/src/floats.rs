//! Finds floats in state crates, and pointer-sized integers in their
//! types (principle 4).

/// A token and the line it is on.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Token {
    text: String,
    line: usize,
}

/// Splits source into identifiers, numbers and single punctuation
/// characters, skipping comments, strings and character literals.
fn tokens(source: &str) -> Vec<Token> {
    let chars: Vec<char> = source.chars().collect();
    let mut tokens = Vec::new();
    let (mut i, mut line) = (0, 1);
    let at = |i: usize| chars.get(i).copied().unwrap_or('\0');
    while i < chars.len() {
        let c = chars[i];
        if c == '\n' {
            line += 1;
            i += 1;
        } else if c == '/' && at(i + 1) == '/' {
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
        } else if c == '/' && at(i + 1) == '*' {
            i += 2;
            while i < chars.len() && !(chars[i] == '*' && at(i + 1) == '/') {
                line += usize::from(chars[i] == '\n');
                i += 1;
            }
            i += 2;
        } else if c == 'r'
            && (at(i + 1) == '"' || (at(i + 1) == '#' && matches!(at(i + 2), '"' | '#')))
        {
            let mut hashes = 0;
            i += 1;
            while at(i) == '#' {
                hashes += 1;
                i += 1;
            }
            i += 1;
            loop {
                if i >= chars.len() {
                    break;
                }
                if chars[i] == '"' && (1..=hashes).all(|k| at(i + k) == '#') {
                    i += 1 + hashes;
                    break;
                }
                line += usize::from(chars[i] == '\n');
                i += 1;
            }
        } else if c == '"' {
            i += 1;
            while i < chars.len() && chars[i] != '"' {
                line += usize::from(chars[i] == '\n');
                i += if chars[i] == '\\' { 2 } else { 1 };
            }
            i += 1;
        } else if c == '\'' && (at(i + 2) == '\'' || (at(i + 1) == '\\' && at(i + 3) == '\'')) {
            i += if at(i + 1) == '\\' { 4 } else { 3 };
        } else if c.is_alphanumeric() || c == '_' {
            let start = i;
            while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            tokens.push(Token {
                text: chars[start..i].iter().collect(),
                line,
            });
        } else {
            if !c.is_whitespace() {
                tokens.push(Token {
                    text: c.to_string(),
                    line,
                });
            }
            i += 1;
        }
    }
    tokens
}

/// The problems in one file: every float type or literal and, when
/// `types` is set, every `usize` or `isize` in a struct's fields.
#[must_use]
pub fn problems(path: &str, source: &str, types: bool) -> Vec<String> {
    let tokens = tokens(source);
    let mut problems = Vec::new();
    let number = |t: &Token| t.text.starts_with(|c: char| c.is_ascii_digit());
    for (index, token) in tokens.iter().enumerate() {
        let next = tokens.get(index + 1);
        let after = tokens.get(index + 2);
        let before = index.checked_sub(1).and_then(|i| tokens.get(i));
        let float_type = token.text == "f32" || token.text == "f64";
        let float_literal = number(token)
            && next.is_some_and(|t| t.text == ".")
            && after.is_some_and(number)
            && !before.is_some_and(|t| t.text == ".");
        if float_type || float_literal {
            problems.push(format!("{path}:{}: a float", token.line));
        }
    }
    let mut index = if types { 0 } else { tokens.len() };
    while index < tokens.len() {
        if tokens[index].text == "struct" {
            let open = tokens[index..]
                .iter()
                .position(|t| t.text == "{" || t.text == "(" || t.text == ";");
            let start = index + open.unwrap_or(0);
            let (opener, closer) = match tokens.get(start).map(|t| t.text.as_str()) {
                Some("{") => ("{", "}"),
                Some("(") => ("(", ")"),
                _ => {
                    index += 1;
                    continue;
                }
            };
            let mut depth = 0;
            for token in &tokens[start..] {
                index += 1;
                if token.text == opener {
                    depth += 1;
                } else if token.text == closer {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                } else if token.text == "usize" || token.text == "isize" {
                    problems.push(format!("{path}:{}: {} in a struct", token.line, token.text));
                }
            }
        }
        index += 1;
    }
    problems
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_floats_and_ignores_comments_and_strings() {
        let source = r##"
            // f32 in a comment
            /* f64
               in a block */
            let a = "f32 \" in a string";
            let b = r#"f64 "in" a raw string"#;
            let c = r"f32";
            let d = 'f';
            let e = '\n';
            fn x<'a>(t: &'a (u32, u32)) -> u32 { t.0 + 1..2 }
            let f = 1.5;
            let g: f64 = 0;
        "##;
        assert_eq!(
            problems("x.rs", source, false),
            vec!["x.rs:11: a float", "x.rs:12: a float"]
        );
    }

    #[test]
    fn finds_pointer_sized_fields() {
        let source = "
            struct A { n: u32, m: usize }
            struct B(isize);
            struct C;
            fn f() -> usize { 0 }
            struct D { inner: Vec<usize> }
            struct E((u32, isize));
        ";
        assert!(problems("y.rs", source, false).is_empty());
        assert_eq!(
            problems("y.rs", source, true),
            vec![
                "y.rs:2: usize in a struct",
                "y.rs:3: isize in a struct",
                "y.rs:6: usize in a struct",
                "y.rs:7: isize in a struct"
            ]
        );
        assert!(problems("z.rs", "struct", true).is_empty());
        assert!(problems("z.rs", "/* unterminated", true).is_empty());
        assert!(problems("z.rs", "r#\"unterminated", true).is_empty());
    }
}
