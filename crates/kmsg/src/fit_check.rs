//! [`assert_fits`], for tests on the host (feature `fit-check`, not built for SBF).

use std::fmt::{self, Write};

use crate::{text, Line};

/// Formats `args` as [`log_formatted::<N>`](crate::log_formatted) does, with the same writer, and
/// returns the line's length in bytes. Panics, with `N` and the line formatted again (its text and
/// length), when kmsg would cut the line; panics, with the part written so far, when formatting
/// fails (a `Display` or `Debug` returns an error). When kmsg would cut the line, the arguments are
/// formatted a second time for the message, so a formatter that can only run once fails the test
/// with its own panic instead.
///
/// A test gives it the longest arguments a log call can take: it checks those, not the call.
/// A line without arguments is checked too, though kmsg logs it whole: `format_args!` folds
/// literal values into the text, so a test's literal values leave no arguments.
///
/// The host toolchain formats the line, not the program's, so leave some spare bytes rather than
/// an exact fit.
///
/// ```
/// let token_index = u16::MAX;
/// assert_eq!(kmsg::assert_fits::<16>(format_args!("tk {}", token_index)), 8);
/// // For a plain `kmsg!` call:
/// kmsg::assert_fits::<{ kmsg::DEFAULT_LINE_LEN }>(format_args!("tk {}", token_index));
/// ```
#[track_caller]
pub fn assert_fits<const N: usize>(args: fmt::Arguments<'_>) -> usize {
    let mut buffer = [0u8; N];
    let mut line = Line {
        rest: &mut buffer,
        cut: false,
    };
    let formatted = line.write_fmt(args);
    let (len, cut) = (N - line.rest.len(), line.cut);
    if cut {
        let mut whole = String::new();
        let formatted_whole = whole.write_fmt(args);
        assert!(
            formatted_whole.is_ok(),
            "formatting the line failed after {} bytes, longer than its {}-byte buffer: {}",
            whole.len(),
            N,
            whole
        );
        panic!(
            "the line does not fit its {}-byte buffer; formatted again, it is {} bytes: {}",
            N,
            whole.len(),
            whole
        );
    }
    assert!(
        formatted.is_ok(),
        "formatting the line failed after {} bytes: {}",
        len,
        text(&buffer, len)
    );
    len
}
