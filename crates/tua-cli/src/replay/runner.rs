use super::{io, ReplayOptions};
use crate::love::{love_commands, LOVE_NOT_FOUND};
use crate::CliError;
use serde_json::{json, Value};
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

fn wait(mut child: Child, name: &str, seconds: u32) -> Result<(), CliError> {
    let start = Instant::now();
    loop {
        if let Some(status) = child.try_wait().map_err(io)? {
            return if status.success() {
                Ok(())
            } else {
                Err(CliError::usage(format!("{name} exited with {status}")))
            };
        }
        if start.elapsed() >= Duration::from_secs(seconds.into()) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(CliError::usage(format!(
                "{name} timed out after {seconds}s"
            )));
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

// Keep the full log on disk, but only surface the last part on failure.
fn tail(path: &Path) -> Result<String, CliError> {
    let mut log = File::open(path).map_err(io)?;
    let start = log.metadata().map_err(io)?.len().saturating_sub(16384);
    log.seek(SeekFrom::Start(start)).map_err(io)?;
    let mut bytes = Vec::new();
    log.take(16384).read_to_end(&mut bytes).map_err(io)?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

// Only clean the fresh identity under the platform's LÖVE directory. Never
// take a deletion path from the game's output.
fn save_directory(identity: &str) -> Option<PathBuf> {
    let env = |key| std::env::var_os(key).map(PathBuf::from);
    let base = if cfg!(target_os = "macos") {
        env("HOME")?.join("Library/Application Support/LOVE")
    } else if cfg!(windows) {
        env("APPDATA")?.join("LOVE")
    } else {
        env("XDG_DATA_HOME")
            .or_else(|| env("HOME").map(|p| p.join(".local/share")))?
            .join("love")
    };
    base.is_absolute().then(|| base.join(identity))
}

fn encode(options: &ReplayOptions, output: &Path) -> Result<(), CliError> {
    let path = output.join("ffmpeg.log");
    let child = Command::new(&options.ffmpeg)
        .args([
            "-nostdin",
            "-n",
            "-loglevel",
            "error",
            "-framerate",
            &options.fps.to_string(),
            "-start_number",
            "1",
            "-i",
        ])
        .arg(output.join("frames/%06d.png"))
        .args([
            "-an",
            "-vf",
            "pad=ceil(iw/2)*2:ceil(ih/2)*2",
            "-c:v",
            "libx264",
            "-pix_fmt",
            "yuv420p",
            "-crf",
            "20",
            "-movflags",
            "+faststart",
        ])
        .arg(output.join("replay.mp4"))
        .stderr(File::create_new(&path).map_err(io)?)
        .spawn()
        .map_err(|e| CliError::usage(format!("cannot start ffmpeg for --video: {e}")))?;
    wait(child, "ffmpeg", options.timeout).map_err(|e| {
        CliError::usage(format!(
            "{}\n{}",
            e.message,
            tail(&path).unwrap_or_default()
        ))
    })?;
    if !output
        .join("replay.mp4")
        .metadata()
        .is_ok_and(|m| m.len() > 0)
    {
        return Err(CliError::usage("ffmpeg did not produce replay.mp4"));
    }
    Ok(())
}

pub(super) fn run(
    options: &ReplayOptions,
    game: &Path,
    output: &Path,
    identity: &str,
    metadata: &mut Value,
) -> Result<(), CliError> {
    let capture = options.capture || options.video;
    let frames = output.join("frames");
    if capture {
        fs::create_dir(&frames).map_err(io)?;
    }
    let save = save_directory(identity);
    if let Some(path) = &save {
        if path.try_exists().map_err(io)? || path.is_symlink() {
            return Err(CliError::usage("replay save identity is already in use"));
        }
    }
    let log_path = output.join("runtime.log");
    let log = File::create_new(&log_path).map_err(io)?;
    let mut process = None;
    for love in love_commands(options.love.as_deref()) {
        let mut command = Command::new(&love);
        command.arg(game);
        #[cfg(target_os = "macos")]
        command.args(["-ApplePersistenceIgnoreState", "YES"]);
        command
            .env("TUA_REPLAY_OUTPUT", output)
            .env("TUA_REPLAY_IDENTITY", identity)
            .env("TUA_REPLAY_SCENARIO", "__tua_replay_scenario")
            .env("TUA_REPLAY_FRAMES", options.frames.to_string())
            .env("TUA_REPLAY_FPS", options.fps.to_string())
            .env("TUA_REPLAY_SEED", options.seed.to_string())
            .env("TUA_REPLAY_CAPTURE", if capture { "1" } else { "0" })
            .stdin(Stdio::null())
            .stdout(log.try_clone().map_err(io)?)
            .stderr(log.try_clone().map_err(io)?);
        match command.spawn() {
            Ok(child) => {
                metadata["love_executable"] = json!(love);
                process = Some(child);
                break;
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => {
                return Err(CliError::usage(format!(
                    "cannot launch {}: {error}",
                    love.display()
                )))
            }
        }
    }
    let child = process.ok_or_else(|| CliError::usage(LOVE_NOT_FOUND))?;
    let status = wait(child, "LÖVE", options.timeout);
    if let Some(path) = save {
        if let Err(error) = fs::remove_dir_all(path) {
            if error.kind() != std::io::ErrorKind::NotFound {
                metadata["cleanup_error"] = json!(error.to_string());
            }
        }
    }
    // The game's stdout can contain arbitrary bytes, including copies of a
    // previous run's markers. Only the wrapper's records count as verification.
    let records = tail(&output.join("runtime.tsv")).unwrap_or_default();
    for line in records.lines() {
        if let Some(runtime) = line.strip_prefix("TUA_REPLAY_RUNTIME\t") {
            let mut parts = runtime.split('\t');
            metadata["love_version"] = json!(parts.next());
            metadata["lua_version"] = json!(parts.next());
            metadata["jit_enabled"] = json!(parts.next() == Some("true"));
        }
    }
    let failure = |message: &str| {
        let text = tail(&log_path).unwrap_or_default();
        CliError::usage(format!("{message}\n{}", text.trim()))
    };
    status.map_err(|e| failure(&e.message))?;
    let expected = format!("TUA_REPLAY_OK\t{}", options.frames);
    if !records.lines().any(|line| line == expected) {
        return Err(failure(
            "LÖVE exited without completing replay verification",
        ));
    }
    if capture {
        for frame in 1..=options.frames {
            if !frames
                .join(format!("{frame:06}.png"))
                .metadata()
                .is_ok_and(|m| m.is_file() && m.len() > 0)
            {
                return Err(CliError::usage(format!(
                    "incomplete capture at frame {frame}"
                )));
            }
        }
    }
    if options.video {
        encode(options, output)?;
    }
    Ok(())
}
