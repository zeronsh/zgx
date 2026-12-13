//! Autohinted faces' glyph styles kept between launches (Linux). zgx hints
//! TrueType faces there with skrifa's autohinter, as Chrome does, and the
//! autohinter first sorts every glyph of a face into a style (its script) by
//! walking the face's whole character map: about half a million
//! instructions a face, the same at every launch. A face's styles are
//! written once, to a file of their own beside the system fonts' cache,
//! named by a key of the face's content (swash's `face_key`, so a face
//! embedded in a binary has one too), and read back at later launches.
use std::{
    io::Read,
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

/// The directory's name, one per format: bump when skrifa's autohinter sorts
/// glyphs differently or `GlyphStyles::to_bytes` writes other bytes.
const DIR: &str = "autohint-styles-v1";

/// What every file starts with, before the key it is for.
const MAGIC: &[u8] = b"zgx autohint styles 1\n";

static STORE: swash::scale::StyleStore = swash::scale::StyleStore { load, save };

/// Keeps autohinted faces' styles in the cache directory from now on.
pub(crate) fn install() {
    swash::scale::set_style_store(&STORE);
}

/// The directory, worked out once a process.
fn dir() -> Option<&'static Path> {
    static DIR_PATH: std::sync::OnceLock<Option<PathBuf>> = std::sync::OnceLock::new();
    DIR_PATH
        .get_or_init(|| Some(crate::font_cache::cache_file()?.parent()?.join(DIR)))
        .as_deref()
}

/// `key` in hex: its file's name.
fn name(key: &[u8; 16]) -> [u8; 32] {
    let mut name = [0; 32];
    for (at, byte) in key.iter().enumerate() {
        name[2 * at] = b"0123456789abcdef"[(byte >> 4) as usize];
        name[2 * at + 1] = b"0123456789abcdef"[(byte & 15) as usize];
    }
    name
}

fn load(key: &[u8; 16], styles: &mut dyn FnMut(&[u8])) {
    if let Some(dir) = dir() {
        load_from(dir, key, styles);
    }
}

fn save(key: &[u8; 16], styles: &[u8]) {
    if let Some(dir) = dir() {
        save_to(dir, key, styles);
    }
}

/// Hands the styles stored in `dir` for `key` to `styles`, if there are
/// any, and marks them in use at most once a day (`prune` sees when a file
/// was last read). At a path made on the stack: a face's styles read back
/// allocate one buffer more than worked out, given back once read.
fn load_from(dir: &Path, key: &[u8; 16], styles: &mut dyn FnMut(&[u8])) {
    use std::os::unix::ffi::OsStrExt;
    let mut path = [0; 1024];
    let dir = dir.as_os_str().as_bytes();
    let Some(at) = path.get_mut(..dir.len() + 33) else {
        return;
    };
    at[..dir.len()].copy_from_slice(dir);
    at[dir.len()] = b'/';
    at[dir.len() + 1..].copy_from_slice(&name(key));
    let path = Path::new(std::ffi::OsStr::from_bytes(at));
    let Ok(mut file) = std::fs::File::options()
        .read(true)
        .write(true)
        .open(path)
        .or_else(|_| std::fs::File::open(path))
    else {
        return;
    };
    let Ok(meta) = file.metadata() else {
        return;
    };
    let mut bytes = Vec::with_capacity(meta.len() as usize);
    if file.read_to_end(&mut bytes).is_err() {
        return;
    }
    let header = MAGIC.len() + key.len();
    if bytes.get(..MAGIC.len()) != Some(MAGIC) || bytes.get(MAGIC.len()..header) != Some(&key[..]) {
        return;
    }
    let now = SystemTime::now();
    if meta
        .modified()
        .is_ok_and(|at| now.duration_since(at).is_ok_and(|age| age > DAY))
    {
        let _ = file.set_modified(now);
    }
    styles(&bytes[header..]);
}

const DAY: Duration = Duration::from_secs(24 * 60 * 60);

