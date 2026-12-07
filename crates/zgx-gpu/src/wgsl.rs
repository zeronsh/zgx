//! The renderer's WGSL as naga reads it: without its comments, blank lines
//! and trailing spaces, made as zgx-gpu builds (`wgsl!`), so each module an
//! app compiles at its start is lexed shorter. The files keep them.

/// `wgsl!("draw.wgsl")`: the file's text, without its comments and blank
/// lines (`stripped`), as a `&'static str` made at build time.
macro_rules! wgsl {
    ($file:literal) => {{
        const SOURCE: &[u8] = include_bytes!($file);
        const LEN: usize = $crate::wgsl::stripped(SOURCE, &mut []);
        const TEXT: [u8; LEN] = {
            let mut text = [0; LEN];
            $crate::wgsl::stripped(SOURCE, &mut text);
            text
        };
        const STR: &str = match ::core::str::from_utf8(&TEXT) {
            Ok(text) => text,
            Err(_) => panic!(concat!($file, " is not UTF-8")),
        };
        STR
    }};
}

/// `source` (WGSL) line by line, each without its `//` comment and the
/// spaces after its last word, and each line left empty so left out, into
/// `out` as far as it reaches; how long the whole is. Its lines keep their
/// indentation, which the renderer's line edits (`continuous_source`)
/// match. (WGSL has no strings, so `//` always begins a comment; the
/// renderer's files hold no block comments, which a build stops at.)
pub(crate) const fn stripped(source: &[u8], out: &mut [u8]) -> usize {
    let (mut at, mut len) = (0, 0);
    while at < source.len() {
        let mut end = at;
        while end < source.len() && source[end] != b'\n' {
            end += 1;
        }
        let mut cut = at;
        while cut < end && !(source[cut] == b'/' && cut + 1 < end && source[cut + 1] == b'/') {
            assert!(
                !(source[cut] == b'/' && cut + 1 < end && source[cut + 1] == b'*'),
                "a block comment in the renderer's WGSL"
            );
            cut += 1;
        }
        while cut > at && source[cut - 1].is_ascii_whitespace() {
            cut -= 1;
        }
        if cut > at {
            let mut i = at;
            while i <= cut {
                if len < out.len() {
                    out[len] = if i == cut { b'\n' } else { source[i] };
                }
                len += 1;
                i += 1;
            }
        }
        at = end + 1;
    }
    len
}

#[cfg(test)]
mod tests {
    use super::stripped;

    #[test]
    fn a_shader_loses_its_comments_and_blank_lines_alone() {
        let source = b"// About it.\n\n  let a=1; // one\n\n\n  fn f() {}   \n// end";
        let mut out = [0; 64];
        let len = stripped(source, &mut out);
        assert_eq!(&out[..len], b"  let a=1;\n  fn f() {}\n");
        assert_eq!(stripped(source, &mut []), len);
    }
}
