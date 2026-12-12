//! The face a character the text's families lack falls back to on Windows,
//! as Chrome picks it there (Blink's `font_fallback_win.cc` and
//! `FontCache::GetFallbackFamilyNameFromHardcodedChoices`). Blink doesn't ask
//! DirectWrite first. It takes a family from a table by the character's
//! script, the first of the script's candidates installed (Hebrew's David,
//! else Segoe UI; Thai's Tahoma; Georgian's Sylfaen; Greek's and Cyrillic's
//! Times New Roman), and uses it if its face at the text's weight and style
//! has the character. Failing that, it takes the first of a list of
//! wide-coverage families that has it (Tahoma first). Only then does it ask
//! DirectWrite's own fallback, which zgx leaves to cosmic-text's lists.
//! Before any of it, Blink tries the standard font of the content's
//! language (`standard_families`). Each family's face is the one
//! DirectWrite matches at the text's weight and style
//! (`GetFirstMatchingFont`), as Skia's font manager asks it for Chrome.
//!
//! Characters of no script of their own (Common and Inherited: digits,
//! punctuation, symbols, emoji) are left to cosmic-text, whose emoji and
//! symbol handling already follows Chrome's.
use cosmic_text::{PlatformFace, fontdb};
use unicode_script::UnicodeScript;
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_ITALIC,
    DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STYLE_OBLIQUE, DWRITE_FONT_WEIGHT,
    DWRITE_INFORMATIONAL_STRING_POSTSCRIPT_NAME, DWriteCreateFactory, IDWriteFactory, IDWriteFont,
    IDWriteFontCollection, IDWriteLocalFontFileLoader,
};
use windows::core::{BOOL, HSTRING, Interface};

/// Install Chrome's Windows fallback on `fonts`
/// (`FontSystem::set_platform_fallback`), with the standard font of the
/// language text is in first, as zgx's own font system has it
/// (`standard_families`).
#[doc(hidden)]
pub fn install_direct_write_fallback(fonts: &mut cosmic_text::FontSystem) {
    fonts.set_platform_fallback(Some(Box::new(face)), standard_families);
}

/// Install it with Chrome's standard fonts first (`chrome_standard_families`:
/// Times New Roman for Latin text), for text drawn as Chrome draws it.
#[doc(hidden)]
pub fn install_chrome_direct_write_fallback(fonts: &mut cosmic_text::FontSystem) {
    fonts.set_platform_fallback(Some(Box::new(face)), chrome_standard_families);
}

/// The standard font for `locale`'s script tried for a character the text's
/// families lack: Chrome's for Japanese, Korean, Chinese and Devanagari
/// (`chrome_standard_families`), all sans. None for the rest, where Chrome's
/// is Times New Roman, as on macOS (`core_text_fallback::standard_families`):
/// a sans face's missing character drew in a serif.
pub(crate) fn standard_families(locale: &str) -> &'static [&'static str] {
    match chrome_standard_families(locale) {
        ["Times New Roman"] => &[],
        families => families,
    }
}

/// Chrome's standard font for `locale`'s script on Windows
/// (`locale_settings_win.grd`'s `IDS_STANDARD_FONT_FAMILY_*`), which Blink
/// tries before the platform's fallback: Japanese, Korean, simplified and
/// traditional Chinese, Devanagari, else Times New Roman.
pub(crate) fn chrome_standard_families(locale: &str) -> &'static [&'static str] {
    let mut subtags = locale.split(['-', '_']).map(str::to_ascii_lowercase);
    let language = subtags.next().unwrap_or_default();
    let rest: Vec<String> = subtags.collect();
    let has = |tag: &str| rest.iter().any(|subtag| subtag == tag);
    match language.as_str() {
        "ja" => &["Noto Sans JP", "Noto Sans CJK JP", "Meiryo", "Yu Gothic"],
        "ko" => &["Noto Sans KR", "Noto Sans CJK KR", "Malgun Gothic"],
        "zh" if has("hant") || has("tw") || has("hk") || has("mo") => {
            &["Noto Sans TC", "Noto Sans CJK TC", "Microsoft JhengHei"]
        }
        "zh" => &["Noto Sans SC", "Noto Sans CJK SC", "Microsoft YaHei"],
        "hi" | "mr" | "ne" | "sa" => &["Nirmala UI"],
        _ => &["Times New Roman"],
    }
}

