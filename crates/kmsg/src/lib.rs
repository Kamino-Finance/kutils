//! Program log macros, moved from kvault (`programs/kvault/src/utils/macros.rs`): [`kmsg!`] and
//! [`kmsg_sized!`] format a log line into a stack buffer instead of `msg!`'s heap `String`, which a
//! program's bump allocator never frees.
//!
//! - [`kmsg!`] uses a [`DEFAULT_LINE_LEN`]-byte buffer.
//! - [`kmsg_sized!`] takes the buffer length, for a longer line. On SBPF v0, where every stack frame
//!   is 4 KiB, keep it at most [`MAX_LINE_LEN`] bytes.
//!
//! The buffer is in the stack frame of a function that is never inlined, so it doesn't add to the
//! caller's. A line longer than its buffer is cut at a character boundary and ends with `…`;
//! logging never fails. A line without arguments is logged as it is, without a copy.
//!
//! `sol_log` is reached through `$crate::__private` (from `solana-msg`, the crate
//! `solana_program::log` re-exports it from), so the macros work from another crate.
//!
//! With the `fit-check` feature (for tests on the host), `assert_fits` checks that a line fits
//! its buffer, formatted as kmsg does:
//!
//! ```ignore
//! kmsg::assert_fits::<512>(format_args!("{:?}", worst_case_metadata));
//! // For a plain `kmsg!` call:
//! kmsg::assert_fits::<{ kmsg::DEFAULT_LINE_LEN }>(format_args!("tk {}", token));
//! ```
//!
//! It checks the arguments a test gives it, not every log call.

use core::fmt::{self, Write};

#[cfg(all(feature = "fit-check", not(target_os = "solana")))]
mod fit_check;
#[cfg(all(feature = "fit-check", not(target_os = "solana")))]
pub use fit_check::assert_fits;

#[doc(hidden)]
pub mod __private {
    pub use solana_msg::sol_log;
}

/// The buffer length of [`kmsg!`]. 256 bytes fit about 91% of the log calls in Scope, kvault,
/// Klend, Farms, Metavault and yvaults; a longer line takes [`kmsg_sized!`].
pub const DEFAULT_LINE_LEN: usize = 256;

/// The longest buffer [`kmsg_sized!`] should take: on SBPF v0 every stack frame is 4 KiB, and the
/// buffer is in a frame of its own.
pub const MAX_LINE_LEN: usize = 4000;

/// The marker at the end of a log line cut to fit its buffer.
const CUT_MARKER: &str = "…";

/// Logs a formatted line from a [`DEFAULT_LINE_LEN`]-byte stack buffer: `msg!` without the heap.
/// A longer line is cut, with a marker; use [`kmsg_sized!`] for it.
#[macro_export]
macro_rules! kmsg {
    ($($arg:tt)*) => {
        $crate::log_formatted::<{ $crate::DEFAULT_LINE_LEN }>(::core::format_args!($($arg)*))
    };
}

/// Same as [`kmsg!`] with a buffer of the given length (a constant, at most [`MAX_LINE_LEN`]).
#[macro_export]
macro_rules! kmsg_sized {
    ($capacity:expr, $($arg:tt)*) => {
        $crate::log_formatted::<{ $capacity }>(::core::format_args!($($arg)*))
    };
}

/// Logs `args`: what [`kmsg!`] and [`kmsg_sized!`] call. Inlined, so the compiler resolves at each
/// call site whether the line has arguments. A line without them is logged as it is; any other
/// line is formatted into an `N`-byte stack buffer by `log_buffered`.
#[inline(always)]
pub fn log_formatted<const N: usize>(args: fmt::Arguments<'_>) {
    match args.as_str() {
        Some(text) => __private::sol_log(text),
        None => log_buffered::<N>(args),
    }
}

/// Never inlined, so the buffer is in this function's own frame. It holds only the buffer: the
/// formatting is in one function shared by every `N`.
#[inline(never)]
fn log_buffered<const N: usize>(args: fmt::Arguments<'_>) {
    let mut buffer = [0u8; N];
    log_into(&mut buffer, args);
}

/// Formats `args` into `buffer` and logs the result.
#[inline(never)]
fn log_into(buffer: &mut [u8], args: fmt::Arguments<'_>) {
    __private::sol_log(format_into(buffer, args));
}

