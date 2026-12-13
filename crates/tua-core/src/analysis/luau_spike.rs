//! Retained upstream Luau sessions and native allocation ownership.

use std::ffi::{c_char, c_void};
use std::ptr::NonNull;

mod session;
pub use session::*;

unsafe extern "C" {
    fn tua_luau_spike_cancellation_new() -> *mut c_void;
    fn tua_luau_spike_cancel(handle: *mut c_void);
    fn tua_luau_spike_cancellation_free(handle: *mut c_void);
    fn tua_luau_spike_session_new() -> *mut c_void;
    fn tua_luau_spike_session_free(session: *mut c_void);
    fn tua_luau_spike_free(result: *mut c_char);
}

struct Cancellation(NonNull<c_void>);

// The native handle retains a shared_ptr to FrontendCancellationToken. Its
// only concurrent operation is an atomic cancellation flag; the Rust owner
// outlives the scoped polling thread and the native analyze call.
unsafe impl Sync for Cancellation {}
// Ownership may move to the last clone of a request token. Native shared_ptr
// ownership and its atomic cancellation state have no thread affinity.
unsafe impl Send for Cancellation {}

impl Cancellation {
    fn new() -> Result<Self, String> {
        NonNull::new(unsafe { tua_luau_spike_cancellation_new() })
            .map(Self)
            .ok_or_else(|| "failed to allocate Luau cancellation handle".into())
    }

    fn cancel(&self) {
        unsafe { tua_luau_spike_cancel(self.0.as_ptr()) }
    }
}

impl Drop for Cancellation {
    fn drop(&mut self) {
        unsafe { tua_luau_spike_cancellation_free(self.0.as_ptr()) }
    }
}

struct OwnedResponse(NonNull<c_char>);

impl Drop for OwnedResponse {
    fn drop(&mut self) {
        unsafe { tua_luau_spike_free(self.0.as_ptr()) }
    }
}

#[derive(Default)]
struct NativeSession(Option<NonNull<c_void>>);

impl std::fmt::Debug for NativeSession {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NativeSession")
            .field("initialized", &self.0.is_some())
            .finish()
    }
}

// Native Session has no Rust callbacks or borrowed arena pointers. Access and
// destruction are serialized by the host mutex. Native operations on a
// session do not overlap.
unsafe impl Send for NativeSession {}

impl Drop for NativeSession {
    fn drop(&mut self) {
        if let Some(session) = self.0.take() {
            unsafe { tua_luau_spike_session_free(session.as_ptr()) }
        }
    }
}

impl NativeSession {
    fn handle(&mut self) -> Result<NonNull<c_void>, String> {
        if let Some(session) = self.0 {
            return Ok(session);
        }
        let session = NonNull::new(unsafe { tua_luau_spike_session_new() })
            .ok_or_else(|| "failed to allocate native Luau session".to_owned())?;
        self.0 = Some(session);
        Ok(session)
    }
}
