//! Command-line options.

/// Parsed options.
#[derive(Clone, Debug, PartialEq)]
pub struct Options {
    /// The composition file.
    pub composition: Option<String>,
    /// The folder of native plugins, if not the built-in ones.
    pub plugins: Option<String>,
    /// The folder of the engine and composition libraries, if not the
    /// built-in ones.
    pub engine: Option<String>,
    /// The folder saves go to.
    pub saves: String,
    /// Where to write a screenshot instead of opening a window.
    pub screenshot: Option<String>,
    /// Ticks to run before the screenshot.
    pub ticks: u64,
    /// The screenshot's size in pixels.
    pub size: (u32, u32),
    /// Pixels per tile for the screenshot, or fit the world.
    pub zoom: Option<f32>,
    /// The tile at the screenshot's center, or the world's center.
    pub center: Option<(f32, f32)>,
    /// Close the window after this many frames, for smoke tests.
    pub frames: Option<u64>,
    /// The level the screenshot shows.
    pub level: i32,
    /// The tile whose first thing the screenshot shows the sheet of.
    pub pick: Option<(i32, i32)>,
    /// The key of the board, or help, the screenshot shows open.
    pub open: Option<String>,
    /// Where the screenshot's pointer is, a glance at what is under it.
    pub hover: Option<(f32, f32)>,
    /// The screen's pixels a point, as a phone's (D-432, D-440).
    pub density: f32,
    /// The folder whose save to go on from, if not from the start.
    pub load: Option<String>,
    /// How many seconds of the channel to play instead of one screenshot,
    /// and the seconds between its pictures (D-541).
    pub show: Option<(f32, f32)>,
    /// The game's sound: `off`, `on`, or the program it is played
    /// through; not given, on in a window that stays open (D-705).
    pub sound: Option<String>,
    /// What all is written in, by its code, till another is chosen; not given, what the
    /// system speaks in a window, and English in a screenshot (D-710).
    pub language: Option<String>,
}

impl Options {
    /// What the game's sound is played through: nothing, if it is turned
    /// off or, not asked for, in a window that closes by itself; else the
    /// program named, or none named, which is the machine's own way.
    #[must_use]
    pub fn player(&self) -> Option<Option<&str>> {
        match self.sound.as_deref() {
            Some("off") => None,
            None if self.frames.is_some() => None,
            Some("on") | None => Some(None),
            player => Some(player),
        }
    }

    /// What whoever looks at it speaks: what was asked for, or, in a window, what
    /// `system` does (D-710).
    #[must_use]
    pub fn locale(&self, system: impl FnOnce() -> Option<String>) -> String {
        let pictured = self.screenshot.is_some();
        let asked = self.language.clone();
        let spoken = asked.or_else(|| (!pictured).then(system).flatten());
        spoken.unwrap_or_default()
    }

