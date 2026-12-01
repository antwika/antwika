//! Command-line options.

use crate::CliError;

/// What to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    /// Print usage.
    Help,
    /// Run ticks and print the hash.
    Run,
    /// Prove the result does not depend on threads or order.
    Check,
    /// Prove GPU kernels give the same state as CPU kernels.
    Parity,
}

/// Parsed options.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Options {
    /// What to do.
    pub command: Command,
    /// The composition file.
    pub composition: Option<String>,
    /// Ticks to run.
    pub ticks: u64,
    /// Threads per system, if limited.
    pub threads: Option<u32>,
    /// The snapshot to start from.
    pub snapshot: Option<String>,
    /// The input log to feed.
    pub inputs: Option<String>,
    /// Where to save the final snapshot.
    pub save: Option<String>,
    /// Where to save the final state texture.
    pub texture: Option<String>,
    /// Whether to open a GPU for systems placed on it.
    pub gpu: bool,
}

impl Options {
    /// Parses arguments, without the program name.
    ///
    /// # Errors
    ///
    /// An unknown command or option, or a value that does not parse.
    pub fn parse(args: &[String]) -> Result<Self, CliError> {
        let mut args = args.iter();
        let command = match args.next().map(String::as_str) {
            None | Some("help" | "--help" | "-h") => Command::Help,
            Some("run") => Command::Run,
            Some("check") => Command::Check,
            Some("parity") => Command::Parity,
            Some(other) => return Err(CliError(format!("unknown command `{other}`"))),
        };
        let mut options = Self {
            command,
            composition: None,
            ticks: 0,
            threads: None,
            snapshot: None,
            inputs: None,
            save: None,
            texture: None,
            gpu: false,
        };
        while let Some(flag) = args.next() {
            if flag == "--gpu" {
                options.gpu = true;
                continue;
            }
            let value = args
                .next()
                .cloned()
                .ok_or_else(|| CliError(format!("{flag} needs a value")))?;
            let number = |value: &str| {
                value
                    .parse::<u64>()
                    .map_err(|_| CliError(format!("{flag}: `{value}` is not a number")))
            };
            match flag.as_str() {
                "--composition" => options.composition = Some(value),
                "--ticks" => options.ticks = number(&value)?,
                "--threads" => {
                    options.threads = Some(u32::try_from(number(&value)?).unwrap_or(u32::MAX))
                }
                "--snapshot" => options.snapshot = Some(value),
                "--inputs" => options.inputs = Some(value),
                "--save" => options.save = Some(value),
                "--texture" => options.texture = Some(value),
                _ => return Err(CliError(format!("unknown option `{flag}`"))),
            }
        }
        Ok(options)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Result<Options, CliError> {
        Options::parse(&args.iter().map(|s| s.to_string()).collect::<Vec<_>>())
    }

    #[test]
    fn parses_commands_and_options() {
        assert_eq!(parse(&[]).unwrap().command, Command::Help);
        let options = parse(&[
            "run",
            "--composition",
            "c.ron",
            "--ticks",
            "5",
            "--threads",
            "2",
            "--snapshot",
            "s",
            "--inputs",
            "i",
            "--save",
            "o",
            "--texture",
            "t",
        ])
        .unwrap();
        assert_eq!(options.command, Command::Run);
        assert_eq!(options.composition.as_deref(), Some("c.ron"));
        assert_eq!((options.ticks, options.threads), (5, Some(2)));
        assert_eq!(options.snapshot.as_deref(), Some("s"));
        assert_eq!(options.inputs.as_deref(), Some("i"));
        assert_eq!(options.save.as_deref(), Some("o"));
        assert_eq!(options.texture.as_deref(), Some("t"));
        assert_eq!(parse(&["check"]).unwrap().command, Command::Check);
        let parity = parse(&["parity", "--gpu"]).unwrap();
        assert_eq!((parity.command, parity.gpu), (Command::Parity, true));
    }

    #[test]
    fn refuses_bad_arguments() {
        assert_eq!(
            parse(&["fly"]),
            Err(CliError("unknown command `fly`".into()))
        );
        assert_eq!(
            parse(&["run", "--ticks"]),
            Err(CliError("--ticks needs a value".into()))
        );
        assert_eq!(
            parse(&["run", "--ticks", "x"]),
            Err(CliError("--ticks: `x` is not a number".into()))
        );
        assert_eq!(
            parse(&["run", "--speed", "1"]),
            Err(CliError("unknown option `--speed`".into()))
        );
    }
}
