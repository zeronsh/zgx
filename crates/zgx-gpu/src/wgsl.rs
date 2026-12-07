//! The renderer's WGSL as naga reads it: without its comments, blank lines
//! and trailing spaces, and with `vec4f` for `vec4<f32>`, made as zgx-gpu
//! builds (`wgsl!`), so each module an app compiles at its start is parsed
//! from less. The files keep theirs.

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
/// spaces after its last word, its vectors' types by their aliases
/// (`vec4<f32>` as `vec4f`), and each line left empty so left out, into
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
                // `vec4<f32>` as its predeclared alias, `vec4f`: one token
                // where it was four.
                let vector = i + 9 <= cut
                    && source[i] == b'v'
                    && source[i + 1] == b'e'
                    && source[i + 2] == b'c'
                    && source[i + 4] == b'<'
                    && source[i + 6] == b'3'
                    && source[i + 7] == b'2'
                    && source[i + 8] == b'>'
                    && matches!(source[i + 3], b'2'..=b'4')
                    && matches!(source[i + 5], b'f' | b'i' | b'u')
                    && (i == at || !matches!(source[i - 1], b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'_'));
                let mut k = 0;
                while k < if vector { 5 } else { 1 } {
                    if len < out.len() {
                        out[len] = match (i == cut, vector, k) {
                            (true, ..) => b'\n',
                            (_, true, 4) => source[i + 5],
                            _ => source[i + k],
                        };
                    }
                    len += 1;
                    k += 1;
                }
                i += if vector { 9 } else { 1 };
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

    #[test]
    fn a_vector_type_is_its_alias() {
        let source = b"fn f(a:vec4<f32>)->vec2<u32> {let b=vec3<i32>(1); let c=myvec2<f32>;}\n";
        let mut out = [0; 128];
        let len = stripped(source, &mut out);
        assert_eq!(
            &out[..len],
            b"fn f(a:vec4f)->vec2u {let b=vec3i(1); let c=myvec2<f32>;}\n"
        );
        assert_eq!(stripped(source, &mut []), len);
    }
}