    /// Parses arguments, without the program name.
    ///
    /// # Errors
    ///
    /// An unknown option or a value that does not parse.
    pub fn parse(args: &[String]) -> Result<Self, String> {
        let mut options = Self {
            composition: None,
            plugins: None,
            engine: None,
            saves: ".".into(),
            screenshot: None,
            ticks: 0,
            size: (1280, 720),
            zoom: None,
            center: None,
            frames: None,
            level: 0,
            pick: None,
            open: None,
            hover: None,
            density: 1.0,
            load: None,
            show: None,
            sound: None,
            language: None,
        };
        let mut args = args.iter();
        while let Some(flag) = args.next() {
            let value = args.next().ok_or_else(|| format!("{flag} needs a value"))?;
            let bad = || format!("{flag}: `{value}` is not valid");
            let pair = |separator: char| -> Result<(f32, f32), String> {
                let (a, b) = value.split_once(separator).ok_or_else(bad)?;
                Ok((a.parse().map_err(|_| bad())?, b.parse().map_err(|_| bad())?))
            };
            match flag.as_str() {
                "--composition" => options.composition = Some(value.clone()),
                "--plugins" => options.plugins = Some(value.clone()),
                "--engine" => options.engine = Some(value.clone()),
                "--saves" => options.saves = value.clone(),
                "--screenshot" => options.screenshot = Some(value.clone()),
                "--ticks" => options.ticks = value.parse().map_err(|_| bad())?,
                "--frames" => options.frames = Some(value.parse().map_err(|_| bad())?),
                "--zoom" => options.zoom = Some(value.parse().map_err(|_| bad())?),
                "--center" => options.center = Some(pair(',')?),
                "--level" => options.level = value.parse().map_err(|_| bad())?,
                "--pick" => {
                    let (x, y) = pair(',')?;
                    options.pick = Some((x as i32, y as i32));
                }
                "--open" => options.open = Some(value.clone()),
                "--hover" => options.hover = Some(pair(',')?),
                "--load" => options.load = Some(value.clone()),
                "--show" => options.show = Some(pair(',')?),
                "--sound" => options.sound = Some(value.clone()),
                "--language" => options.language = Some(value.clone()),
                "--density" => options.density = value.parse().map_err(|_| bad())?,
                "--size" => {
                    let (width, height) = value.split_once('x').ok_or_else(bad)?;
                    options.size = (
                        width.parse().map_err(|_| bad())?,
                        height.parse().map_err(|_| bad())?,
                    );
                }
                _ => return Err(format!("unknown option `{flag}`")),
            }
        }
        Ok(options)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Result<Options, String> {
        Options::parse(&args.iter().map(|s| s.to_string()).collect::<Vec<_>>())
    }

    #[test]
    fn parses_every_option() {
        let options = parse(&[
            "--composition",
            "c",
            "--plugins",
            "p",
            "--engine",
            "e",
            "--saves",
            "s",
            "--screenshot",
            "o.png",
            "--ticks",
            "9",
            "--size",
            "64x32",
            "--zoom",
            "2.5",
            "--center",
            "1,-2",
            "--frames",
            "3",
            "--level",
            "1",
            "--pick",
            "4,5",
            "--open",
            "r",
            "--hover",
            "10,20",
            "--density",
            "3",
            "--load",
            "d",
            "--show",
            "60,10",
            "--sound",
            "on",
            "--language",
            "ko",
        ])
        .unwrap();
        assert_eq!(options.density, 3.0);
        assert_eq!(options.language.as_deref(), Some("ko"));
        assert_eq!(options.sound.as_deref(), Some("on"));
        assert_eq!(options.load.as_deref(), Some("d"));
        assert_eq!(options.show, Some((60.0, 10.0)));
        assert_eq!((options.level, options.pick), (1, Some((4, 5))));
        assert_eq!(options.open.as_deref(), Some("r"));
        assert_eq!(options.hover, Some((10.0, 20.0)));
        assert_eq!(options.composition.as_deref(), Some("c"));
        assert_eq!(options.plugins.as_deref(), Some("p"));
        assert_eq!(options.engine.as_deref(), Some("e"));
        assert_eq!(options.saves, "s");
        assert_eq!(options.screenshot.as_deref(), Some("o.png"));
        assert_eq!((options.ticks, options.size), (9, (64, 32)));
        assert_eq!(
            (options.zoom, options.center, options.frames),
            (Some(2.5), Some((1.0, -2.0)), Some(3))
        );
    }

    #[test]
    fn a_window_speaks_as_the_system_does_and_a_picture_english() {
        // D-710.
        let locale = |args: &[&str]| parse(args).unwrap().locale(|| Some("ko-KR".into()));
        assert_eq!(locale(&[]), "ko-KR");
        assert_eq!(locale(&["--language", "sv"]), "sv");
        assert_eq!(locale(&["--screenshot", "o.png"]), "");
    }

    #[test]
    fn sound_is_on_unless_turned_off_or_in_a_window_that_closes() {
        let player = |args: &[&str]| {
            parse(args)
                .unwrap()
                .player()
                .map(|it| it.map(str::to_string))
        };
        assert_eq!(player(&[]), Some(None));
        assert_eq!(player(&["--sound", "on"]), Some(None));
        assert_eq!(player(&["--sound", "off"]), None);
        assert_eq!(player(&["--frames", "3"]), None);
        assert_eq!(player(&["--frames", "3", "--sound", "on"]), Some(None));
        assert_eq!(
            player(&["--sound", "aplay -"]),
            Some(Some("aplay -".into()))
        );
    }

    #[test]
    fn refuses_bad_options() {
        assert_eq!(parse(&["--ticks"]), Err("--ticks needs a value".into()));
        assert_eq!(
            parse(&["--ticks", "x"]),
            Err("--ticks: `x` is not valid".into())
        );
        assert_eq!(
            parse(&["--size", "64"]),
            Err("--size: `64` is not valid".into())
        );
        assert!(parse(&["--size", "ax1"]).is_err());
        assert!(parse(&["--size", "1xa"]).is_err());
        assert!(parse(&["--center", "1"]).is_err());
        assert!(parse(&["--center", "a,1"]).is_err());
        assert!(parse(&["--center", "1,a"]).is_err());
        assert!(parse(&["--frames", "a"]).is_err());
        assert!(parse(&["--zoom", "a"]).is_err());
        assert_eq!(parse(&["--fly", "1"]), Err("unknown option `--fly`".into()));
    }
}