/// Blink's candidates for a script (`InitializeScriptFontMap`), by its ISO
/// 15924 code; Han's by the language the run's Han is in (`han`, as
/// cosmic-text's `FontFeatures::HAN`), as Blink takes the content
/// language's (`LayoutLocale::LocaleForHan`): Japanese, Korean, traditional
/// Chinese (Taiwan's and Hong Kong's), else simplified Chinese, as for an
/// English system.
fn script_families(script: &str, han: u32) -> &'static [&'static str] {
    const HISTORIC: &[&str] = &["Segoe UI Historic"];
    const HISTORIC_SYMBOL: &[&str] = &["Segoe UI Historic", "Segoe UI Symbol"];
    const SYMBOL: &[&str] = &["Segoe UI Symbol"];
    const EBRIMA: &[&str] = &["Ebrima"];
    const NIRMALA: &[&str] = &["Nirmala UI"];
    const JAPANESE: &[&str] = &[
        "Noto Sans JP",
        "Noto Sans CJK JP",
        "Meiryo",
        "Yu Gothic",
        "MS PGothic",
        "Microsoft YaHei",
    ];
    const KOREAN: &[&str] = &["Noto Sans KR", "Noto Sans CJK KR", "Malgun Gothic", "Gulim"];
    const TRADITIONAL: &[&str] = &[
        "Noto Sans TC",
        "Noto Sans CJK TC",
        "Microsoft JhengHei",
        "pmingli",
    ];
    match script {
        "Arab" => &["Tahoma", "Segoe UI"],
        "Armn" => &["Segoe UI", "Sylfaen"],
        "Beng" => &["Nirmala UI", "Vrinda"],
        "Brah" | "Cari" | "Xsux" | "Cprt" | "Egyp" | "Armi" | "Phli" | "Prti" | "Khar" | "Lyci"
        | "Lydi" | "Xpeo" | "Sarb" | "Shaw" => HISTORIC,
        "Brai" | "Copt" | "Dsrt" => SYMBOL,
        "Bugi" => &["Leelawadee UI"],
        "Cans" => &["Gadugi", "Euphemia"],
        "Cher" => &["Gadugi", "Plantagenet"],
        "Cyrl" | "Grek" | "Latn" => &["Times New Roman"],
        "Deva" => &["Nirmala UI", "Mangal"],
        "Ethi" => &[
            "Nyala",
            "Abyssinica SIL",
            "Ethiopia Jiret",
            "Visual Geez Unicode",
            "GF Zemen Unicode",
            "Ebrima",
        ],
        "Geor" => &["Sylfaen", "Segoe UI"],
        "Glag" | "Goth" | "Merc" | "Ogam" | "Ital" | "Orkh" | "Runr" => HISTORIC_SYMBOL,
        "Gujr" => &["Nirmala UI", "Shruti"],
        "Guru" => &["Nirmala UI", "Raavi"],
        "Hang" => KOREAN,
        "Hebr" => &["David", "Segoe UI"],
        "Hira" | "Kana" => JAPANESE,
        "Java" => &["Javanese Text"],
        "Knda" => &["Tunga", "Nirmala UI"],
        "Khmr" => &[
            "Leelawadee UI",
            "Khmer UI",
            "Khmer OS",
            "MoolBoran",
            "DaunPenh",
        ],
        "Laoo" => &[
            "Leelawadee UI",
            "Lao UI",
            "DokChampa",
            "Saysettha OT",
            "Phetsarath OT",
            "Code2000",
        ],
        "Lisu" => &["Segoe UI"],
        "Mlym" => &["Nirmala UI", "Kartika"],
        "Mtei" | "Olck" | "Sora" => NIRMALA,
        "Mong" => &["Mongolian Baiti"],
        "Mymr" => &["Myanmar Text", "Padauk", "Parabaik", "Myanmar3", "Code2000"],
        "Talu" => &["Microsoft New Tai Lue"],
        "Nkoo" | "Osma" | "Tfng" | "Vaii" => EBRIMA,
        "Orya" => &["Kalinga", "ori1Uni", "Lohit Oriya", "Nirmala UI"],
        "Phag" => &["Microsoft PhagsPa"],
        "Hani" => match han {
            1 => JAPANESE,
            2 => KOREAN,
            5 | 6 => TRADITIONAL,
            _ => &[
                "Noto Sans SC",
                "Noto Sans CJK SC",
                "Microsoft YaHei",
                "simsun",
            ],
        },
        "Sinh" => &["Iskoola Pota", "AksharUnicode", "Nirmala UI"],
        "Syrc" => &["Estrangelo Edessa", "Estrangelo Nisibin", "Code2000"],
        "Tale" => &["Microsoft Tai Le"],
        "Taml" => &["Nirmala UI", "Latha"],
        "Telu" => &["Nirmala UI", "Gautami"],
        "Thaa" => &["MV Boli"],
        "Thai" => &["Tahoma", "Leelawadee UI", "Leelawadee"],
        "Tibt" => &["Microsoft Himalaya", "Jomolhari", "Tibetan Machine Uni"],
        "Bopo" => TRADITIONAL,
        "Yiii" => &["Microsoft Yi Baiti", "Nuosu SIL", "Code2000"],
        _ => &[],
    }
}

