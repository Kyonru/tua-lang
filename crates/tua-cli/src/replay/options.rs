use crate::CliError;
use std::path::PathBuf;

pub(crate) const HELP: &str = "\
tua replay - run a scripted input scenario in native LÖVE

Usage:
  tua replay SCENARIO [--frames N] [--fps N] [--seed N] [--timeout SECONDS]
             [--love PATH] [--output DIR] [--capture] [--video] [--ffmpeg PATH]

Run from the project root. SCENARIO is a Lua file or a .tua/.luau file in the
project source or [test].source. Return a table with a verify(context) hook.
Use context.key, context.pointer and context.game to exercise the game.

  --frames N    Number of updates and draws (1–18000, default 180)
  --fps N       Fixed simulation rate (1–240, default 30)
  --seed N      Random seed (0–2147483647, default 1)
  --timeout N   Seconds per process (default 60)
  --love PATH   LÖVE executable (defaults to TUA_LOVE or love)
  --output DIR  New evidence directory (default .tua/replays/<run>)
  --capture     Save a PNG per frame
  --video       Capture frames and encode a silent replay.mp4
  --ffmpeg PATH Encoder for --video (default ffmpeg)

Example:
  tua replay tests/jump.lua --frames 120 --fps 60
";

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReplayOptions {
    pub scenario: PathBuf,
    pub frames: u32,
    pub fps: u32,
    pub seed: u32,
    pub timeout: u32,
    pub love: Option<PathBuf>,
    pub output: Option<PathBuf>,
    pub capture: bool,
    pub video: bool,
    pub ffmpeg: PathBuf,
}

impl Default for ReplayOptions {
    fn default() -> Self {
        Self {
            scenario: PathBuf::new(),
            frames: 180,
            fps: 30,
            seed: 1,
            timeout: 60,
            love: None,
            output: None,
            capture: false,
            video: false,
            ffmpeg: "ffmpeg".into(),
        }
    }
}

impl ReplayOptions {
    pub(crate) fn parse(args: &[String]) -> Result<Self, CliError> {
        let mut options = Self::default();
        let mut args = args.iter();
        while let Some(arg) = args.next() {
            let mut value = || {
                args.next()
                    .filter(|s| !s.is_empty() && !s.starts_with('-'))
                    .ok_or_else(|| CliError::usage(format!("{arg} expects a value")))
            };
            let mut number = |min, max| {
                value()?
                    .parse::<u32>()
                    .ok()
                    .filter(|n| (min..=max).contains(n))
                    .ok_or_else(|| {
                        CliError::usage(format!("{arg} expects an integer from {min} to {max}"))
                    })
            };
            match arg.as_str() {
                "--frames" => options.frames = number(1, 18000)?,
                "--fps" => options.fps = number(1, 240)?,
                "--seed" => options.seed = number(0, i32::MAX as u32)?,
                "--timeout" => options.timeout = number(1, u32::MAX)?,
                "--love" => options.love = Some(value()?.into()),
                "--output" => options.output = Some(value()?.into()),
                "--ffmpeg" => options.ffmpeg = value()?.into(),
                "--capture" => options.capture = true,
                "--video" => options.video = true,
                flag if flag.starts_with('-') => {
                    return Err(CliError::usage(format!("unknown replay option `{flag}`")))
                }
                path if options.scenario.as_os_str().is_empty() => options.scenario = path.into(),
                _ => return Err(CliError::usage("tua replay expects one scenario file")),
            }
        }
        if options.scenario.as_os_str().is_empty() {
            return Err(CliError::usage("usage: tua replay SCENARIO [options]"));
        }
        Ok(options)
    }
}
