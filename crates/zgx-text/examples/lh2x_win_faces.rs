//! Scratch (not committed): how fontdb and DirectWrite see Segoe UI on this machine.
#[cfg(windows)]
fn main() -> windows::core::Result<()> {
    use windows::Win32::Graphics::DirectWrite::*;
    use windows::core::{BOOL, HSTRING, Interface};
    let fonts = cosmic_text::FontSystem::new();
    println!("== fontdb faces naming Segoe UI");
    for face in fonts.db().faces() {
        if face.families.iter().any(|(f, _)| f.contains("Segoe UI")) {
            println!(
                "{:?} ps={} weight={} style={:?} stretch={:?} source={} index={}",
                face.families,
                face.post_script_name,
                face.weight.0,
                face.style,
                face.stretch,
                match &face.source {
                    cosmic_text::fontdb::Source::File(p) => p.display().to_string(),
                    _ => "mem".into(),
                },
                face.index
            );
        }
    }
    println!(
        "== fontdb sans-serif family: {}",
        fonts.db().family_name(&cosmic_text::fontdb::Family::SansSerif)
    );
    unsafe {
        let factory: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
        let mut collection = None;
        factory.GetSystemFontCollection(&mut collection, false)?;
        let collection = collection.unwrap();
        let path_of = |font: &IDWriteFont| -> windows::core::Result<(String, u32, i32)> {
            let face = font.CreateFontFace()?;
            let mut count = 0u32;
            face.GetFiles(&mut count, None)?;
            let mut files: Vec<Option<IDWriteFontFile>> = vec![None; count as usize];
            face.GetFiles(&mut count, Some(files.as_mut_ptr()))?;
            let file = files[0].clone().unwrap();
            let mut key = std::ptr::null_mut();
            let mut size = 0u32;
            file.GetReferenceKey(&mut key, &mut size)?;
            let local: IDWriteLocalFontFileLoader = file.GetLoader()?.cast()?;
            let len = local.GetFilePathLengthFromKey(key, size)?;
            let mut buf = vec![0u16; len as usize + 1];
            local.GetFilePathFromKey(key, size, &mut buf)?;
            Ok((
                String::from_utf16_lossy(&buf[..len as usize]),
                face.GetIndex(),
                font.GetSimulations().0,
            ))
        };
        for name in [
            "Segoe UI",
            "Segoe UI Variable",
            "Segoe UI Variable Text",
            "Segoe UI Semibold",
            "Segoe UI Black",
            "Segoe UI Light",
            "Segoe UI Semilight",
        ] {
            let mut index = 0u32;
            let mut exists = BOOL(0);
            collection.FindFamilyName(&HSTRING::from(name), &mut index, &mut exists)?;
            println!("== DirectWrite family {name:?}: exists={}", exists.as_bool());
            if !exists.as_bool() {
                continue;
            }
            let family = collection.GetFontFamily(index)?;
            for i in 0..family.GetFontCount() {
                let font = family.GetFont(i)?;
                let names = font.GetFaceNames()?;
                let mut len = 0u32;
                names.GetStringLength(0, &mut len)?;
                let mut buf = vec![0u16; len as usize + 1];
                names.GetString(0, &mut buf)?;
                println!(
                    "  font {i}: {:?} weight={} style={} stretch={} {:?}",
                    String::from_utf16_lossy(&buf[..len as usize]),
                    font.GetWeight().0,
                    font.GetStyle().0,
                    font.GetStretch().0,
                    path_of(&font)?
                );
            }
            for style in [DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STYLE_ITALIC] {
                for w in (100..=950).step_by(50) {
                    let font = family.GetFirstMatchingFont(
                        DWRITE_FONT_WEIGHT(w),
                        DWRITE_FONT_STRETCH_NORMAL,
                        style,
                    )?;
                    println!(
                        "  match weight {w} style {}: weight={} style={} {:?}",
                        style.0,
                        font.GetWeight().0,
                        font.GetStyle().0,
                        path_of(&font)?
                    );
                }
            }
        }
    }
    Ok(())
}
#[cfg(not(windows))]
fn main() {}
