//! The languages there are (D-710): that what each file has is of a text there is, says
//! all that one says, and can be drawn; and what it has nothing for yet.

use antwika_host_static::StaticHost;
use antwika_render_wgpu::appearance::parse_appearance;
use antwika_render_wgpu::font::Font;
use antwika_render_wgpu::tongue::{Tongue, heard, parse_tongue};
use antwika_runtime::Runtime;
use antwika_shell::{Assets, HELP, Session, Settings, TOUCH_HELP, View, load_assets, televised};
use antwika_storage_fs::{FsData, FsStorage};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// How many texts a language may have nothing for. Lower it as they are translated; a
/// new text asks for a word in each file.
const LACKS: usize = 0;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

/// Every file of `folder` and the folders in it.
fn files(folder: &Path) -> Vec<PathBuf> {
    let entries = std::fs::read_dir(folder).unwrap().flatten();
    let paths = entries.map(|entry| entry.path());
    paths
        .flat_map(|path| {
            if path.is_dir() {
                files(&path)
            } else {
                vec![path]
            }
        })
        .collect()
}

fn tongues() -> Vec<Tongue> {
    let folder = root().join("packages/games/colony/data/lang");
    files(&folder)
        .iter()
        .map(|file| parse_tongue(&read(file)).unwrap())
        .collect()
}

/// What the game's data says.
fn data() -> BTreeSet<String> {
    let text = read(&root().join("packages/games/colony/data/appearance.ron"));
    let (appearance, mut all) = heard(|| parse_appearance(&text));
    let inspect = appearance.unwrap().inspect.unwrap();
    let deeper = inspect.broadcast.unwrap().deeper.unwrap();
    all.extend(deeper.figures.into_iter().map(|it| it.1));
    // A mark is the same in every language.
    all.retain(|text| text.chars().filter(|it| it.is_alphabetic()).count() > 1);
    all
}

/// What the code and the page say: the literals that are asked for, and all there are.
fn code() -> (BTreeSet<String>, BTreeSet<String>) {
    let (mut asked, mut all) = (BTreeSet::new(), BTreeSet::new());
    let folders = ["packages/shell/src", "apps/web/src", "apps/web/static"];
    for file in folders.iter().flat_map(|it| files(&root().join(it))) {
        let text = read(&file);
        let text = text.split("#[cfg(test)]\nmod tests").next().unwrap();
        let page = file.extension().is_some_and(|it| it == "html");
        let parts: Vec<&str> = text.split('"').collect();
        for pair in parts.windows(2) {
            let before = pair[0].trim_end();
            let literal = pair[1].replace("\\u{", "{");
            let asks = ["say(", "fill(", "at_tick(", "said(", "dial(", "fact("];
            if asks.iter().any(|it| before.ends_with(it)) && !literal.contains('\n') {
                let word = literal.split_once("}|").map_or(&*literal, |it| it.1);
                asked.insert(word.to_string());
            }
            // The words of a button come after its sign.
            all.extend(literal.split_once('|').map(|it| it.1.to_string()));
            all.insert(literal);
        }
        // And what stands on the page itself.
        all.extend(
            page.then(|| text.split(['<', '>']).map(Into::into))
                .into_iter()
                .flatten(),
        );
    }
    let help = HELP.iter().chain(TOUCH_HELP).map(ToString::to_string);
    asked.extend(help);
    asked.retain(|text| text.chars().any(char::is_alphabetic));
    (asked, all)
}

/// The names in braces in `text`, but for the one a file may add: where what comes after
/// it goes.
fn named(text: &str) -> BTreeSet<&str> {
    let after = text.split('{').skip(1);
    let names = after.filter_map(|it| it.split('}').next());
    names.filter(|name| *name != "rest").collect()
}

#[test]
fn each_text_of_a_language_is_of_one_there_is_and_says_all_it_says() {
    let (data, (_, literals)) = (data(), code());
    let ordinals = ["{many}th", "{many}st", "{many}nd", "{many}rd"];
    let counted = |text: &str| ordinals.contains(&text) || text == "colony";
    let tongues = tongues();
    assert!(tongues.iter().any(|it| it.code == "ko"));
    for tongue in tongues {
        for (text, said) in &tongue.texts {
            let code = &tongue.code;
            let known = data.contains(text) || literals.contains(text) || counted(text);
            assert!(known || text == "a", "{code}: nothing says {text:?}");
            assert_eq!(named(text), named(said), "{code}: {text:?}");
            let open = |it: &str| (it.matches('[').count(), it.matches(']').count());
            assert_eq!(open(said).0, open(said).1, "{code}: {said:?}");
        }
    }
}

