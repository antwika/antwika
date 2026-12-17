//! Golden hashes: the same states on every platform and every build.

use antwika_cli::run_with;

#[test]
fn known_worlds_reach_their_recorded_hashes() {
    let golden = include_str!("golden/hashes.ron");
    let entries: Vec<(String, u64, String)> = golden
        .lines()
        .filter(|line| line.trim_start().starts_with("(composition"))
        .map(|line| {
            let field = |name: &str| {
                let start = line.find(&format!("{name}: ")).unwrap() + name.len() + 2;
                line[start..]
                    .split([',', ')'])
                    .next()
                    .unwrap()
                    .trim_matches('"')
                    .to_string()
            };
            (
                field("composition"),
                field("ticks").parse().unwrap(),
                field("hash"),
            )
        })
        .collect();
    assert_eq!(entries.len(), 1);
    for (composition, ticks, hash) in entries {
        let path = format!("../../packages/fixture/compositions/{composition}");
        let args: Vec<String> = ["run", "--composition", &path, "--ticks", &ticks.to_string()]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let mut out = Vec::new();
        let mut plugins = antwika_cli::host().with("fixture", antwika_fixture::descriptor);
        run_with(&mut plugins, &args, &mut out).unwrap();
        assert_eq!(
            String::from_utf8(out).unwrap(),
            format!("tick {ticks} hash {hash}\n"),
            "{composition}"
        );
    }
}