/// Blink's wide-coverage families, tried in turn where the script's family
/// lacks the character (`kCommonFonts`; `kCjkFonts` for Han).
fn wide_families(script: &str) -> &'static [&'static str] {
    if script == "Hani" {
        &[
            "arial unicode ms",
            "ms pgothic",
            "simsun",
            "gulim",
            "pmingliu",
            "wenquanyi zen hei",
            "ar pl shanheisun uni",
            "ar pl zenkai uni",
            "han nom a",
            "code2000",
        ]
    } else {
        &[
            "tahoma",
            "arial unicode ms",
            "lucida sans unicode",
            "microsoft sans serif",
            "palatino linotype",
            "dejavu serif",
            "dejavu sasns",
            "freeserif",
            "freesans",
            "gentium",
            "gentiumalt",
            "ms pgothic",
            "simsun",
            "gulim",
            "pmingliu",
            "code2000",
        ]
    }
}

/// The face Chrome falls back to for `c` at `weight`, upright or as the
/// run's face `base` slants; none for a character of no script of its own
/// or where neither list has it.
fn face(
    c: char,
    weight: u16,
    _size: u16,
    base: Option<(&fontdb::Database, fontdb::ID)>,
    han: u32,
) -> Option<PlatformFace> {
    let script = c.script().short_name();
    let candidates = script_families(script, han);
    if candidates.is_empty() {
        return None;
    }
    let style = match base.and_then(|(db, id)| db.face(id)).map(|face| face.style) {
        Some(fontdb::Style::Italic) => DWRITE_FONT_STYLE_ITALIC,
        Some(fontdb::Style::Oblique) => DWRITE_FONT_STYLE_OBLIQUE,
        _ => DWRITE_FONT_STYLE_NORMAL,
    };
    let collection = system_collection()?;
    let matching = |family: &str| matching_font(&collection, family, weight, style);
    let has = |font: &IDWriteFont| {
        // SAFETY: a plain COM call on an owned interface.
        unsafe { font.HasCharacter(u32::from(c)) }.is_ok_and(BOOL::as_bool)
    };
    // The script's first family installed, if it has the character; else
    // the first wide-coverage family that has it.
    let font = candidates
        .iter()
        .find_map(|family| matching(family))
        .filter(has)
        .or_else(|| {
            wide_families(script)
                .iter()
                .filter_map(|family| matching(family))
                .find(has)
        })?;
    let (path, _) = file_of(&font)?;
    Some(PlatformFace {
        post_script_name: post_script_name(&font)?,
        path: path.into(),
        weight,
    })
}

/// `family`'s face in `collection` DirectWrite matches at `weight` and
/// `style`; none where it isn't installed.
fn matching_font(
    collection: &IDWriteFontCollection,
    family: &str,
    weight: u16,
    style: windows::Win32::Graphics::DirectWrite::DWRITE_FONT_STYLE,
) -> Option<IDWriteFont> {
    // SAFETY: plain COM calls; each interface made is owned.
    unsafe {
        let (mut at, mut exists) = (0, BOOL(0));
        collection
            .FindFamilyName(&HSTRING::from(family), &mut at, &mut exists)
            .ok()?;
        if !exists.as_bool() {
            return None;
        }
        collection
            .GetFontFamily(at)
            .ok()?
            .GetFirstMatchingFont(
                DWRITE_FONT_WEIGHT(i32::from(weight)),
                DWRITE_FONT_STRETCH_NORMAL,
                style,
            )
            .ok()
    }
}

/// The system's font collection, in DirectWrite's weight-stretch-style
/// family model, as Skia's font manager takes it for Chrome.
fn system_collection() -> Option<IDWriteFontCollection> {
    // SAFETY: plain COM calls; each interface made is owned.
    unsafe {
        let factory: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED).ok()?;
        let mut collection = None;
        factory
            .GetSystemFontCollection(&mut collection, false)
            .ok()?;
        collection
    }
}

