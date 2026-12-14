//! Shared limits for untrusted textual project inputs.
use std::fs::File;
use std::io::{self, Read};
use std::path::Path;

pub const MAX_SOURCE_BYTES: usize = 8 * 1024 * 1024;
pub const MAX_CONFIG_BYTES: usize = 1024 * 1024;
pub const MAX_PROJECT_SOURCE_BYTES: usize = 128 * 1024 * 1024;
pub const MAX_PROJECT_FILES: usize = 20_000;

thread_local! {
    static READ_PATHS: std::cell::RefCell<Option<std::collections::BTreeSet<std::path::PathBuf>>> =
        const { std::cell::RefCell::new(None) };
}

/// Capture semantic file reads on the build thread, including failed probes.
pub fn with_input_reads<T>(
    run: impl FnOnce() -> T,
) -> (T, std::collections::BTreeSet<std::path::PathBuf>) {
    struct Restore(Option<std::collections::BTreeSet<std::path::PathBuf>>);
    impl Drop for Restore {
        fn drop(&mut self) {
            READ_PATHS.with(|paths| paths.replace(self.0.take()));
        }
    }
    let _restore = Restore(READ_PATHS.with(|paths| paths.replace(Some(Default::default()))));
    let result = run();
    (result, READ_PATHS.with(|paths| paths.take().unwrap()))
}

pub(crate) fn observe_read(path: &Path) -> &Path {
    READ_PATHS.with(|paths| {
        if let Some(paths) = paths.borrow_mut().as_mut() {
            if !paths.contains(path) {
                paths.insert(path.to_owned());
            }
        }
    });
    path
}

pub fn read_text(path: &Path, limit: usize) -> io::Result<String> {
    let file = File::open(observe_read(path))?;
    if file.metadata()?.len() > limit as u64 {
        return Err(io::Error::other(format!(
            "text input exceeds {limit} byte limit"
        )));
    }
    let mut bytes = Vec::new();
    file.take(limit as u64 + 1).read_to_end(&mut bytes)?;
    if bytes.len() > limit {
        return Err(io::Error::other(format!(
            "text input exceeds {limit} byte limit"
        )));
    }
    String::from_utf8(bytes).map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
}

pub fn read_source(path: &Path) -> io::Result<String> {
    read_text(path, MAX_SOURCE_BYTES)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn in_memory_parsers_enforce_text_limits_before_parsing() {
        let config = " ".repeat(MAX_CONFIG_BYTES + 1);
        assert!(crate::parse_config(&config)
            .unwrap_err()
            .message
            .contains("limit"));
        let source = " ".repeat(MAX_SOURCE_BYTES + 1);
        assert!(
            crate::parse_raw_lua_source("large.lua", source).unwrap_err()[0]
                .message
                .contains("limit")
        );
    }

    #[test]
    fn bounded_reader_accepts_boundary_and_rejects_one_byte_over() {
        let path = std::env::temp_dir().join(format!("tua-input-limit-{}", std::process::id()));
        std::fs::write(&path, "abcd").unwrap();
        assert_eq!(read_text(&path, 4).unwrap(), "abcd");
        assert!(read_text(&path, 3)
            .unwrap_err()
            .to_string()
            .contains("limit"));
        std::fs::remove_file(path).unwrap();
    }
}
