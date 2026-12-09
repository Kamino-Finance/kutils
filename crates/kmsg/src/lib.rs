














use core::fmt::{self, Write};

#[doc(hidden)]
pub mod __private {
    pub use solana_msg::sol_log;
}



pub const DEFAULT_LINE_LEN: usize = 256;



pub const MAX_LINE_LEN: usize = 4000;


const CUT_MARKER: &str = "…";



#[macro_export]
macro_rules! kmsg {
    ($($arg:tt)*) => {
        $crate::log_formatted::<{ $crate::DEFAULT_LINE_LEN }>(::core::format_args!($($arg)*))
    };
}


#[macro_export]
macro_rules! kmsg_sized {
    ($capacity:expr, $($arg:tt)*) => {
        $crate::log_formatted::<{ $capacity }>(::core::format_args!($($arg)*))
    };
}




#[inline(never)]
pub fn log_formatted<const N: usize>(args: fmt::Arguments<'_>) {
    let mut buffer = [0u8; N];
    log_into(&mut buffer, args);
}


#[inline(never)]
fn log_into(buffer: &mut [u8], args: fmt::Arguments<'_>) {
    match args.as_str() {
        Some(text) => __private::sol_log(text),
        None => __private::sol_log(format_into(buffer, args)),
    }
}



fn format_into<'a>(buffer: &'a mut [u8], args: fmt::Arguments<'_>) -> &'a str {
    let mut line = Line {
        bytes: buffer,
        len: 0,
        cut: false,
    };

    let _ = line.write_fmt(args);
    line.finish()
}


struct Line<'a> {
    bytes: &'a mut [u8],
    len: usize,
    cut: bool,
}

impl<'a> Line<'a> {


    fn finish(mut self) -> &'a str {
        if self.cut {
            self.mark_cut();
        }
        let Line { bytes, len, .. } = self;

        core::str::from_utf8(&bytes[..len]).unwrap_or_default()
    }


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







