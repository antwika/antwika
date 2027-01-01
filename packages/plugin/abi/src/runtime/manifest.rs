//! What a composition says about its instance, besides tick 0.

/// The composition's name, plugins, appearance file and tick rate,
/// sent across as `key=value` lines.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Manifest {
    /// The instance's name.
    pub name: String,
    /// The plugins to load, by name.
    pub plugins: Vec<String>,
    /// The appearance file's path, resolved, if any.
    pub appearance: Option<String>,
    /// The sounds file's path, resolved, if any (D-622).
    pub sounds: Option<String>,
    /// Ticks per second at normal speed.
    pub ticks_per_second: u32,
    /// Keys the game claims, by name, and the input kind each sends.
    pub inputs: Vec<(String, u32)>,
}

impl Manifest {
    /// The text form.
    #[must_use]
    pub fn encode(&self) -> String {
        let mut text = format!(
            "name={}\nticks_per_second={}\n",
            self.name, self.ticks_per_second
        );
        if let Some(appearance) = &self.appearance {
            text.push_str(&format!("appearance={appearance}\n"));
        }
        if let Some(sounds) = &self.sounds {
            text.push_str(&format!("sounds={sounds}\n"));
        }
        for plugin in &self.plugins {
            text.push_str(&format!("plugin={plugin}\n"));
        }
        for (key, kind) in &self.inputs {
            text.push_str(&format!("input={key}:{kind}\n"));
        }
        text
    }

    /// Reads the text form; unknown keys are ignored.
    ///
    /// # Errors
    ///
    /// A line without `=`, or a tick rate that is not a number.
    pub fn decode(text: &str) -> Result<Self, String> {
        let mut manifest = Self::default();
        for line in text.lines() {
            let (key, value) = line
                .split_once('=')
                .ok_or_else(|| format!("manifest line `{line}`"))?;
            match key {
                "name" => manifest.name = value.to_string(),
                "ticks_per_second" => {
                    manifest.ticks_per_second =
                        value.parse().map_err(|_| format!("tick rate `{value}`"))?;
                }
                "appearance" => manifest.appearance = Some(value.to_string()),
                "sounds" => manifest.sounds = Some(value.to_string()),
                "plugin" => manifest.plugins.push(value.to_string()),
                "input" => {
                    let (key, kind) = value
                        .rsplit_once(':')
                        .ok_or_else(|| format!("input `{value}`"))?;
                    manifest.inputs.push((
                        key.to_string(),
                        kind.parse().map_err(|_| format!("input `{value}`"))?,
                    ));
                }
                _ => {}
            }
        }
        Ok(manifest)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips() {
        let manifest = Manifest {
            name: "n".into(),
            plugins: vec!["a".into(), "b".into()],
            appearance: Some("x/y.ron".into()),
            sounds: Some("x/s.ron".into()),
            ticks_per_second: 60,
            inputs: vec![("ArrowUp".into(), 2), ("w".into(), 4)],
        };
        assert_eq!(Manifest::decode(&manifest.encode()), Ok(manifest));
        let plain = Manifest {
            name: "p".into(),
            ..Manifest::default()
        };
        assert_eq!(Manifest::decode(&plain.encode()), Ok(plain));
        assert_eq!(
            Manifest::decode("future=1\n").map(|m| m.ticks_per_second),
            Ok(0)
        );
        assert!(Manifest::decode("nope").is_err());
        assert!(Manifest::decode("ticks_per_second=x").is_err());
        assert!(Manifest::decode("input=w").is_err());
        assert!(Manifest::decode("input=w:x").is_err());
    }
}