/// Stores `styles` in `dir` for `key`, written whole and renamed so that
/// another process never reads half; then removes what has gone unused.
/// Only when a face's styles were worked out: once a face on a machine, on
/// the thread hinting it (a thread of its own would lock glibc's allocator
/// on every allocation from then on).
fn save_to(dir: &Path, key: &[u8; 16], styles: &[u8]) {
    let path = dir.join(std::str::from_utf8(&name(key)).unwrap_or_default());
    let partial = path.with_extension(format!("{}.partial", std::process::id()));
    let written = std::fs::create_dir_all(dir).is_ok()
        && std::fs::write(&partial, [MAGIC, key, styles].concat()).is_ok()
        && std::fs::rename(&partial, &path).is_ok();
    if !written {
        let _ = std::fs::remove_file(&partial);
    }
    prune(dir, SystemTime::now());
}

/// Removes, from `dir` and beside it, what has gone unchanged for
/// `UNUSED`: faces' styles no longer read (a face removed or changed),
/// files a write left half-done, and other formats' directories.
fn prune(dir: &Path, now: SystemTime) {
    let unused = |path: &Path| {
        std::fs::metadata(path)
            .and_then(|meta| meta.modified())
            .is_ok_and(|at| {
                now.duration_since(at)
                    .is_ok_and(|age| age > crate::font_cache::UNUSED)
            })
    };
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        if unused(&entry.path()) {
            let _ = std::fs::remove_file(entry.path());
        }
    }
    let Some(parent) = dir.parent() else {
        return;
    };
    for entry in std::fs::read_dir(parent).into_iter().flatten().flatten() {
        let name = entry.file_name();
        let other = name
            .to_str()
            .is_some_and(|name| name.starts_with("autohint-styles") && name != DIR);
        if other && unused(&entry.path()) {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_directory_is_named_for_its_format() {
        let number = String::from_utf8_lossy(MAGIC)
            .trim()
            .rsplit(' ')
            .next()
            .unwrap()
            .to_string();
        assert_eq!(DIR, format!("autohint-styles-v{number}"));
    }

    fn loaded(dir: &Path, key: &[u8; 16]) -> Option<Vec<u8>> {
        let mut styles = None;
        load_from(dir, key, &mut |bytes| styles = Some(bytes.to_vec()));
        styles
    }

    #[test]
    fn styles_saved_are_read_back_for_their_key_alone() {
        let root = std::env::temp_dir().join(format!("zgx-autohint-store-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let dir = root.join(DIR);
        let (key, other) = ([7; 16], [8; 16]);
        assert_eq!(loaded(&dir, &key), None);
        save_to(&dir, &key, b"styles");
        assert_eq!(loaded(&dir, &key).as_deref(), Some(&b"styles"[..]));
        assert_eq!(loaded(&dir, &other), None);
        // A file under the key that holds another key's styles is refused.
        let file = |key| dir.join(std::str::from_utf8(&name(key)).unwrap());
        std::fs::copy(file(&key), file(&other)).unwrap();
        assert_eq!(loaded(&dir, &other), None);
        let left: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(left.len(), 2, "no half-written file is left: {left:?}");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_key_names_its_file_in_hex() {
        let mut key = [0; 16];
        key[0] = 0xab;
        key[15] = 0x09;
        assert_eq!(&name(&key), b"ab000000000000000000000000000009");
    }

    #[test]
    fn long_unused_styles_and_other_formats_are_removed() {
        let root = std::env::temp_dir().join(format!("zgx-autohint-prune-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let dir = root.join(DIR);
        let old = root.join("autohint-styles-v0");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::create_dir_all(&old).unwrap();
        let long_ago = SystemTime::now() - crate::font_cache::UNUSED - DAY;
        for (name, at) in [
            ("stale", long_ago),
            ("fresh", SystemTime::now()),
            ("x.123.partial", long_ago),
        ] {
            let path = dir.join(name);
            std::fs::write(&path, b"").unwrap();
            std::fs::File::options()
                .write(true)
                .open(&path)
                .unwrap()
                .set_modified(at)
                .unwrap();
        }
        std::fs::File::open(&old)
            .unwrap()
            .set_modified(long_ago)
            .unwrap();
        prune(&dir, SystemTime::now());
        let mut left: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        left.sort();
        assert_eq!(left, ["fresh"]);
        assert!(
            !old.exists(),
            "another format's directory long unused stays"
        );
        assert!(dir.exists());
        let _ = std::fs::remove_dir_all(&root);
    }
}
