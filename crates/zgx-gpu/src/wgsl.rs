//! The renderer's WGSL as naga reads it: without its comments, blank lines
//! and trailing spaces, its vectors' types by their aliases and its float
//! literals typed, made as zgx-gpu builds (`wgsl!`), so each module an app
//! compiles at its start is parsed from less. The files keep theirs.

/// `wgsl!("draw.wgsl")`: the file's text as naga reads it (`stripped`), as
/// a `&'static str` made at build time.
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

/// `wgsl_text!("…")`: a piece of WGSL (a line the renderer edits in a
/// module, or what it becomes) with its words as `wgsl!` writes them
/// (`typed`), so it matches and joins what `wgsl!` gives.
macro_rules! wgsl_text {
    ($text:expr) => {{
        const SOURCE: &[u8] = $text.as_bytes();
        const LEN: usize = $crate::wgsl::typed(SOURCE, 0, SOURCE.len(), &mut [], 0);
        const TEXT: [u8; LEN] = {
            let mut text = [0; LEN];
            $crate::wgsl::typed(SOURCE, 0, SOURCE.len(), &mut text, 0);
            text
        };
        const STR: &str = match ::core::str::from_utf8(&TEXT) {
            Ok(text) => text,
            Err(_) => panic!("WGSL is not UTF-8"),
        };
        STR
    }};
}

/// draw.wgsl's line drawing a box shadow's edge, and what `Shading::Sharp`'s
/// module makes it (`sharp_of`), as written: each `wgsl_text!` gives as
/// `wgsl!` writes it. Its edge antialiased over a device pixel, as
/// Chrome's is, where sigma is the least (a sharp shadow).
pub(crate) const SHARP_SHADOW_LINE: (&str, &str) = (
    "     color.a*=0.5-0.5*e;\n",
    "     color.a*=select(0.5-0.5*e,saturate(0.5-distance*viewport.z),v.shape.z<.0015);\n",
);

/// `Shading::Sharp`'s module: `draw` (draw.wgsl as `wgsl!` gives it), its
/// shadow `line` made `sharp` (`SHARP_SHADOW_LINE`, as `wgsl_text!` gives
/// them), and nothing else. Made at build time too (build.rs parses it).
pub(crate) fn sharp_of(draw: &str, line: &str, sharp: &str) -> String {
    assert!(
        draw.matches(line).count() == 1,
        "draw.wgsl's shadow line: {line}"
    );
    draw.replace(line, sharp)
}

/// `source` (WGSL) line by line, each without its `//` comment and the
/// spaces after its last word, its words as `typed` writes them, and each
/// line left empty so left out, into `out` as far as it reaches; how long
/// the whole is. Its lines keep their indentation, which the renderer's
/// line edits (`continuous_source`) match. (WGSL has no strings, so `//`
/// always begins a comment; the renderer's files hold no block comments,
/// which a build stops at.)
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
            len = typed(source, at, cut, out, len);
            len = put(out, len, b'\n');
        }
        at = end + 1;
    }
    len
}

/// `source[from..to]` into `out` from `len`, with the same meaning in
/// fewer of naga's steps; where it ends. A vector's type as its
/// predeclared alias (`vec4<f32>` as `vec4f`: one word where it was four),
/// and a float literal as an `f32` (`0.5` as `0.5f`): naga reads an
/// untyped one as an abstract float and converts it where it is used,
/// which took near a third of its time.
pub(crate) const fn typed(
    source: &[u8],
    from: usize,
    to: usize,
    out: &mut [u8],
    len: usize,
) -> usize {
    let (mut i, mut len) = (from, len);
    while i < to {
        let after_word = i > from && word(source[i - 1]);
        if !after_word
            && i + 9 <= to
            && source[i] == b'v'
            && source[i + 1] == b'e'
            && source[i + 2] == b'c'
            && matches!(source[i + 3], b'2'..=b'4')
            && source[i + 4] == b'<'
            && matches!(source[i + 5], b'f' | b'i' | b'u')
            && source[i + 6] == b'3'
            && source[i + 7] == b'2'
            && source[i + 8] == b'>'
        {
            len = put(out, len, b'v');
            len = put(out, len, b'e');
            len = put(out, len, b'c');
            len = put(out, len, source[i + 3]);
            len = put(out, len, source[i + 5]);
            i += 9;
            continue;
        }
        if !after_word && (digit(source, i, to) || (source[i] == b'.' && digit(source, i + 1, to)))
        {
            let mut end = i;
            while digit(source, end, to) {
                end += 1;
            }
            let mut float = false;
            if end < to && source[end] == b'.' {
                float = true;
                end += 1;
                while digit(source, end, to) {
                    end += 1;
                }
            }
            if end < to && matches!(source[end], b'e' | b'E') {
                let sign = end + 1 < to && matches!(source[end + 1], b'+' | b'-');
                let first = end + 1 + sign as usize;
                if digit(source, first, to) {
                    float = true;
                    end = first;
                    while digit(source, end, to) {
                        end += 1;
                    }
                }
            }
            while i < end {
                len = put(out, len, source[i]);
                i += 1;
            }
            if float && !(end < to && word(source[end])) {
                len = put(out, len, b'f');
            }
            continue;
        }
        len = put(out, len, source[i]);
        i += 1;
    }
    len
}

