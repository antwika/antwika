//! Checks workspace dependencies against `boundaries.ron`.

use serde::Deserialize;

/// One rule: the crates it covers and what they may use.
#[derive(Clone, Debug, Deserialize)]
pub struct Rule {
    /// A crate name, or a prefix ending in `*`.
    pub crates: String,
    /// Workspace crates their normal dependencies may be.
    pub may_use: Vec<String>,
    /// Workspace crates their build dependencies may be.
    #[serde(default)]
    pub build: Vec<String>,
}

/// The boundaries file.
#[derive(Clone, Debug, Deserialize)]
pub struct Boundaries {
    /// Apps: nothing may depend on them.
    pub apps: Vec<String>,
    /// Crates allowed only as dev-dependencies.
    pub dev_only: Vec<String>,
    /// The rules, first match wins.
    pub rules: Vec<Rule>,
    /// Crates that hold or change state: no floats.
    pub state: Vec<String>,
    /// Crates that define state types: no pointer-sized integers in them.
    pub state_types: Vec<String>,
}

/// A dependency from `cargo metadata`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dependency {
    /// The crate depended on.
    pub name: String,
    /// `None` for normal, `Some("dev")` or `Some("build")`.
    pub kind: Option<String>,
}

/// A workspace crate and its dependencies on other workspace crates.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Package {
    /// Its name.
    pub name: String,
    /// Its manifest's folder.
    pub dir: String,
    /// Its dependencies on workspace crates.
    pub dependencies: Vec<Dependency>,
    /// Whether it builds a `cdylib` and has an `export` feature.
    pub plugin: bool,
}

/// Whether `name` matches a rule pattern.
#[must_use]
pub fn matches(pattern: &str, name: &str) -> bool {
    pattern
        .strip_suffix('*')
        .map_or(pattern == name, |prefix| name.starts_with(prefix))
}

/// Parses `boundaries.ron`.
///
/// # Errors
///
/// Text that is not a boundaries file.
pub fn parse(text: &str) -> Result<Boundaries, String> {
    ron::from_str(text).map_err(|error| format!("boundaries.ron: {error}"))
}

