//! Finds magic numbers in the colony (D-390): what weighs in what it does
//! is a setting, in its tuning or its composition, never a number in its
//! code or its minds.
//!
//! - In its code, outside tests, a constant of a whole number written
//!   out, `const X: u32 = 5;`, must say in its doc why it is no setting,
//!   on a line `/// Not tuning: …`: a number that names a thing, or a unit
//!   numbers are counted in.
//! - In its minds, an expression may write only the numbers that are no
//!   weight: none, one, and the thousandths and millionths its senses are
//!   counted in. Any other is a setting, named in the vocabulary.

/// The numbers a mind's expression may write out.
const PLAIN: [&str; 4] = ["0", "1", "1000", "1000000"];

/// What marks a constant as no setting.
const NOT_TUNING: &str = "Not tuning:";

/// Whether `value` is a whole number written out, or an integer type's
/// bound.
fn written_out(value: &str) -> bool {
    let digits = value.strip_prefix('-').unwrap_or(value);
    let number = !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit() || c == '_');
    let bound = ["::MAX", "::MIN"]
        .iter()
        .any(|end| value.strip_suffix(end).is_some_and(integer_type));
    number || bound
}

/// Whether `ty` is an integer type.
fn integer_type(ty: &str) -> bool {
    matches!(
        ty,
        "u8" | "u16"
            | "u32"
            | "u64"
            | "u128"
            | "usize"
            | "i8"
            | "i16"
            | "i32"
            | "i64"
            | "i128"
            | "isize"
    )
}

/// The name, type and value of the constant `line` declares, if it does.
fn constant(line: &str) -> Option<(&str, &str, &str)> {
    let rest = line.trim_start();
    let rest = rest
        .strip_prefix("pub(crate) ")
        .or_else(|| rest.strip_prefix("pub "))
        .unwrap_or(rest);
    let rest = rest.strip_prefix("const ")?;
    let (name, rest) = rest.split_once(':')?;
    let (ty, value) = rest.split_once('=')?;
    let value = value.trim().strip_suffix(';')?;
    Some((name.trim(), ty.trim(), value.trim()))
}

/// Whether the line at `index` starts a module of tests: `#[cfg(test)]`,
/// and after any other attributes, a `mod`.
fn tests_start(lines: &[&str], index: usize) -> bool {
    lines[index].trim() == "#[cfg(test)]"
        && lines[index + 1..]
            .iter()
            .map(|line| line.trim())
            .find(|line| !line.is_empty() && !line.starts_with("#["))
            .is_some_and(|line| {
                // Past any `pub`, `pub(crate)` or `pub(super)`.
                let item = line.strip_prefix("pub").map_or(line, |rest| {
                    rest.trim_start_matches(|c| c != ' ').trim_start()
                });
                item.starts_with("mod ")
            })
}

/// The constants of whole numbers written out in the Rust source of
/// `path`, outside its tests, that do not say why they are no setting.
pub fn problems(path: &str, source: &str) -> Vec<String> {
    let lines: Vec<&str> = source.lines().collect();
    let mut problems = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        if tests_start(&lines, index) {
            break;
        }
        let Some((name, ty, value)) = constant(line) else {
            continue;
        };
        if !integer_type(ty) || !written_out(value) {
            continue;
        }
        let said = lines[..index]
            .iter()
            .rev()
            .map(|line| line.trim())
            .take_while(|line| line.starts_with("///") || line.starts_with("#["))
            .any(|line| line.contains(NOT_TUNING));
        if !said {
            problems.push(format!(
                "{path}:{}: {name} = {value}: a setting, or say why not (`/// {NOT_TUNING} …`)",
                index + 1
            ));
        }
    }
    problems
}

/// The numbers written out in the expressions of the mind in `path`,
/// other than those that are no weight.
pub fn mind_problems(path: &str, source: &str) -> Vec<String> {
    let mut problems = Vec::new();
    for (index, line) in source.lines().enumerate() {
        let code = line.split("//").next().unwrap_or_default();
        for field in ["is", "when", "score", "pays", "count"] {
            let mut rest = code;
            let opening = format!("{field}: \"");
            while let Some(at) = rest.find(&opening) {
                let after = &rest[at + opening.len()..];
                let Some(end) = after.find('"') else {
                    break;
                };
                let expression = &after[..end];
                problems.extend(numbers(expression).into_iter().map(|number| {
                    format!(
                        "{path}:{}: {number} in `{expression}`: a setting, named in the vocabulary",
                        index + 1
                    )
                }));
                rest = &after[end + 1..];
            }
        }
    }
    problems
}

/// The numbers written out in `expression` that are a weight.
fn numbers(expression: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut word = String::new();
    for c in expression.chars().chain(std::iter::once(' ')) {
        if c.is_ascii_alphanumeric() || c == '_' {
            word.push(c);
            continue;
        }
        let number = word.chars().next().is_some_and(|c| c.is_ascii_digit());
        if number && !PLAIN.contains(&word.as_str()) {
            found.push(word.clone());
        }
        word.clear();
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_written_out_in_code_must_say_why_it_is_no_setting() {
        let source = "
/// How far a dwarf sees.
const SIGHT: u32 = 5;
/// A task's number.
/// Not tuning: a number that names it.
pub(crate) const TALKING: u32 = 5;
/// None.
const NONE: u32 = u32::MAX;
const FROM: u32 = content::FELLING;
const NAME: &str = \"5\";
/// Not tuning: a unit.
#[allow(dead_code)]
pub const MOOD: i32 = -1_000;
#[cfg(test)]
#[allow(clippy::x)]
pub(super) mod tests {
    const SLOT: usize = 3;
}
";
        assert_eq!(
            problems("x.rs", source),
            vec![
                "x.rs:3: SIGHT = 5: a setting, or say why not (`/// Not tuning: …`)",
                "x.rs:8: NONE = u32::MAX: a setting, or say why not (`/// Not tuning: …`)",
            ]
        );
    }

    #[test]
    fn a_test_only_item_does_not_end_the_code() {
        let source = "
#[cfg(test)]
impl A {}
const LATE: u64 = 7;
";
        assert_eq!(
            problems("x.rs", source),
            vec!["x.rs:4: LATE = 7: a setting, or say why not (`/// Not tuning: …`)"]
        );
    }

    #[test]
    fn a_mind_writes_out_only_numbers_that_are_no_weight() {
        let source = r#"
        // 7 in a comment
        (name: "a", is: "x * 1000 / y + 2"),
        (name: "b", when: "z > 0 && w1 < 1", score: "v * 10 - 1000000"),
"#;
        assert_eq!(
            mind_problems("m.ron", source),
            vec![
                "m.ron:3: 2 in `x * 1000 / y + 2`: a setting, named in the vocabulary",
                "m.ron:4: 10 in `v * 10 - 1000000`: a setting, named in the vocabulary",
            ]
        );
        // An expression not closed on its line is no expression.
        assert!(mind_problems("m.ron", "(name: \"c\", is: \"x * 7").is_empty());
    }
}
