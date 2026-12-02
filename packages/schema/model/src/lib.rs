//! Component schema files (D-11): one RON file per component.
//!
//! ```ron
//! (
//!     name: "NandOut",
//!     version: 1,
//!     fields: [(name: "level", kind: Bool)],
//! )
//! ```
//!
//! A merged component's fields each name how contributions combine,
//! `(name: "push", kind: Fx, merge: Some(Sum))` (D-71). A number whose
//! total the engine keeps the same from tick to tick is conserved,
//! `(name: "amount", kind: U32, conserved: true)` (D-79).
#![forbid(unsafe_code)]

use antwika_domain::schema::{ComponentSchema, FieldKind};

/// Why a schema file could not be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SchemaError(pub String);

/// Parses one schema file, refusing field names that are not lowercase
/// Rust identifiers and component names that are not `UpperCamelCase`.
///
/// # Errors
///
/// Text that is not a valid schema.
pub fn parse_schema(text: &str) -> Result<ComponentSchema, SchemaError> {
    let schema: ComponentSchema =
        ron::from_str(text).map_err(|error| SchemaError(error.to_string()))?;
    let camel = schema
        .name
        .chars()
        .next()
        .is_some_and(|c| c.is_ascii_uppercase())
        && schema.name.chars().all(|c| c.is_ascii_alphanumeric());
    if !camel {
        return Err(SchemaError(format!(
            "component name `{}` is not UpperCamelCase",
            schema.name
        )));
    }
    for field in &schema.fields {
        let snake = field
            .name
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_lowercase())
            && field
                .name
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
        if !snake {
            return Err(SchemaError(format!(
                "field name `{}` is not snake_case",
                field.name
            )));
        }
    }
    // Merged (D-71): every field, each by a rule that fits its kind.
    if schema.merged() {
        for field in &schema.fields {
            match field.merge {
                Some(merge) if merge.fits(field.kind) => {}
                Some(merge) => {
                    return Err(SchemaError(format!(
                        "field `{}` cannot merge by {merge:?}",
                        field.name
                    )));
                }
                None => {
                    return Err(SchemaError(format!(
                        "field `{}` needs a merge rule, as the others have",
                        field.name
                    )));
                }
            }
        }
    }
    // Conserved (D-79): a number, whose value persists.
    let number = |kind| matches!(kind, FieldKind::U32 | FieldKind::I32 | FieldKind::Fx);
    if let Some(field) = schema
        .fields
        .iter()
        .find(|field| field.conserved && (!number(field.kind) || field.merge.is_some()))
    {
        return Err(SchemaError(format!(
            "field `{}` cannot be conserved",
            field.name
        )));
    }
    Ok(schema)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_a_schema_file() {
        let schema = parse_schema(
            r#"(name: "InputA", version: 2, fields: [(name: "source", kind: Entity)])"#,
        )
        .unwrap();
        assert_eq!(schema.name, "InputA");
        assert_eq!(schema.version, 2);
        assert_eq!(schema.fields[0].kind, FieldKind::Entity);
    }

    #[test]
    fn refuses_bad_files_and_names() {
        assert!(parse_schema("(").is_err());
        assert_eq!(
            parse_schema(r#"(name: "lower", version: 1, fields: [])"#),
            Err(SchemaError(
                "component name `lower` is not UpperCamelCase".into()
            ))
        );
        assert_eq!(
            parse_schema(r#"(name: "A", version: 1, fields: [(name: "Bad", kind: U32)])"#),
            Err(SchemaError("field name `Bad` is not snake_case".into()))
        );
    }

    #[test]
    fn merged_fields_all_merge_by_a_rule_that_fits() {
        let merged = parse_schema(
            r#"(name: "Push", version: 1, fields: [(name: "x", kind: Fx, merge: Some(Sum)), (name: "hit", kind: Bool, merge: Some(Any))])"#,
        )
        .unwrap();
        assert!(merged.merged());
        assert_eq!(
            parse_schema(
                r#"(name: "Push", version: 1, fields: [(name: "x", kind: Fx, merge: Some(Sum)), (name: "y", kind: Fx)])"#
            ),
            Err(SchemaError(
                "field `y` needs a merge rule, as the others have".into()
            ))
        );
        assert_eq!(
            parse_schema(
                r#"(name: "Push", version: 1, fields: [(name: "hit", kind: Bool, merge: Some(Sum))])"#
            ),
            Err(SchemaError("field `hit` cannot merge by Sum".into()))
        );
    }

    #[test]
    fn only_numbers_that_persist_are_conserved() {
        let energy = parse_schema(
            r#"(name: "Energy", version: 1, fields: [(name: "amount", kind: U32, conserved: true), (name: "most", kind: U32)])"#,
        )
        .unwrap();
        assert_eq!(energy.conserved(), vec![("amount", 0, FieldKind::U32)]);
        for refused in [
            r#"(name: "A", version: 1, fields: [(name: "on", kind: Bool, conserved: true)])"#,
            r#"(name: "A", version: 1, fields: [(name: "x", kind: U32, merge: Some(Sum), conserved: true)])"#,
        ] {
            assert!(
                parse_schema(refused)
                    .unwrap_err()
                    .0
                    .ends_with("cannot be conserved")
            );
        }
    }
}
