//! Copying text to the clipboard.

use std::io::{self, Write};

/// Where a text was copied to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Copied {
    /// The clipboard of the system.
    System,
    /// Without one, as over ssh, the terminal was asked to copy (OSC 52); it may not.
    Terminal,
}

/// The clipboard of the system, opened at the first copy, or the terminal when there is none.
#[derive(Default)]
pub struct Clipboard {
    system: Option<arboard::Clipboard>,
}

impl Clipboard {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn copy(&mut self, text: &str) -> io::Result<Copied> {
        if self.system.is_none() {
            self.system = arboard::Clipboard::new().ok();
        }
        if let Some(system) = &mut self.system {
            if system.set_text(text).is_ok() {
                return Ok(Copied::System);
            }
            self.system = None;
        }
        let mut stdout = io::stdout();
        write!(stdout, "\x1b]52;c;{}\x07", base64(text.as_bytes()))?;
        stdout.flush()?;
        Ok(Copied::Terminal)
    }
}

fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut encoded = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let triple =
            chunk.iter().enumerate().fold(0u32, |triple, (index, &byte)| triple | u32::from(byte) << (16 - 8 * index));
        for index in 0..4 {
            match index <= chunk.len() {
                true => encoded.push(ALPHABET[(triple >> (18 - 6 * index) & 0x3f) as usize] as char),
                false => encoded.push('='),
            }
        }
    }
    encoded
}

#[cfg(test)]
mod tests {
    #[test]
    fn encodes_base64_with_padding() {
        assert_eq!(super::base64(b""), "");
        assert_eq!(super::base64(b"f"), "Zg==");
        assert_eq!(super::base64(b"fo"), "Zm8=");
        assert_eq!(super::base64(b"foo"), "Zm9v");
        assert_eq!(super::base64("привет".as_bytes()), "0L/RgNC40LLQtdGC");
    }
}
