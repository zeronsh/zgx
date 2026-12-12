//! A system family's face at a weight, stretch and style as DirectWrite
//! matches it, which is how Chrome finds it on Windows: Skia's DirectWrite
//! font manager looks the family up in the system's collection
//! (`IDWriteFontCollection::FindFamilyName`, its weight-stretch-style
//! family model) and takes `IDWriteFontFamily::GetFirstMatchingFont`.
//! DirectWrite doesn't match as CSS does. It takes the face nearest the
//! request, weighing a step of stretch over one of style over one of
//! weight, so Segoe UI at weight 500 is its Semibold (600) and at 800 its
//! Black (900), where CSS's matching, fontdb's, gives Regular and Bold:
//! Medium and Extra Bold text was a weight lighter than Chrome's. The face
//! DirectWrite matches is found in fontdb's database by its file and index.
//! A family DirectWrite doesn't have (an app's own fonts, loaded from
//! memory, which Chrome matches as CSS does as web fonts) is fontdb's to
//! match.
use cosmic_text::{FontSystem, fontdb};
use std::path::Path;
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH, DWRITE_FONT_STYLE_ITALIC,
    DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STYLE_OBLIQUE, DWRITE_FONT_WEIGHT, DWriteCreateFactory,
    IDWriteFactory, IDWriteFont, IDWriteLocalFontFileLoader,
};
use windows::core::{BOOL, HSTRING, Interface};

/// Install DirectWrite's face matching on `fonts` (`system_fonts` does).
#[doc(hidden)]
pub fn install_direct_write_faces(fonts: &mut FontSystem) {
    fonts.set_face_match(Some(Box::new(face)));
}

/// The face in `db` DirectWrite matches for `family` at `weight`, `stretch`
/// and `style`; none where the system has no such family or the face isn't
/// in `db`. Asked once a family, weight and style while the database stays
/// as it is (cosmic-text keeps what it gave).
fn face(
    db: &fontdb::Database,
    family: &str,
    weight: fontdb::Weight,
    stretch: fontdb::Stretch,
    style: fontdb::Style,
) -> Option<fontdb::ID> {
    let (path, index) = matching_file(family, weight, stretch, style)?;
    face_in(db, &path, index)
}

/// The file and face index of DirectWrite's match.
fn matching_file(
    family: &str,
    weight: fontdb::Weight,
    stretch: fontdb::Stretch,
    style: fontdb::Style,
) -> Option<(String, u32)> {
    let style = match style {
        fontdb::Style::Normal => DWRITE_FONT_STYLE_NORMAL,
        fontdb::Style::Italic => DWRITE_FONT_STYLE_ITALIC,
        fontdb::Style::Oblique => DWRITE_FONT_STYLE_OBLIQUE,
    };
    // SAFETY: plain COM calls; each interface made is owned, and the
    // buffers passed are as long as the lengths given with them.
    unsafe {
        let factory: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED).ok()?;
        let mut collection = None;
        factory
            .GetSystemFontCollection(&mut collection, false)
            .ok()?;
        let collection = collection?;
        let (mut at, mut exists) = (0, BOOL(0));
        collection
            .FindFamilyName(&HSTRING::from(family), &mut at, &mut exists)
            .ok()?;
        if !exists.as_bool() {
            return None;
        }
        let font = collection
            .GetFontFamily(at)
            .ok()?
            .GetFirstMatchingFont(
                DWRITE_FONT_WEIGHT(i32::from(weight.0)),
                DWRITE_FONT_STRETCH(i32::from(stretch.to_number())),
                style,
            )
            .ok()?;
        file_of(&font)
    }
}

/// `font`'s file, where it is a local one, and its index there.
unsafe fn file_of(font: &IDWriteFont) -> Option<(String, u32)> {
    // SAFETY: as `matching_file`'s.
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

/// The face in `db` read from `path` (as Windows names files: whatever the
/// case) at `index`.
fn face_in(db: &fontdb::Database, path: &str, index: u32) -> Option<fontdb::ID> {
    let same = |other: &Path| {
        other
            .to_str()
            .is_some_and(|other| other.eq_ignore_ascii_case(path))
    };
    db.faces()
        .find(|face| {
            face.index == index
                && match &face.source {
                    fontdb::Source::File(file) | fontdb::Source::SharedFile(file, _) => same(file),
                    fontdb::Source::Binary(_) => false,
                }
        })
        .map(|face| face.id)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Segoe UI's weights as Windows Chrome draws them: DirectWrite's
    /// nearest face, Semibold for 500 and Black for 800, not CSS's.
    #[test]
    fn segoe_ui_takes_directwrite_s_nearest_weight() {
        let mut fonts = crate::font_cache::system_fonts();
        let has = |name: &str| {
            fonts
                .db()
                .faces()
                .any(|face| face.families.iter().any(|(family, _)| family == name))
        };
        if !has("Segoe UI") {
            return;
        }
        let mut weight_at = |weight: u16, style: fontdb::Style| {
            let id = fonts
                .query_face(
                    fontdb::Family::Name("Segoe UI"),
                    fontdb::Weight(weight),
                    style,
                )
                .expect("a Segoe UI face");
            let face = fonts.db().face(id).expect("in the database");
            (face.weight.0, face.style)
        };
        use fontdb::Style::{Italic, Normal};
        let upright: Vec<_> = [100, 300, 400, 500, 600, 700, 800, 900]
            .map(|w| weight_at(w, Normal).0)
            .into();
        assert_eq!(upright, [300, 300, 400, 600, 600, 700, 900, 900]);
        assert_eq!(weight_at(500, Italic), (600, Italic));
        assert_eq!(weight_at(800, Italic), (900, Italic));
        // The system's sans-serif is Segoe UI, as Chrome's `system-ui` is.
        assert_eq!(
            fonts.db().family_name(&fontdb::Family::SansSerif),
            "Segoe UI"
        );
    }

    /// A family DirectWrite doesn't have is fontdb's to match, as CSS does.
    #[test]
    fn a_family_directwrite_lacks_is_matched_as_css_does() {
        let db = fontdb::Database::new();
        assert_eq!(
            face(
                &db,
                "zgx no such family",
                fontdb::Weight(500),
                fontdb::Stretch::Normal,
                fontdb::Style::Normal
            ),
            None
        );
    }
}