/// The workspace crates in `cargo metadata --format-version 1` output.
///
/// # Errors
///
/// Output that is not metadata.
pub fn packages(metadata: &str) -> Result<Vec<Package>, String> {
    let json: serde_json::Value =
        serde_json::from_str(metadata).map_err(|error| error.to_string())?;
    let members: Vec<&str> = json["workspace_members"]
        .as_array()
        .ok_or("no workspace members")?
        .iter()
        .filter_map(serde_json::Value::as_str)
        .collect();
    let all = json["packages"].as_array().ok_or("no packages")?;
    let mut workspace: Vec<&serde_json::Value> = all
        .iter()
        .filter(|p| p["id"].as_str().is_some_and(|id| members.contains(&id)))
        .collect();
    workspace.sort_by_key(|p| p["name"].as_str().unwrap_or_default().to_string());
    let names: Vec<&str> = workspace
        .iter()
        .filter_map(|p| p["name"].as_str())
        .collect();
    Ok(workspace
        .iter()
        .map(|package| {
            let dependencies = package["dependencies"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|d| {
                    let name = d["name"].as_str()?;
                    names.contains(&name).then(|| Dependency {
                        name: name.to_string(),
                        kind: d["kind"].as_str().map(str::to_string),
                    })
                })
                .collect();
            let cdylib = package["targets"]
                .as_array()
                .into_iter()
                .flatten()
                .any(|t| {
                    t["crate_types"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .any(|c| c.as_str() == Some("cdylib"))
                });
            let export = package["features"].get("export").is_some();
            let manifest = package["manifest_path"].as_str().unwrap_or_default();
            Package {
                name: package["name"].as_str().unwrap_or_default().to_string(),
                dir: manifest.trim_end_matches("/Cargo.toml").to_string(),
                dependencies,
                plugin: cdylib && export,
            }
        })
        .collect())
}

/// Every broken rule, one line each; empty when all hold.
#[must_use]
pub fn check(boundaries: &Boundaries, packages: &[Package]) -> Vec<String> {
    let mut problems = Vec::new();
    let any = |list: &[String], name: &str| list.iter().any(|pattern| matches(pattern, name));
    for package in packages {
        let Some(rule) = boundaries
            .rules
            .iter()
            .find(|rule| matches(&rule.crates, &package.name))
        else {
            problems.push(format!("{}: no rule in boundaries.ron", package.name));
            continue;
        };
        for dependency in &package.dependencies {
            let name = &dependency.name;
            let problem = if any(&boundaries.apps, name) {
                Some("an app")
            } else {
                match dependency.kind.as_deref() {
                    Some("dev") => None,
                    _ if any(&boundaries.dev_only, name) => {
                        Some("only allowed as a dev-dependency")
                    }
                    Some("build") => {
                        (!any(&rule.build, name)).then_some("not an allowed build dependency")
                    }
                    _ => (!any(&rule.may_use, name)).then_some("not allowed"),
                }
            };
            if let Some(problem) = problem {
                problems.push(format!("{} -> {name}: {problem}", package.name));
            }
        }
    }
    problems
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dependency(name: &str, kind: Option<&str>) -> Dependency {
        Dependency {
            name: name.into(),
            kind: kind.map(str::to_string),
        }
    }

    fn package(name: &str, dependencies: Vec<Dependency>) -> Package {
        Package {
            name: name.into(),
            dir: String::new(),
            dependencies,
            plugin: false,
        }
    }

    #[test]
    fn reads_the_workspace_file() {
        let boundaries = parse(include_str!("../../boundaries.ron")).unwrap();
        assert!(boundaries.apps.contains(&"antwika-cli".to_string()));
        assert!(parse("(").is_err());
    }

    #[test]
    fn finds_every_kind_of_broken_rule() {
        let boundaries = parse(
            r#"(apps: ["app"], dev_only: ["kit"], state: [], state_types: [], rules: [
                (crates: "core", may_use: []),
                (crates: "game-*", may_use: ["core"], build: ["gen"]),
                (crates: "app", may_use: ["*"]),
            ])"#,
        )
        .unwrap();
        let packages = vec![
            package(
                "core",
                vec![dependency("kit", Some("dev")), dependency("game-a", None)],
            ),
            package(
                "game-a",
                vec![
                    dependency("core", None),
                    dependency("gen", Some("build")),
                    dependency("kit", None),
                    dependency("core", Some("build")),
                    dependency("app", Some("dev")),
                ],
            ),
            package("app", vec![dependency("core", None)]),
            package("stray", vec![]),
        ];
        assert_eq!(
            check(&boundaries, &packages),
            vec![
                "core -> game-a: not allowed",
                "game-a -> kit: only allowed as a dev-dependency",
                "game-a -> core: not an allowed build dependency",
                "game-a -> app: an app",
                "stray: no rule in boundaries.ron",
            ]
        );
    }

    #[test]
    fn reads_cargo_metadata() {
        let metadata = r#"{
            "workspace_members": ["a 1", "b 1"],
            "packages": [
                {"id": "b 1", "name": "b", "manifest_path": "/w/b/Cargo.toml", "features": {"export": []},
                 "targets": [{"crate_types": ["cdylib", "rlib"]}],
                 "dependencies": [{"name": "a", "kind": null}, {"name": "serde", "kind": null}]},
                {"id": "a 1", "name": "a", "manifest_path": "/w/a/Cargo.toml", "features": {},
                 "targets": [{"crate_types": ["lib"]}], "dependencies": []},
                {"id": "serde 1", "name": "serde", "manifest_path": "/r/Cargo.toml", "features": {},
                 "targets": [], "dependencies": []}
            ]
        }"#;
        let packages = packages(metadata).unwrap();
        assert_eq!(packages.len(), 2);
        assert_eq!(packages[0], package("a", vec![]).with_dir("/w/a"));
        assert_eq!(packages[1].dependencies, vec![dependency("a", None)]);
        assert!(packages[1].plugin);
        assert!(super::packages("{").is_err());
        assert!(super::packages("{}").is_err());
        assert!(super::packages(r#"{"workspace_members": []}"#).is_err());
    }

    impl Package {
        fn with_dir(mut self, dir: &str) -> Self {
            self.dir = dir.into();
            self
        }
    }
}
