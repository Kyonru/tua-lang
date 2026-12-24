use serde::Serialize;
use std::{fs::File, io};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildInfo {
    pub schema_version: u32,
    pub version: &'static str,
    pub revision: Option<&'static str>,
    pub dirty: Option<bool>,
    pub target: &'static str,
    pub profile: &'static str,
    pub executable_sha256: Option<String>,
}

pub fn build_info() -> BuildInfo {
    let revision = env!("TUA_BUILD_REVISION");
    BuildInfo {
        schema_version: 1,
        version: tua_core::VERSION,
        revision: (!revision.is_empty()).then_some(revision),
        dirty: env!("TUA_BUILD_DIRTY").parse().ok(),
        target: env!("TUA_BUILD_TARGET"),
        profile: env!("TUA_BUILD_PROFILE"),
        executable_sha256: executable_hash().ok(),
    }
}

/// Hash every executable byte for build-cache identity as well as version
/// reporting. A larger statically linked analyzer must not turn a successful
/// cache probe into a software SHA-256 bottleneck on Apple Silicon.
pub(crate) fn executable_hash() -> io::Result<String> {
    hash_reader(File::open(std::env::current_exe()?)?)
}

pub(crate) fn hash_reader(reader: impl io::Read) -> io::Result<String> {
    use std::fmt::Write;
    let digest = sha256_reader(reader)?;
    let mut hex = String::with_capacity(64);
    for byte in digest {
        write!(hex, "{byte:02x}").expect("write to String");
    }
    Ok(hex)
}

#[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
fn sha256_reader(mut reader: impl io::Read) -> io::Result<[u8; 32]> {
    use sha2::{Digest, Sha256};
    let mut hash = Sha256::new();
    io::copy(&mut reader, &mut hash)?;
    Ok(hash.finalize().into())
}

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
fn sha256_reader(mut reader: impl io::Read) -> io::Result<[u8; 32]> {
    use std::ffi::{c_int, c_void};

    // Public CC_SHA256_CTX ABI in CommonCrypto/CommonDigest.h (available
    // since macOS 10.4): CC_LONG is uint32_t. libSystem selects the exact
    // accelerated SHA-256 implementation on Apple Silicon. No dependency,
    // shell process, mtime shortcut, or persisted digest is introduced.
    #[repr(C)]
    struct Context {
        count: [u32; 2],
        hash: [u32; 8],
        wbuf: [u32; 16],
    }

    #[link(name = "System")]
    unsafe extern "C" {
        #[link_name = "CC_SHA256_Init"]
        fn init(context: *mut Context) -> c_int;
        #[link_name = "CC_SHA256_Update"]
        fn update(context: *mut Context, data: *const c_void, count: u32) -> c_int;
        #[link_name = "CC_SHA256_Final"]
        fn finish(output: *mut u8, context: *mut Context) -> c_int;
    }

    let mut context = Context {
        count: [0; 2],
        hash: [0; 8],
        wbuf: [0; 16],
    };
    // SAFETY: Context has the public C layout and is initialized. All data
    // passed to update is live for the call, and lengths are <= 64 KiB.
    if unsafe { init(&mut context) } != 1 {
        return Err(io::Error::other(
            "CommonCrypto SHA-256 initialization failed",
        ));
    }
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let count = match reader.read(&mut buffer) {
            Ok(0) => break,
            Ok(count) => count,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        };
        if unsafe { update(&mut context, buffer.as_ptr().cast(), count as u32) } != 1 {
            return Err(io::Error::other("CommonCrypto SHA-256 update failed"));
        }
    }
    let mut digest = [0u8; 32];
    // SAFETY: digest provides exactly CC_SHA256_DIGEST_LENGTH writable bytes.
    if unsafe { finish(digest.as_mut_ptr(), &mut context) } != 1 {
        return Err(io::Error::other("CommonCrypto SHA-256 finalization failed"));
    }
    Ok(digest)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};

    #[test]
    fn streaming_executable_fingerprint_matches_portable_sha256_at_chunk_boundaries() {
        for length in [
            0usize, 1, 55, 56, 63, 64, 65, 65_535, 65_536, 65_537, 1_048_577,
        ] {
            let bytes = (0..length)
                .map(|index| (index.wrapping_mul(31).wrapping_add(7) & 255) as u8)
                .collect::<Vec<_>>();
            let expected = format!("{:x}", Sha256::digest(&bytes));
            assert_eq!(
                hash_reader(bytes.as_slice()).unwrap(),
                expected,
                "length {length}"
            );
        }
    }
}