/// `font`'s file, where it is a local one, and its index there.
fn file_of(font: &IDWriteFont) -> Option<(String, u32)> {
    // SAFETY: plain COM calls; each interface made is owned, and the
    // buffer passed is as long as the length given with it.
    unsafe {
        let face = font.CreateFontFace().ok()?;
        let mut count = 0;
        face.GetFiles(&mut count, None).ok()?;
        let mut files = vec![None; count as usize];
        face.GetFiles(&mut count, Some(files.as_mut_ptr())).ok()?;
        let file = files.first()?.as_ref()?;
        let (mut key, mut size) = (std::ptr::null_mut(), 0);
        file.GetReferenceKey(&mut key, &mut size).ok()?;
        let local: IDWriteLocalFontFileLoader = file.GetLoader().ok()?.cast().ok()?;
        let len = local.GetFilePathLengthFromKey(key, size).ok()?;
        let mut path = vec![0; len as usize + 1];
        local.GetFilePathFromKey(key, size, &mut path).ok()?;
        Some((
            String::from_utf16_lossy(&path[..len as usize]),
            face.GetIndex(),
        ))
    }
}

/// `font`'s PostScript name, which finds its face in fontdb's database.
fn post_script_name(font: &IDWriteFont) -> Option<String> {
    // SAFETY: plain COM calls; the buffer is as long as the length given.
    unsafe {
        let (mut strings, mut exists) = (None, BOOL(0));
        font.GetInformationalStrings(
            DWRITE_INFORMATIONAL_STRING_POSTSCRIPT_NAME,
            &mut strings,
            &mut exists,
        )
        .ok()?;
        let strings = strings.filter(|_| exists.as_bool())?;
        let len = strings.GetStringLength(0).ok()?;
        let mut name = vec![0; len as usize + 1];
        strings.GetString(0, &mut name).ok()?;
        Some(String::from_utf16_lossy(&name[..len as usize]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Chrome's choices on Windows: the script's family where it has the
    /// character, at the text's weight; nothing for a character of no
    /// script of its own.
    #[test]
    fn characters_fall_back_to_chromes_family_for_their_script() {
        let fonts = crate::font_cache::system_fonts();
        let installed = |name: &str| {
            fonts
                .db()
                .faces()
                .any(|face| face.families.iter().any(|(family, _)| family == name))
        };
        let family_of = |c: char, weight: u16| {
            let face = face(c, weight, 16, None, 0)?;
            let info = fonts
                .db()
                .faces()
                .find(|info| info.post_script_name == face.post_script_name)?;
            Some((info.families[0].0.clone(), info.weight.0))
        };
        if installed("Tahoma") {
            assert_eq!(family_of('ไ', 400), Some(("Tahoma".into(), 400)));
            assert_eq!(family_of('ไ', 700), Some(("Tahoma".into(), 700)));
        }
        if installed("Sylfaen") {
            assert_eq!(family_of('ქ', 400).map(|f| f.0), Some("Sylfaen".into()));
        }
        if installed("Times New Roman") {
            assert_eq!(
                family_of('λ', 400).map(|f| f.0),
                Some("Times New Roman".into())
            );
        }
        assert_eq!(family_of('1', 400), None);
        assert_eq!(family_of('→', 400), None);
    }

    /// Han's family follows the run's language, as Blink's follows the
    /// content language (`LocaleForHan`): a Japanese text's kanji in the
    /// face its kana take, not in simplified Chinese's.
    #[test]
    fn han_takes_the_family_of_its_runs_language() {
        let first = |han| script_families("Hani", han)[2];
        assert_eq!(first(1), script_families("Hira", 0)[2]);
        assert_eq!(first(2), script_families("Hang", 0)[2]);
        assert_eq!(first(5), "Microsoft JhengHei");
        assert_eq!(first(6), "Microsoft JhengHei");
        assert_eq!(first(0), "Microsoft YaHei");
        assert_eq!(first(4), "Microsoft YaHei");
    }

    #[test]
    fn chromes_standard_font_is_times_new_roman_and_zgxs_none_for_latin() {
        assert_eq!(chrome_standard_families("en-US"), &["Times New Roman"]);
        assert_eq!(standard_families("en-US"), &[] as &[&str]);
        assert_eq!(
            standard_families("zh-Hant-HK"),
            &["Noto Sans TC", "Noto Sans CJK TC", "Microsoft JhengHei"]
        );
        assert_eq!(standard_families("hi"), &["Nirmala UI"]);
    }
}
