//! Path handling for `/`-separated data paths.

/// Joins `relative` to the folder of `file` and removes `.` and `..`
/// parts. Absolute paths are returned unchanged apart from that.
#[must_use]
pub fn resolve(file: &str, relative: &str) -> String {
    let joined = if relative.starts_with('/') {
        relative.to_string()
    } else {
        match file.rsplit_once('/') {
            Some((dir, _)) => format!("{dir}/{relative}"),
            None => relative.to_string(),
        }
    };
    let absolute = joined.starts_with('/');
    let mut parts: Vec<&str> = Vec::new();
    for part in joined.split('/') {
        match part {
            "" | "." => {}
            ".." if parts.last().is_some_and(|last| *last != "..") => {
                parts.pop();
            }
            _ => parts.push(part),
        }
    }
    let path = parts.join("/");
    if absolute { format!("/{path}") } else { path }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_relative_to_the_file() {
        assert_eq!(
            resolve("game/compositions/a.ron", "../data/x"),
            "game/data/x"
        );
        assert_eq!(resolve("a.ron", "data/./x"), "data/x");
        assert_eq!(resolve("a.ron", "../../x"), "../../x");
        assert_eq!(resolve("/srv/game/a.ron", "../x"), "/srv/x");
        assert_eq!(resolve("game/a.ron", "/abs/x"), "/abs/x");
    }
}