/// Formats `args` into `buffer` (zeroed, for speed only). A line longer than the buffer is cut at
/// a character boundary and ends with [`CUT_MARKER`] (if the buffer has room for it).
fn format_into<'a>(buffer: &'a mut [u8], args: fmt::Arguments<'_>) -> &'a str {
    let capacity = buffer.len();
    let mut line = Line {
        rest: &mut *buffer,
        cut: false,
    };
    // Writing stops at the first piece that doesn't fit; what fit stays. `fmt::write` costs a few
    // CU less than `write_fmt`, which first checks again for a line without arguments.
    let _ = fmt::write(&mut line, args);
    let mut len = capacity - line.rest.len();
    if line.cut {
        len = mark_cut(buffer, len);
    } else if let Some(text) = padded_text(buffer, len) {
        return text;
    }
    text(buffer, len)
}

/// The first `len` bytes as text. Only whole characters are copied in, so they are always valid
/// UTF-8.
fn text(bytes: &[u8], len: usize) -> &str {
    core::str::from_utf8(&bytes[..len]).unwrap_or_default()
}

/// `core::str::from_utf8` checks ASCII two words at a time, then the rest byte by byte.
const SCAN_BLOCK_LEN: usize = 2 * core::mem::size_of::<usize>();

/// The shortest byte-by-byte rest for which [`padded_text`] costs less than [`text`] (measured).
const MIN_PADDED_TAIL: usize = 3;

/// Same as [`text`], cheaper when the line ends in ASCII: checks the line together with the bytes
/// after it up to a whole block (zeroes, in a zeroed buffer), then takes the line out of the checked
/// text. `None` when the rest is too short, the buffer has no room for the whole block, or those
/// bytes are not valid UTF-8.
fn padded_text(bytes: &[u8], len: usize) -> Option<&str> {
    let tail = len % SCAN_BLOCK_LEN;
    if tail < MIN_PADDED_TAIL {
        return None;
    }
    let padded = bytes.get(..len - tail + SCAN_BLOCK_LEN)?;
    core::str::from_utf8(padded).ok()?.get(..len)
}

/// Replaces the end of a cut line of `len` bytes with [`CUT_MARKER`], at a character boundary.
/// Returns the new length.
fn mark_cut(bytes: &mut [u8], len: usize) -> usize {
    let Some(mut end) = bytes.len().checked_sub(CUT_MARKER.len()) else {
        return len;
    };
    end = end.min(len);
    // Step back to the start of the character that `end` falls in.
    while end > 0 && end < len && is_continuation_byte(bytes[end]) {
        end -= 1;
    }
    bytes[end..end + CUT_MARKER.len()].copy_from_slice(CUT_MARKER.as_bytes());
    end + CUT_MARKER.len()
}

/// Whether `byte` is the second or a later byte of a UTF-8 character: `10xxxxxx`.
fn is_continuation_byte(byte: u8) -> bool {
    byte & 0b1100_0000 == 0b1000_0000
}

/// A log line being formatted into a buffer: `rest` is the part not written yet.
struct Line<'a> {
    rest: &'a mut [u8],
    cut: bool,
}

impl Write for Line<'_> {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        let rest = core::mem::take(&mut self.rest);
        if text.len() <= rest.len() {
            let (written, rest) = rest.split_at_mut(text.len());
            copy_piece(written, text.as_bytes());
            self.rest = rest;
            return Ok(());
        }
        let mut take = rest.len();
        while !text.is_char_boundary(take) {
            take -= 1;
        }
        let (written, rest) = rest.split_at_mut(take);
        written.copy_from_slice(&text.as_bytes()[..take]);
        self.rest = rest;
        self.cut = true;
        Err(fmt::Error)
    }
}

/// Copies `src` into `dst` (same length). Copying a piece of at most 16 bytes as two overlapping
/// fixed-size chunks costs less than the `memcpy` syscall.
#[inline(always)]
fn copy_piece(dst: &mut [u8], src: &[u8]) {
    // Not a `match` on the length: measured, it cost about 90 CU more on scope's refresh line.
    if src.len() > 16 {
        dst.copy_from_slice(src);
    } else if src.len() >= 8 {
        copy_ends::<8>(dst, src);
    } else if src.len() >= 4 {
        copy_ends::<4>(dst, src);
    } else if src.len() >= 2 {
        copy_ends::<2>(dst, src);
    } else if src.len() == 1 {
        dst[0] = src[0];
    }
}

/// Copies the first and the last `K` bytes of `src` (at least `K` bytes long) into `dst`.
#[inline(always)]
fn copy_ends<const K: usize>(dst: &mut [u8], src: &[u8]) {
    let last = src.len() - K;
    dst[..K].copy_from_slice(&src[..K]);
    dst[last..last + K].copy_from_slice(&src[last..]);
}
