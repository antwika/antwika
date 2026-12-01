//! Component schema files (D-11): one RON file per component.
//!
//! ```ron
//! (
//!     name: "NandOut",
//!     version: 1,
//!     fields: [(name: "level", kind: Bool)],
//! )
//! ```
#![forbid(unsafe_code)]

use antwika_domain::schema::ComponentSchema;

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
    Ok(schema)
}

#[cfg(test)]
mod tests {
    use super::*;
    use antwika_domain::schema::FieldKind;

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
}
