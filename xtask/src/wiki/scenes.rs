//! The wiki's page of the scene tests (D-316): each test of the colony's
//! scenes, by the file it is in, with the comment it opens with, and a
//! link to watch it played back in the web app beside the wiki, each of
//! its plays if the recordings are known.

use super::{Wiki, cap, esc, human, page, prose};
use std::collections::BTreeMap;

/// A scene test: its file, its name and the comment it opens with.
pub(super) struct SceneTest {
    module: String,
    name: String,
    note: String,
}

/// The tests of a scene test file `text`, `module` by its name: each
/// `#[test]` function, and the comment lines that open it.
pub(super) fn tests(module: &str, text: &str) -> Vec<SceneTest> {
    let lines: Vec<&str> = text.lines().collect();
    let mut found = Vec::new();
    for (at, line) in lines.iter().enumerate() {
        if line.trim() != "#[test]" {
            continue;
        }
        // Past its other attributes (`#[ignore]`), to its function.
        let Some((fn_at, name)) = lines
            .iter()
            .enumerate()
            .skip(at + 1)
            .find(|(_, line)| !line.trim().starts_with("#["))
            .and_then(|(fn_at, next)| Some((fn_at, next.trim().strip_prefix("fn ")?)))
            .and_then(|(fn_at, rest)| Some((fn_at, rest.split('(').next()?)))
        else {
            continue;
        };
        let note: Vec<&str> = lines
            .iter()
            .skip(fn_at + 1)
            .map_while(|line| line.trim().strip_prefix("//"))
            .map(str::trim)
            .collect();
        found.push(SceneTest {
            module: module.to_string(),
            name: name.to_string(),
            note: super::clean(&note.join(" ")),
        });
    }
    found
}

/// Past how many plays a test's are not all linked, but the first few.
const MANY: u32 = 20;
const FEW: u32 = 3;

/// How many times each test played a scene, by `scenes.MODULE.NAME`,
/// from the recordings' file names, `TEST.N.ron`.
pub(super) fn plays(names: &[String]) -> BTreeMap<String, u32> {
    let mut plays: BTreeMap<String, u32> = BTreeMap::new();
    for name in names {
        let Some(stem) = name.strip_suffix(".ron") else {
            continue;
        };
        if let Some((test, play)) = stem.rsplit_once('.') {
            let play: u32 = play.parse().unwrap_or(0);
            let most = plays.entry(test.to_string()).or_insert(0);
            *most = (*most).max(play);
        }
    }
    plays
}

impl Wiki {
    /// The scene tests, each with its comment and links to its plays.
    pub(super) fn scenes(&self) -> String {
        let mut body = self.head(
            self.drawn("pick"),
            "the scene tests",
            "Scenes",
            "Each test of the colony's scenes, as it is written, played back in the web app: \
             the scene as the test made it, for as many ticks as it ran.",
        );
        let mut modules: Vec<&str> = self
            .scene_tests
            .iter()
            .map(|test| test.module.as_str())
            .collect();
        modules.dedup();
        for module in modules {
            body += &format!("<h2>{}</h2><ul>", esc(&cap(&human(module))));
            for test in self.scene_tests.iter().filter(|test| test.module == module) {
                let key = format!("scenes.{}.{}", test.module, test.name);
                let plays = self
                    .recordings
                    .as_ref()
                    .map_or(1, |known| known.get(&key).copied().unwrap_or(0));
                // Of a test of many plays, the first few: each recipe's
                // is watched from its recipe (D-376).
                let more = plays.saturating_sub(MANY);
                let shown = if more > 0 { FEW } else { plays };
                let mut links: Vec<String> = (1..=shown)
                    .map(|play| {
                        let label = if play == 1 {
                            "watch".to_string()
                        } else {
                            format!("play {play}")
                        };
                        format!(r#"<a href="../index.html#scene={key}.{play}">{label}</a>"#)
                    })
                    .collect();
                if more > 0 {
                    links.push(format!("and {} more", plays - FEW));
                }
                let links = if links.is_empty() {
                    r#"<span class="muted">plays no scene</span>"#.to_string()
                } else {
                    links.join(" · ")
                };
                let note = if test.note.is_empty() {
                    String::new()
                } else {
                    format!(r#"<p class="note">{}</p>"#, prose(&test.note))
                };
                body += &format!(
                    r#"<li class="rule"><h3>{}</h3>{note}<p>{links}</p></li>"#,
                    esc(&cap(&human(&test.name)))
                );
            }
            body += "</ul>";
        }
        page("the scene tests", &body)
    }
}

impl Wiki {
    /// Each scene test's title and comment, by the name its recordings
    /// carry, `scenes.MODULE.NAME`, as a RON map the web app reads to
    /// caption a play.
    pub(super) fn scene_notes(&self) -> String {
        let entries: Vec<String> = self
            .scene_tests
            .iter()
            .map(|test| {
                format!(
                    "    {:?}: ({:?}, {:?}),",
                    format!("scenes.{}.{}", test.module, test.name),
                    cap(&human(&test.name)),
                    test.note
                )
            })
            .collect();
        format!("{{\n{}\n}}\n", entries.join("\n"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scene_tests_are_read_with_the_comments_they_open_with() {
        let text = "#[test]\nfn a_dwarf_digs() {\n    // It digs (D-1).\n    // Then rests.\n    let x = 1;\n}\n\n#[test]\n#[ignore = \"slow\"]\nfn quiet() {\n    let y = 2;\n}\n#[test]\n";
        let found = tests("work", text);
        assert_eq!(found.len(), 2);
        assert_eq!(
            (found[0].name.as_str(), found[0].note.as_str()),
            ("a_dwarf_digs", "It digs. Then rests.")
        );
        assert_eq!(found[1].note, "");
        let known = plays(&[
            "scenes.work.a.1.ron".to_string(),
            "scenes.work.a.2.ron".to_string(),
            "scenes.work.b.1.ron".to_string(),
            "notes.txt".to_string(),
            "undotted.ron".to_string(),
        ]);
        assert_eq!((known["scenes.work.a"], known["scenes.work.b"]), (2, 1));
    }
}
