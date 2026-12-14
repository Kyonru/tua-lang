//! Cached, single-raster PGM import. The emitted Lua module contains decoded samples.
use super::{pipeline_error, AssetPipelineConfig, Diagnostic, ImportManifest, MANIFEST_VERSION};
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

struct Reader<'a>(&'a [u8]);

fn space(byte: u8) -> bool {
    byte.is_ascii_whitespace() || byte == 0x0b
}

impl Reader<'_> {
    fn skip(&mut self) {
        loop {
            let first = self.0.iter().take_while(|&&byte| space(byte)).count();
            self.0 = &self.0[first..];
            if self.0.first() == Some(&b'#') {
                let end = self
                    .0
                    .iter()
                    .position(|b| matches!(b, b'\r' | b'\n'))
                    .unwrap_or(self.0.len());
                self.0 = &self.0[end..];
            } else {
                return;
            }
        }
    }

    fn integer(&mut self) -> Result<usize, &'static str> {
        self.skip();
        let end = self.0.iter().take_while(|b| b.is_ascii_digit()).count();
        if end == 0 || self.0.get(end).is_some_and(|&b| !space(b) && b != b'#') {
            return Err("expected an unsigned decimal integer");
        }
        let value = std::str::from_utf8(&self.0[..end])
            .unwrap()
            .parse()
            .map_err(|_| "integer too large")?;
        self.0 = &self.0[end..];
        Ok(value)
    }
}

pub(super) fn decode(
    bytes: &[u8],
    mut sample: impl FnMut(usize, usize, usize, usize, usize),
) -> Result<(usize, usize, usize), &'static str> {
    let binary = match bytes.get(..2) {
        Some(b"P5") => true,
        Some(b"P2") => false,
        _ => return Err("expected a P2 or P5 header"),
    };
    if !bytes.get(2).is_some_and(|&b| space(b) || b == b'#') {
        return Err("invalid header separator");
    }
    let mut reader = Reader(&bytes[2..]);
    let width = reader.integer()?;
    let height = reader.integer()?;
    let max_value = reader.integer()?;
    if width == 0 || height == 0 || !(1..=65535).contains(&max_value) {
        return Err("invalid dimensions or maximum");
    }
    let count = width
        .checked_mul(height)
        .filter(|&n| n <= bytes.len())
        .ok_or("raster truncated")?;
    let stride = if max_value < 256 { 1 } else { 2 };
    if binary {
        if reader.0.first() == Some(&b'#') {
            let end = reader
                .0
                .iter()
                .position(|b| matches!(b, b'\r' | b'\n'))
                .unwrap_or(reader.0.len());
            reader.0 = &reader.0[end..];
        }
        let expected = count.checked_mul(stride).ok_or("binary raster too large")?;
        let crlf = reader.0.starts_with(b"\r\n") && reader.0.len().checked_sub(2) == Some(expected);
        if !reader.0.first().is_some_and(|&b| space(b)) {
            return Err("missing binary separator");
        }
        reader.0 = &reader.0[if crlf { 2 } else { 1 }..];
        if reader.0.len() != expected {
            return Err("incorrect binary raster length");
        }
    }
    for i in 0..count {
        let value = if binary {
            let v = if stride == 1 {
                usize::from(reader.0[0])
            } else {
                usize::from(u16::from_be_bytes([reader.0[0], reader.0[1]]))
            };
            reader.0 = &reader.0[stride..];
            v
        } else {
            reader.integer()?
        };
        if value > max_value {
            return Err("sample exceeds maximum");
        }
        sample(i, count, width, max_value, value);
    }
    reader.skip();
    if !reader.0.is_empty() {
        return Err("trailing samples");
    }
    Ok((width, height, max_value))
}

fn compile(bytes: &[u8]) -> Result<String, &'static str> {
    // Fixed-size chunks bound LuaJIT's per-function constant count for large maps.
    let mut module = String::from("local samples = {}\n");
    let (width, height, max_value) = decode(bytes, |i, count, _, _, value| {
        if i % 4096 == 0 {
            module.push_str("samples[#samples + 1] = (function() return {\n");
        }
        write!(module, "{value},").unwrap();
        if i % 32 == 31 {
            module.push('\n');
        }
        if i % 4096 == 4095 || i + 1 == count {
            module.push_str("\n} end)()\n");
        }
    })?;
    write!(module, r#"local width, height = {width}, {height}
---@param self {{ width: number, height: number, maxValue: number }}
---@param column number
---@param row number
---@return number
local function get(self, column, row)
  assert(type(column) == "number" and column >= 0 and column < width and column == math.floor(column)
    and type(row) == "number" and row >= 0 and row < height and row == math.floor(row), "PGM: coordinates outside raster")
  local i = row * width + column
  return samples[math.floor(i / 4096) + 1][i % 4096 + 1]
end
return {{ width = width, height = height, maxValue = {max_value}, get = get }}
"#).unwrap();
    Ok(module)
}

pub(super) fn execute(
    cwd: &Path,
    pipeline: &AssetPipelineConfig,
    inputs: &[PathBuf],
    output: &Path,
) -> Result<ImportManifest, Vec<Diagnostic>> {
    let [input] = inputs else {
        return Err(vec![pipeline_error(
            cwd,
            pipeline,
            "pgm expects one input raster",
        )]);
    };
    let fail = |msg: String| {
        vec![pipeline_error(
            cwd,
            pipeline,
            format!("{}: {msg}", input.display()),
        )]
    };
    let bytes = fs::read(input).map_err(|e| fail(e.to_string()))?;
    let module = compile(&bytes).map_err(|e| fail(e.into()))?;
    fs::write(output.join("map.lua"), module).map_err(|e| fail(e.to_string()))?;
    Ok(ImportManifest {
        version: MANIFEST_VERSION,
        outputs: vec!["map.lua".into()],
        diagnostics: Vec::new(),
    })
}