#[test]
fn a_language_lacks_no_more_than_it_may() {
    let (data, (asked, _)) = (data(), code());
    for tongue in tongues() {
        let all = data.union(&asked);
        let lacks: Vec<&String> = all.filter(|it| !tongue.texts.contains_key(*it)).collect();
        println!("{} lacks {}: {lacks:#?}", tongue.code, lacks.len());
        assert_eq!(
            lacks.len().saturating_sub(LACKS),
            0,
            "{}: {lacks:#?}",
            tongue.code
        );
    }
}

#[test]
fn every_letter_of_every_language_can_be_drawn() {
    // D-713: `scripts/letters.py` cuts the font for them.
    let font = Font::default();
    for tongue in tongues() {
        let ways = tongue.ones.values().chain(tongue.manies.values());
        let ends = tongue.endings.iter().flat_map(|it| [&it.closed, &it.open]);
        let said = tongue.texts.values().chain(ways).chain(ends);
        let letters = said.chain([&tongue.name]).flat_map(|it| it.chars());
        let none: BTreeSet<char> = letters.filter(|it| !font.has(*it)).collect();
        assert!(none.is_empty(), "{}: {none:?}", tongue.code);
    }
}

/// The colony as it begins, and how it looks.
fn colony(saves: &Path) -> (Session, Assets) {
    let host = StaticHost::new()
        .with("common_systems", common_systems::descriptor)
        .with("game_colony", game_colony::descriptor);
    let session = Session::new(
        Box::new(|| Runtime::linked(antwika_engine::api(), antwika_composition::api())),
        "../games/colony/compositions/colony.ron",
        &FsData,
        Box::new(host),
        Box::new(FsStorage::new(saves)),
    )
    .unwrap();
    let assets = load_assets(session.manifest().appearance.as_deref(), &FsData).unwrap();
    (session, assets)
}

#[test]
fn the_channel_is_told_in_korean_to_whoever_speaks_it() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, mut assets) = colony(dir.path());
    assets.words.locale = "ko-KR".into();
    session.run(300).unwrap();
    let said = televised(&assets, &mut session, (96, 54), (75.0, 75.0), |_, _| Ok(()));
    let said = said.unwrap();
    // Not how well it kept time, which is for who makes it.
    let told = said.iter().filter(|line| !line.starts_with(['p', 's']));
    for line in told.clone() {
        let line = line
            .replace("TV", "")
            .replace("VS", "")
            .replace("Antwika", "");
        let line = line.split_once("s L").map_or(line.as_str(), |it| it.1);
        assert!(!line.contains(|it: char| it.is_ascii_lowercase()), "{line}");
        assert!(!line.contains(['{', '}', '(']), "{line}");
    }
    assert!(
        told.clone().count() > 12 && said[0].contains("[딥 TV 뉴스]"),
        "{said:#?}"
    );
}

#[test]
fn another_language_is_spoken_at_once_and_the_channel_begins_again_in_it() {
    let dir = tempfile::tempdir().unwrap();
    let (session, mut assets) = colony(dir.path());
    let words = &mut assets.words;
    let code = |locale: &str| words.tongue(locale).map(|it| it.code.clone());
    for korean in ["ko", "ko-KR", "ko_KR.UTF-8"] {
        assert_eq!(code(korean).as_deref(), Some("ko"));
    }
    assert!(code("en-US").is_none() && code("").is_none());
    // The browser's, till another is chosen.
    words.locale = "ko-KR".into();
    let (device, queue) = antwika_render_wgpu::headless().unwrap();
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let (world, screen) = (session.world(), (320, 180));
    let mut view = View::new(device.clone(), queue, format, &assets, world, screen).unwrap();
    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width: screen.0,
            height: screen.1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let target = target.create_view(&wgpu::TextureViewDescriptor::default());
    let title = |view: &View| {
        let inspect = view.spoken().1.unwrap();
        inspect.broadcast.as_ref().unwrap().channel.clone()
    };
    assert_eq!((view.spoken().0, title(&view)), ("ko", "딥 TV 뉴스".into()));
    view.draw(world, &target, screen, 0.0, &session.status());
    view.toggle_channel(world);
    for (kept, code, channel) in [
        ("Language en\n", "en", "Deep TV News"),
        ("Language ko\n", "ko", "딥 TV 뉴스"),
        ("", "ko", "딥 TV 뉴스"),
    ] {
        view.set(Settings::read(kept));
        view.draw(world, &target, screen, 0.0, &session.status());
        assert_eq!((view.spoken().0, title(&view)), (code, channel.into()));
        // The channel is still on, and the moves of a fight still known to it.
        assert!(view.director().is_some());
        let cast = view
            .spoken()
            .1
            .and_then(|it| it.broadcast.as_ref())
            .unwrap();
        assert!(!cast.deeper.as_ref().unwrap().fights.calls.moves.is_empty());
    }
    antwika_render_wgpu::tongue::speak(None);
}