const fn digit(source: &[u8], at: usize, to: usize) -> bool {
    at < to && source[at].is_ascii_digit()
}

const fn word(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

const fn put(out: &mut [u8], len: usize, byte: u8) -> usize {
    if len < out.len() {
        out[len] = byte;
    }
    len + 1
}

/// Where draw.wgsl's quad pipelines' own stages start, `fs` first: the
/// modules built on it take what's before (`DRAW_SHARED`).
pub(crate) const QUADS_OWN: &str = "@fragment fn fs(";

/// How much of `text` (draw.wgsl, `stripped`) the modules built on it take:
/// up to `QUADS_OWN`, or all of it without.
pub(crate) const fn shared_len(text: &str) -> usize {
    let (text, own) = (text.as_bytes(), QUADS_OWN.as_bytes());
    let mut at = 0;
    while at + own.len() <= text.len() {
        let mut i = 0;
        while i < own.len() && text[at + i] == own[i] {
            i += 1;
        }
        if i == own.len() {
            return at;
        }
        at += 1;
    }
    text.len()
}

/// The line of polyline.wgsl's `zgx_polyline` that hands an area to
/// area.wgsl's `zgx_area`, as the file has it.
pub(crate) const AREA_BRANCH: &str = " if v.shape.x>.5 {return zgx_area(v);}\n";

/// The polyline strokes' module: draw.wgsl's `shared` part, whose vertex
/// stage and clip regions they share, `strokes` (polyline.wgsl) and its
/// filled `area` (area.wgsl) where they draw on the GPU, each as `wgsl!`
/// gives it, `branch` the `AREA_BRANCH` so. Made at build time too
/// (build.rs parses both).
pub(crate) fn polyline_of(shared: &str, strokes: &str, area: Option<&str>, branch: &str) -> String {
    if let Some(area) = area {
        return format!("{shared}\n{strokes}\n{area}");
    }
    // Without the branch to areas, not only their shader: FXC's optimizer
    // still overflowed on a branch to a stub returning nothing, where the
    // module without it compiles.
    assert!(strokes.contains(branch), "polyline.wgsl's branch to areas");
    format!("{shared}\n{}", strokes.replace(branch, ""))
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
    fn vector_types_are_their_aliases_and_float_literals_typed() {
        let source = b"fn f(a:vec4<f32>)->vec2<u32> {let b=vec3<i32>(1); let c=myvec2<f32>(.5,0.,1.5e-3,2e4,7,3u,0.5f,1e-4h,x2.y,a.x1);}\n";
        let mut out = [0; 160];
        let len = stripped(source, &mut out);
        assert_eq!(
            std::str::from_utf8(&out[..len]).unwrap(),
            "fn f(a:vec4f)->vec2u {let b=vec3i(1); let c=myvec2<f32>(.5f,0.f,1.5e-3f,2e4f,7,3u,0.5f,1e-4h,x2.y,a.x1);}\n"
        );
        assert_eq!(stripped(source, &mut []), len);
        assert_eq!(wgsl_text!(" if v.shape.x>.5 {"), " if v.shape.x>.5f {");
    }
}
