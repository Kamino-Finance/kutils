//! Program log macros, moved from kvault (`programs/kvault/src/utils/macros.rs`): [`kmsg!`] and
//! [`kmsg_sized!`] format a log line into a stack buffer instead of `msg!`'s heap `String`, which a
//! program's bump allocator never frees.
//!
//! - [`kmsg!`] uses a [`DEFAULT_LINE_LEN`]-byte buffer.
//! - [`kmsg_sized!`] takes the buffer length, for a longer line. On SBPF v0, where every stack frame
//!   is 4 KiB, keep it at most [`MAX_LINE_LEN`] bytes.
//!
//! The buffer is in [`log_formatted`]'s own stack frame (it is never inlined), so it doesn't add to
//! the caller's. A line longer than its buffer is cut at a character boundary and ends with `…`;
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

/// The longest buffer [`kmsg_sized!`] should take: on SBPF v0 every stack frame is 4 KiB, and
/// [`log_formatted`]'s frame holds the buffer.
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

/// Logs `args`, formatted into an `N`-byte stack buffer: what [`kmsg!`] and [`kmsg_sized!`] call.
/// Never inlined, so the buffer is in this function's own frame. It holds only the buffer: the
/// formatting is in one function shared by every `N`.
#[inline(never)]
pub fn log_formatted<const N: usize>(args: fmt::Arguments<'_>) {
    let mut buffer = [0u8; N];
    log_into(&mut buffer, args);
}

/// Formats `args` into `buffer` and logs the result; a line without arguments is logged as it is.
#[inline(never)]
fn log_into(buffer: &mut [u8], args: fmt::Arguments<'_>) {
    match args.as_str() {
        Some(text) => __private::sol_log(text),
        None => __private::sol_log(format_into(buffer, args)),
    }
}

/// Formats `args` into `buffer`. A line longer than the buffer is cut at a character boundary and
/// ends with [`CUT_MARKER`] (if the buffer has room for it).
fn format_into<'a>(buffer: &'a mut [u8], args: fmt::Arguments<'_>) -> &'a str {
    let mut line = Line {
        bytes: buffer,
        len: 0,
        cut: false,
    };
    // Writing stops at the first piece that doesn't fit; what fit stays.
    let _ = line.write_fmt(args);
    line.finish()
}

/// A log line being formatted into a buffer.
struct Line<'a> {
    bytes: &'a mut [u8],
    len: usize,
    cut: bool,
}

impl<'a> Line<'a> {
    /// The formatted text, ending with [`CUT_MARKER`] if the line was cut. Consumes the line, so
    /// the text borrows the buffer, not the line.
    fn finish(mut self) -> &'a str {
        if self.cut {
            self.mark_cut();
        }
        let Line { bytes, len, .. } = self;
        // Only whole characters are copied in, so the bytes are always valid UTF-8.
        core::str::from_utf8(&bytes[..len]).unwrap_or_default()
    }

    /// Replaces the end of a cut line with [`CUT_MARKER`], at a character boundary.
    fn mark_cut(&mut self) {
        let Some(mut end) = self.bytes.len().checked_sub(CUT_MARKER.len()) else {
            return;
        };
        end = end.min(self.len);
        while !self.text().is_char_boundary(end) {
            end -= 1;
        }
        self.bytes[end..end + CUT_MARKER.len()].copy_from_slice(CUT_MARKER.as_bytes());
        self.len = end + CUT_MARKER.len();
    }

    fn text(&self) -> &str {
        core::str::from_utf8(&self.bytes[..self.len]).unwrap_or_default()
    }
}

impl Write for Line<'_> {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        let mut take = text.len().min(self.bytes.len() - self.len);
        while !text.is_char_boundary(take) {
            take -= 1;
        }
        self.bytes[self.len..self.len + take].copy_from_slice(&text.as_bytes()[..take]);
        self.len += take;
        if take < text.len() {
            self.cut = true;
            return Err(fmt::Error);
        }
        Ok(())
    }
}
