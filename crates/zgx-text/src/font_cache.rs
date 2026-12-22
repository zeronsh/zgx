//! The system's fonts without reading every font file at every launch.
//! Loading them opens and parses each installed file (about 370 files, 10 ms
//! and 100 M instructions on macOS), and the first text in each new style
//! read every face's weight axis from its file as well. Both are kept in a
//! cache file, used while every font directory is unchanged (their
//! modification times and sizes, as fontconfig checks its cache): adding,
//! removing or renaming a font changes its directory. The font files
//! themselves (about 370 stats, a fifth of the cache's cost) are checked
//! after launch, off the main thread: one changed in place drops the cache
//! for the next launch. On Linux fontdb takes its directories from
//! fontconfig's configuration: the cache watches the files it read, and keeps
//! the generic families its aliases choose (`fontconfig_families`) and the
//! order a character falls back through them (`SystemFallback`).
use cosmic_text::{
    FontSystem,
    fontdb::{self, Language, Source, Stretch, Style, Weight},
};
use std::{
    path::{Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

/// Bump when fontdb or cosmic-text change what they read from a font file,
/// with `FILE`.
/// 3: macOS's PingFang, outside the font directories, is loaded too.
/// 4: the environment fontdb reads and the generic families it chose.
/// 5: on Linux, the generic families fontconfig's aliases choose.
/// 6: and the families a character falls back through, in its order.
const FORMAT: &[u8] = b"zgx system fonts 7\n";

/// The cache file's name, one per format: apps built on zgx versions that
/// read different formats keep a cache each, where with one file each
/// rewrote what the other wrote and both loaded every font at every launch.
const FILE: &str = "system-fonts-v7";

/// How long another format's cache file (or one left half-written) stays
/// unchanged before it is removed. An app on this format keeps its own file
/// changed (`keep_fresh`); zgx 0.1.7 and earlier wrote `system-fonts` only
/// when it was stale, so theirs may go while still read, and is written
/// again at that app's next launch.
pub(crate) const UNUSED: Duration = Duration::from_secs(30 * 24 * 60 * 60);

#[doc(hidden)]
pub fn system_fonts() -> FontSystem {
    let mut fonts = cached_system_fonts();
    platform_families(&mut fonts);
    // Autohinted faces' glyph styles are kept beside this cache.
    #[cfg(target_os = "linux")]
    crate::autohint_styles::install();
    // The face a character falls back to is Core Text's, as Chrome asks it
    // (`core_text_fallback`).
    #[cfg(target_os = "macos")]
    crate::core_text_fallback::install_core_text_fallback(&mut fonts);
    // On Windows, Chrome's: a family by the character's script
    // (`direct_write_fallback`).
    #[cfg(windows)]
    crate::direct_write_fallback::install_direct_write_fallback(&mut fonts);
    #[cfg(feature = "hyphens")]
    fonts.set_hyphenator(Some(std::sync::Arc::new(hyphenation_points)));
    if DRAWN.get().is_none() {
        let db = fonts.db();
        let drawn = |family| {
            let name = db.family_name(&family);
            db.faces()
                .any(|face| face.families.iter().any(|(each, _)| each == name))
                .then(|| name.to_owned())
        };
        let _ = DRAWN.set([
            drawn(fontdb::Family::SansSerif),
            drawn(fontdb::Family::Serif),
            drawn(fontdb::Family::Monospace),
        ]);
    }
    fonts
}

static DRAWN: std::sync::OnceLock<[Option<String>; 3]> = std::sync::OnceLock::new();

/// The families sans-serif, serif and monospace text is drawn in, each
/// where the system has faces of it (none: faces found by fallback draw
/// it), as the first fonts loaded resolved them; none before. Assistive
/// technology is told them, as the platform's own text names its face.
#[doc(hidden)]
pub fn generic_families() -> &'static [Option<String>; 3] {
    static UNKNOWN: [Option<String>; 3] = [None, None, None];
    DRAWN.get().unwrap_or(&UNKNOWN)
}

/// Where `word` may break with a hyphen, in `locale`'s language (English
/// for one hypher has no patterns for): byte offsets inside it.
#[cfg(feature = "hyphens")]
fn hyphenation_points(word: &str, locale: &str) -> Vec<usize> {
    let code = locale.as_bytes();
    let lang = (code.len() >= 2)
        .then(|| {
            hypher::Lang::from_iso([code[0].to_ascii_lowercase(), code[1].to_ascii_lowercase()])
        })
        .flatten()
        .unwrap_or(hypher::Lang::English);
    let mut at = 0;
    let mut points = Vec::new();
    for syllable in hypher::hyphenate(word, lang) {
        at += syllable.len();
        if at < word.len() {
            points.push(at);
        }
    }
    points
}

/// The system's own faces for the generic families. cosmic-text names
/// Linux's (Open Sans, Noto Sans Mono, DejaVu Serif), which Windows has
/// none of, so sans-serif text took the first face of the fallback list and
/// monospace any fixed-width face. zgx's sans-serif is the interface face
/// (CSS's `system-ui`): on Windows Segoe UI, the face Chrome draws
/// `system-ui` in, its weights matched as DirectWrite matches them
/// (cosmic-text's `nearest_weight`): 500 is its Semibold. Segoe UI Variable
/// (Windows 11's, whose optical size axis zgx sets from the text size) where
/// it is missing. Serif and monospace are the faces Chrome draws them in on
/// Windows (asked of Chrome 157 on windows-latest,
/// `CSS.getPlatformFontsForNode`): Times New Roman and Consolas (its
/// headless shell, without the browser's font settings, takes Courier
/// New). CSS's `sans-serif` there, Arial, is what a named family falls back
/// to first (cosmic-text's `shape_run`).
fn platform_families(fonts: &mut FontSystem) {
    #[cfg(windows)]
    {
        let db = fonts.db_mut();
        let pick = |names: &[&'static str]| {
            names.iter().copied().find(|name| {
                db.faces()
                    .any(|face| face.families.iter().any(|(family, _)| family == name))
            })
        };
        let sans = pick(&["Segoe UI", "Segoe UI Variable"]);
        let mono = pick(&["Consolas"]);
        let serif = pick(&["Times New Roman"]);
        if let Some(sans) = sans {
            db.set_sans_serif_family(sans);
        }
        if let Some(mono) = mono {
            db.set_monospace_family(mono);
        }
        if let Some(serif) = serif {
            db.set_serif_family(serif);
        }
    }
    // Nor does macOS have Noto Sans Mono. With no face of its own,
    // monospaced text searched every fixed-width face for each word it
    // shaped anew (a terminal's every line), to settle on Menlo for Latin
    // text. Menlo, on every Mac, is now the family's face; characters it
    // lacks fall back to other faces as on Windows and Linux. Nor DejaVu
    // Serif: serif text fell back to the interface's sans face, where
    // Chrome on macOS draws `serif` in Times (its default serif font).
    #[cfg(target_os = "macos")]
    {
        let db = fonts.db_mut();
        let installed = |name: &str| {
            db.faces()
                .any(|face| face.families.iter().any(|(family, _)| family == name))
        };
        let (mono, serif) = (installed("Menlo"), installed("Times"));
        if mono {
            db.set_monospace_family("Menlo");
        }
        if serif {
            db.set_serif_family("Times");
        }
    }
    // cosmic-text's monospace is Noto Sans Mono, which few Linux systems
    // install: monospaced text then took any fixed-width face, and on one
    // with DejaVu that was DejaVu Sans Mono Oblique, slanting every code
    // block. A family with an upright face is taken instead, a common one
    // first.
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let db = fonts.db_mut();
        let upright = |name: &str| {
            db.faces().any(|face| {
                face.style == Style::Normal
                    && face.families.iter().any(|(family, _)| family == name)
            })
        };
        if !upright(db.family_name(&fontdb::Family::Monospace)) {
            let common = [
                "DejaVu Sans Mono",
                "Liberation Mono",
                "Ubuntu Mono",
                "Cascadia Mono",
                "Source Code Pro",
                "Hack",
                "Fira Mono",
                "Noto Mono",
            ];
            let mono = common
                .into_iter()
                .find(|name| upright(name))
                .map(str::to_owned)
                .or_else(|| {
                    db.faces()
                        .find(|face| face.monospaced && face.style == Style::Normal)
                        .and_then(|face| face.families.first())
                        .map(|(family, _)| family.clone())
                });
            if let Some(mono) = mono {
                db.set_monospace_family(mono);
            }
        }
    }
    // The desktop's interface face, as GTK and Qt apps take it, where the
    // host learned one; cosmic-text's Open Sans is seldom installed, and
    // its stand-in rarely the desktop's.
    #[cfg(not(windows))]
    if let Some(family) = DESKTOP_SANS.lock().unwrap().clone() {
        let db = fonts.db_mut();
        if db
            .faces()
            .any(|face| face.families.iter().any(|(name, _)| *name == family))
        {
            db.set_sans_serif_family(family);
        }
    }
}

#[cfg(not(windows))]
static DESKTOP_SANS: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

/// The desktop's interface face (Linux: GNOME's `font-name`, KDE's `font`),
/// for the generic sans-serif family (CSS's `sans-serif` and `system-ui`),
/// as GTK and Qt apps use it; a family the system lacks is passed over.
/// Fonts loaded from then on take it: the host sets it before its first
/// window. Elsewhere the platform's own face stands.
pub fn set_desktop_sans_serif(family: Option<String>) {
    #[cfg(not(windows))]
    {
        *DESKTOP_SANS.lock().unwrap() = family;
    }
    #[cfg(windows)]
    let _ = family;
}

fn cached_system_fonts() -> FontSystem {
    let Some(cache) = cache_file() else {
        return FontSystem::new();
    };
    if let Some((fonts, files)) = std::fs::read(&cache)
        .ok()
        .and_then(|bytes| decode(&bytes, &environment()))
    {
        check_later(cache, files);
        return fonts;
    }
    let mut fonts = FontSystem::new();
    #[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
    let fallback = common_list(fontconfig_families(&mut fonts));
    #[cfg(not(all(unix, not(any(target_os = "macos", target_os = "android")))))]
    let fallback = Vec::new();
    let bytes = encode(&mut fonts, &environment(), &fallback);
    let fonts = falling_back(fonts, fallback.iter().map(String::as_str));
    if let Some(bytes) = bytes {
        // Written whole and renamed, so another process never reads half.
        let partial = cache.with_extension(format!("{}.partial", std::process::id()));
        let written = cache
            .parent()
            .is_some_and(|dir| std::fs::create_dir_all(dir).is_ok())
            && std::fs::write(&partial, bytes).is_ok()
            && std::fs::rename(&partial, &cache).is_ok();
        if !written {
            let _ = std::fs::remove_file(&partial);
        }
    }
    fonts
}

/// Font files with the modification time and size each had when cached.
type Stamps = Vec<(PathBuf, (u64, u64))>;

/// Once the app has started, whether a font file changed in place since the
/// cache was written: if one did, the next launch loads the fonts again.
/// Then the cache is marked in use, and other formats' caches long unused
/// are removed.
fn check_later(cache: PathBuf, files: Stamps) {
    // No thread of its own: a process that ever had a second thread locks
    // its allocator on every allocation (glibc), and the check waits for the
    // app to have started (`check_pending`) instead.
    if let Ok(mut pending) = PENDING.lock() {
        *pending = Some((cache, files));
    }
}

/// The cache read at launch and its files' stamps, until `check_pending`.
static PENDING: std::sync::Mutex<Option<(PathBuf, Stamps)>> = std::sync::Mutex::new(None);

/// Checks the cache read at launch, once, as the app has started: on a
/// renderer's first trim (its host gone idle, no wake of its own) or after
/// its first frames (`LAUNCH_FRAMES`) for an app that never goes idle.
#[doc(hidden)]
pub fn check_pending() {
    let Some((cache, files)) = PENDING.lock().ok().and_then(|mut pending| pending.take()) else {
        return;
    };
    check(&cache, &files);
}

/// Whether a font file changed in place since `cache` was written: if one
/// did, it goes (the next launch loads the fonts again), else it is marked
/// in use; then other formats' caches long unused are removed.
fn check(cache: &Path, files: &[(PathBuf, (u64, u64))]) {
    if stale(files) {
        let _ = std::fs::remove_file(cache);
    } else {
        keep_fresh(cache, SystemTime::now());
    }
    if let Some(dir) = cache.parent() {
        prune(dir, SystemTime::now());
    }
}

/// Marks a cache read as in use, at most once a day: reading it changes
/// nothing `prune` sees.
fn keep_fresh(cache: &Path, now: SystemTime) {
    let Ok(file) = std::fs::File::options().write(true).open(cache) else {
        return;
    };
    let day = Duration::from_secs(24 * 60 * 60);
    let old = file
        .metadata()
        .and_then(|meta| meta.modified())
        .is_ok_and(|at| now.duration_since(at).is_ok_and(|age| age > day));
    if old {
        let _ = file.set_modified(now);
    }
}

/// Removes the system font caches in `dir` other than this format's that
/// have gone unchanged for `UNUSED`: older and newer formats' and files a
/// write left half-done.
fn prune(dir: &Path, now: SystemTime) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        if name == FILE || !name.starts_with("system-fonts") {
            continue;
        }
        let unused = entry
            .metadata()
            .and_then(|meta| meta.modified())
            .is_ok_and(|at| now.duration_since(at).is_ok_and(|age| age > UNUSED));
        if unused {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

/// Whether any of `files` is no longer as stamped.
fn stale(files: &[(PathBuf, (u64, u64))]) -> bool {
    files.iter().any(|(path, at)| stamp(path) != *at)
}

pub(crate) fn cache_file() -> Option<PathBuf> {
    if cfg!(target_os = "macos") {
        Some(
            PathBuf::from(std::env::var_os("HOME")?)
                .join("Library/Caches/zgx")
                .join(FILE),
        )
    } else if cfg!(windows) {
        Some(
            PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
                .join("zgx")
                .join(FILE),
        )
    } else if cfg!(target_os = "android") {
        None
    } else {
        // XDG's cache directory, `~/.cache` by default.
        let base = match std::env::var_os("XDG_CACHE_HOME").filter(|dir| !dir.is_empty()) {
            Some(dir) => PathBuf::from(dir),
            None => PathBuf::from(std::env::var_os("HOME")?).join(".cache"),
        };
        Some(base.join("zgx").join(FILE))
    }
}

/// The directories fontdb 0.23's `load_system_fonts` reads, and directories
/// whose contents decide that list without being read for fonts.
fn font_roots() -> (Vec<PathBuf>, Vec<PathBuf>) {
    let (mut roots, mut parents) = (Vec::new(), Vec::new());
    if cfg!(target_os = "macos") {
        roots.extend(["/Library/Fonts", "/System/Library/Fonts"].map(PathBuf::from));
        let assets = Path::new("/System/Library/AssetsV2");
        if let Ok(entries) = std::fs::read_dir(assets) {
            let mut fonts: Vec<_> = entries
                .flatten()
                .filter(|e| {
                    e.file_name()
                        .to_string_lossy()
                        .starts_with("com_apple_MobileAsset_Font")
                })
                .map(|e| e.path())
                .collect();
            fonts.sort();
            roots.extend(fonts);
        }
        parents.push(assets.to_owned());
        roots.push("/Network/Library/Fonts".into());
        if let Some(home) = std::env::var_os("HOME") {
            roots.push(Path::new(&home).join("Library/Fonts"));
        }
    } else if cfg!(windows) {
        let system = std::env::var_os("SYSTEMROOT").map_or("C:\\Windows".into(), PathBuf::from);
        roots.push(system.join("Fonts"));
        if let Some(home) = std::env::var_os("USERPROFILE") {
            let home = Path::new(&home);
            roots.push(home.join("AppData\\Local\\Microsoft\\Windows\\Fonts"));
            roots.push(home.join("AppData\\Roaming\\Microsoft\\Windows\\Fonts"));
        }
    }
    #[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
    {
        let var = |name| std::env::var(name).ok();
        fontconfig_roots(
            var("FONTCONFIG_FILE"),
            var("XDG_CONFIG_HOME"),
            var("HOME"),
            &mut roots,
            &mut parents,
        );
    }
    (roots, parents)
}

/// fontdb 0.23's `load_fontconfig`, as far as what it reads: the directories
/// fontconfig's configuration names (or its fallback ones, where it names
/// none), and as parents every configuration file read, the directories
/// holding them (a file added to `conf.d`) and the files it would have read
/// had they existed.
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
fn fontconfig_roots(
    fontconfig_file: Option<String>,
    xdg_config_home: Option<String>,
    home: Option<String>,
    roots: &mut Vec<PathBuf>,
    parents: &mut Vec<PathBuf>,
) {
    let config = fontconfig_config(fontconfig_file, xdg_config_home, home.as_deref(), parents);
    for file in &config.config_files {
        parents.push(file.clone());
        if let Some(dir) = file.parent() {
            parents.push(dir.to_owned());
        }
    }
    for dir in &config.dirs {
        match dir.path.strip_prefix("~") {
            Ok(rest) => {
                if let Some(home) = &home {
                    roots.push(Path::new(home).join(rest));
                }
            }
            Err(_) => roots.push(dir.path.clone()),
        }
    }
    if config.dirs.is_empty() {
        roots.extend(["/usr/share/fonts/", "/usr/local/share/fonts/"].map(PathBuf::from));
        if let Some(home) = &home {
            roots.push(Path::new(home).join(".fonts"));
            roots.push(Path::new(home).join(".local/share/fonts"));
        }
    }
}

/// fontconfig's configuration, read as fontdb 0.23's `load_fontconfig` reads
/// it, with as `parents` the files it would read had they existed.
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
fn fontconfig_config(
    fontconfig_file: Option<String>,
    xdg_config_home: Option<String>,
    home: Option<&str>,
    parents: &mut Vec<PathBuf>,
) -> fontconfig_parser::FontConfig {
    let mut config = fontconfig_parser::FontConfig::default();
    if let Some(file) = fontconfig_file {
        parents.push(PathBuf::from(&file));
        let _ = config.merge_config(Path::new(&file));
    } else {
        let user = match xdg_config_home {
            Some(dir) => Some(PathBuf::from(dir)),
            None => home.map(|home| Path::new(home).join(".config")),
        };
        let read_global = match user {
            Some(dir) => {
                let file = dir.join("fontconfig/fonts.conf");
                parents.push(file.clone());
                config.merge_config(&file).is_err()
            }
            None => true,
        };
        if read_global {
            parents.push("/etc/fonts/local.conf".into());
            let _ = config.merge_config(Path::new("/etc/fonts/local.conf"));
        }
        parents.push("/etc/fonts/fonts.conf".into());
        let _ = config.merge_config(Path::new("/etc/fonts/fonts.conf"));
    }
    config
}

/// The generic families as fontconfig resolves them, as Chrome takes them on
/// Linux (CSS's `sans-serif` and `system-ui`, `serif`, `monospace`): the
/// first installed of those its aliases name. cosmic-text's own (Open Sans,
/// Noto Sans Mono) are seldom installed, and fontdb takes an alias's first
/// family installed or not: text in a family missing took, weight by weight,
/// whatever face matched (DejaVu Sans's 400, Nimbus Sans's 700, Nimbus Mono
/// PS's 100, where Chrome draws DejaVu Sans throughout).
/// Returns the installed families a character falls back through, in
/// fontconfig's order for sans-serif (`fallback_families`).
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
fn fontconfig_families(fonts: &mut FontSystem) -> Vec<String> {
    let var = |name| std::env::var(name).ok();
    let home = var("HOME");
    let config = fontconfig_config(
        var("FONTCONFIG_FILE"),
        var("XDG_CONFIG_HOME"),
        home.as_deref(),
        &mut Vec::new(),
    );
    alias_families(&config.aliases, fonts.db_mut());
    fallback_families(&config.aliases, fonts.db())
}

/// The installed families fontconfig's aliases name for sans-serif, in its
/// order, named as their faces name them. Chrome on Linux falls back from a
/// run's fonts to the first face fontconfig sorts for the character
/// (`gfx::GetFallbackFontForChar`: a pattern of the character alone, which
/// fontconfig makes sans-serif), so Thai took Loma, kana WenQuanYi Zen Hei
/// and Devanagari FreeSans where zgx's lists named Noto faces it lacked.
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
fn fallback_families(aliases: &[fontconfig_parser::Alias], db: &fontdb::Database) -> Vec<String> {
    let mut families = Vec::new();
    for name in fontconfig_order(aliases, &["sans-serif", "sans serif", "sans"]) {
        let named = db
            .faces()
            .flat_map(|face| face.families.iter().map(|(family, _)| family))
            .find(|family| family.eq_ignore_ascii_case(name));
        if let Some(named) = named
            && !families.contains(named)
        {
            families.push(named.clone());
        }
    }
    families
}

/// Each generic family set to the installed family Chrome on Linux draws it
/// in. Sans-serif is fontconfig's, as `system-ui` is (and zgx's DOM writes
/// sans-serif as `system-ui`). Serif and monospace are Chrome's own
/// preferences, Times New Roman and Courier New, as fontconfig resolves
/// those names (its metric aliases: Liberation Serif or Tinos, Liberation
/// Mono or Cousine), not fontconfig's serif and monospace (DejaVu Serif,
/// DejaVu Sans Mono). With none of a preference's installed, fontconfig's
/// order for the generic.
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
fn alias_families(aliases: &[fontconfig_parser::Alias], db: &mut fontdb::Database) {
    for (generic, chrome, names) in [
        (
            fontdb::Family::SansSerif,
            None,
            &["sans-serif", "sans serif", "sans"][..],
        ),
        (fontdb::Family::Serif, Some("Times New Roman"), &["serif"]),
        (
            fontdb::Family::Monospace,
            Some("Courier New"),
            &["monospace", "mono"],
        ),
    ] {
        let upright = matches!(generic, fontdb::Family::Monospace);
        let installed = |name: &str| {
            db.faces().any(|face| {
                (!upright || face.style == Style::Normal)
                    && face
                        .families
                        .iter()
                        .any(|(family, _)| family.eq_ignore_ascii_case(name))
            })
        };
        let preferred = chrome
            .into_iter()
            .flat_map(|name| std::iter::once(name).chain(fontconfig_order(aliases, &[name])));
        let chosen = preferred
            .chain(fontconfig_order(aliases, names))
            .find(|name| installed(name))
            .map(str::to_owned);
        if let Some(family) = chosen {
            // As the face names it: fontdb compares family names exactly.
            let named = db
                .faces()
                .flat_map(|face| face.families.iter().map(|(name, _)| name))
                .find(|name| name.eq_ignore_ascii_case(&family))
                .cloned()
                .unwrap_or(family);
            match generic {
                fontdb::Family::SansSerif => db.set_sans_serif_family(named),
                fontdb::Family::Serif => db.set_serif_family(named),
                _ => db.set_monospace_family(named),
            }
        }
    }
}

/// The families fontconfig tries for a generic one (any of `names`), in its
/// order. It applies its aliases in the order read, each to the list as the
/// ones before left it: an alias's `<prefer>` goes just before the family it
/// names, its `<accept>` just after, its `<default>` at the end. So a family
/// an alias added is expanded by a later alias of it (Helvetica's Nimbus
/// Sans, after sans-serif's Helvetica).
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
fn fontconfig_order<'a>(
    aliases: &'a [fontconfig_parser::Alias],
    names: &[&'a str],
) -> Vec<&'a str> {
    let generic = |family: &str| names.iter().any(|name| family.eq_ignore_ascii_case(name));
    let mut list: Vec<&str> = vec![names[0]];
    for alias in aliases {
        let named = |family: &&str| match generic(&alias.alias) {
            true => generic(family),
            false => family.eq_ignore_ascii_case(&alias.alias),
        };
        let Some(at) = list.iter().position(named) else {
            continue;
        };
        let after = at + 1 + alias.prefer.len();
        list.splice(at..at, alias.prefer.iter().map(String::as_str));
        list.splice(after..after, alias.accept.iter().map(String::as_str));
        list.extend(alias.default.iter().map(String::as_str));
    }
    let mut order: Vec<&str> = Vec::new();
    for family in list {
        if !generic(family) && !order.iter().any(|seen| seen.eq_ignore_ascii_case(family)) {
            order.push(family);
        }
    }
    order
}

/// The common fallback list of a system falling back through `families`
/// (fontconfig's order, `fallback_families`): them, then cosmic-text's
/// common families not among them; none without families. Made as the
/// cache is written, which keeps it whole for a launch to read.
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
fn common_list(families: Vec<String>) -> Vec<String> {
    use cosmic_text::Fallback;
    let mut list = families;
    if list.is_empty() {
        return list;
    }
    for family in cosmic_text::PlatformFallback.common_fallback() {
        if !list.iter().any(|kept| kept == family) {
            list.push((*family).to_owned());
        }
    }
    list
}

/// A character's fallback through the system's common list (`common_list`,
/// kept by `system_list`); per script, cosmic-text's lists as they are (Han's
/// by language). Of no size: a system made with it allocates nothing more.
struct SystemFallback;

/// As `SystemFallback`, through another list (kept by `interned_list`), as
/// a test's system falls back.
struct ListFallback(&'static [&'static str]);

macro_rules! common_fallback {
    ($fallback:ty, $common:expr) => {
        impl cosmic_text::Fallback for $fallback {
            fn common_fallback(&self) -> &[&'static str] {
                let common: fn(&Self) -> &'static [&'static str] = $common;
                common(self)
            }
            fn forbidden_fallback(&self) -> &[&'static str] {
                cosmic_text::PlatformFallback.forbidden_fallback()
            }
            fn script_fallback(
                &self,
                script: unicode_script::Script,
                locale: &str,
            ) -> &[&'static str] {
                cosmic_text::PlatformFallback.script_fallback(script, locale)
            }
            /// Family before weight, as fontconfig sorts: WenQuanYi Zen Hei
            /// (its one face medium) draws a regular CJK character ahead of
            /// Droid Sans Fallback's regular face, as in Chrome.
            fn common_at_any_weight(&self) -> bool {
                true
            }
        }
    };
}
common_fallback!(SystemFallback, |_| system_list().unwrap_or_default());
common_fallback!(ListFallback, |fallback| fallback.0);

/// `fonts` falling back through common list `families` (`common_list`)
/// where there is one: a system made again with it. A cache read makes its
/// system with it once (`with_fallback`).
fn falling_back<'a>(
    mut fonts: FontSystem,
    families: impl Iterator<Item = &'a str> + Clone,
) -> FontSystem {
    if families.clone().next().is_none() {
        return fonts;
    }
    let locale = fonts.locale().to_owned();
    let db = std::mem::take(fonts.db_mut());
    match keep_system_list(families.clone()) {
        true => FontSystem::new_with_locale_and_db_and_fallback(locale, db, SystemFallback),
        false => {
            let fallback = ListFallback(interned_list(families));
            FontSystem::new_with_locale_and_db_and_fallback(locale, db, fallback)
        }
    }
}

/// A font system of `db`, falling back through common list `families`
/// (`common_list`) where there is one, made once.
fn with_fallback<'a>(
    db: fontdb::Database,
    families: impl Iterator<Item = &'a str> + Clone,
) -> FontSystem {
    if families.clone().next().is_none() {
        return FontSystem::new_with_db(db);
    }
    match keep_system_list(families.clone()) {
        true => FontSystem::new_with_db_and_fallback(db, SystemFallback),
        false => FontSystem::new_with_db_and_fallback(db, ListFallback(interned_list(families))),
    }
}

/// The most names, and bytes of them, the system's list keeps in static
/// storage (`keep_system_list`): fontconfig's sans-serif order and
/// cosmic-text's names come to about 20 and 300.
const LIST_NAMES: usize = 48;
const LIST_BYTES: usize = 1024;

/// The system's common list, as `keep_system_list` keeps it: its names'
/// bytes, the names in them and how many, written in place once
/// (`KEEP`): no list built and moved into a `OnceLock`, a kilobyte copied
/// at setup.
struct KeptList {
    bytes: std::cell::UnsafeCell<[u8; LIST_BYTES]>,
    names: std::cell::UnsafeCell<[&'static str; LIST_NAMES]>,
    /// How many names, none where the list didn't fit.
    len: std::cell::UnsafeCell<Option<usize>>,
}
// SAFETY: written only inside `KEEP.call_once`, read only after it.
unsafe impl Sync for KeptList {}
static KEPT_LIST: KeptList = KeptList {
    bytes: std::cell::UnsafeCell::new([0; LIST_BYTES]),
    names: std::cell::UnsafeCell::new([""; LIST_NAMES]),
    len: std::cell::UnsafeCell::new(None),
};
static KEEP: std::sync::Once = std::sync::Once::new();

/// Whether the system's common list (`system_list`) is `families`, kept
/// for the process the first time one is asked for, where it fits: in
/// static storage, as the fallback lists name families as `&'static str`.
/// No allocation: setup's moved glibc's heap enough to slow the later
/// allocations of small scenes.
fn keep_system_list<'a>(families: impl Iterator<Item = &'a str> + Clone) -> bool {
    KEEP.call_once(|| {
        let mut ends = [0_u16; LIST_NAMES];
        let mut count = 0;
        {
            // SAFETY: inside `KEEP.call_once`, nothing else reads it yet.
            let bytes = unsafe { &mut *KEPT_LIST.bytes.get() };
            let mut end = 0;
            for family in families.clone() {
                let name = family.as_bytes();
                if count == LIST_NAMES || end + name.len() > LIST_BYTES {
                    return;
                }
                bytes[end..end + name.len()].copy_from_slice(name);
                end += name.len();
                ends[count] = end as u16;
                count += 1;
            }
        }
        // SAFETY: as above; the bytes are written, and never again.
        let (bytes, names) = unsafe { (&*KEPT_LIST.bytes.get(), &mut *KEPT_LIST.names.get()) };
        let mut start = 0;
        for (name, &end) in names.iter_mut().zip(&ends[..count]) {
            // SAFETY: whole names were copied, each a `str`'s bytes.
            *name = unsafe { std::str::from_utf8_unchecked(&bytes[start..end as usize]) };
            start = end as usize;
        }
        // SAFETY: as above.
        unsafe { *KEPT_LIST.len.get() = Some(count) };
    });
    system_list().is_some_and(|names| names.iter().copied().eq(families))
}

/// The system's common list, once kept (`keep_system_list`).
fn system_list() -> Option<&'static [&'static str]> {
    if !KEEP.is_completed() {
        return None;
    }
    // SAFETY: written inside `KEEP.call_once`, which has returned.
    let (names, len) = unsafe { (&*KEPT_LIST.names.get(), *KEPT_LIST.len.get()) };
    len.map(|len| &names[..len])
}

/// `families` kept for the process, as a list other than the system's is
/// (`ListFallback`): each list once, however many font systems are made,
/// its names in one block.
fn interned_list<'a>(families: impl Iterator<Item = &'a str> + Clone) -> &'static [&'static str] {
    static LISTS: std::sync::Mutex<Vec<&'static [&'static str]>> =
        std::sync::Mutex::new(Vec::new());
    let mut lists = LISTS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(kept) = lists
        .iter()
        .find(|kept| kept.iter().copied().eq(families.clone()))
    {
        return kept;
    }
    let block: &'static str = Box::leak(families.clone().collect::<String>().into_boxed_str());
    let mut list = Vec::new();
    let mut at = 0;
    for family in families {
        list.push(&block[at..at + family.len()]);
        at += family.len();
    }
    let list: &'static [&'static str] = Box::leak(list.into_boxed_slice());
    lists.push(list);
    list
}

/// Every path whose change could change the loaded faces: the font
/// directories and each directory below them, then each font file.
fn watched(fonts: &FontSystem) -> Option<(Vec<PathBuf>, Vec<PathBuf>)> {
    let (roots, mut paths) = font_roots();
    let mut seen = std::collections::HashSet::new();
    let mut pending = roots;
    while let Some(dir) = pending.pop() {
        if let Ok(entries) = std::fs::read_dir(&dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                // As fontdb, through symbolic links, each directory once.
                if path.is_dir() && std::fs::canonicalize(&path).is_ok_and(|c| seen.insert(c)) {
                    pending.push(path);
                }
            }
        }
        paths.push(dir);
    }
    let mut files = Vec::new();
    for face in fonts.db().faces() {
        let Source::File(path) = &face.source else {
            return None;
        };
        files.push(path.clone());
    }
    for list in [&mut paths, &mut files] {
        list.sort();
        list.dedup();
    }
    Some((paths, files))
}

/// A path's modification time and size, or zeros where it does not exist.
fn stamp(path: &Path) -> (u64, u64) {
    std::fs::metadata(path).map_or((0, 0), |meta| {
        let modified = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok());
        (modified.map_or(1, |d| d.as_nanos() as u64), meta.len())
    })
}

fn encode(fonts: &mut FontSystem, env: &Environment, fallback: &[String]) -> Option<Vec<u8>> {
    let (dirs, files) = watched(fonts)?;
    let mut out = Writer(FORMAT.to_vec());
    for value in env {
        out.option_str(value.as_deref());
    }
    for paths in [&dirs, &files] {
        out.u32(paths.len() as u32);
        for path in paths {
            out.str(path.to_str()?);
            let (modified, len) = stamp(path);
            out.u64(modified);
            out.u64(len);
        }
    }
    let ids: Vec<_> = fonts.db().faces().map(|face| face.id).collect();
    out.u32(ids.len() as u32);
    for id in ids {
        let axis = fonts.weight_axis(id);
        let face = fonts.db().face(id)?;
        let Source::File(path) = &face.source else {
            return None;
        };
        out.str(path.to_str()?);
        out.u32(face.index);
        out.u32(face.families.len() as u32);
        for (name, language) in &face.families {
            out.str(name);
            out.0
                .push(u8::from(*language == Language::English_UnitedStates));
        }
        out.str(&face.post_script_name);
        out.0.push(face.style as u8);
        out.u16(face.weight.0);
        out.u16(face.stretch.to_number());
        out.0.push(u8::from(face.monospaced));
        match axis {
            Some((min, max)) => {
                out.0.push(1);
                out.u32(min.to_bits());
                out.u32(max.to_bits());
            }
            None => out.0.push(0),
        }
    }
    let db = fonts.db();
    for family in GENERIC {
        out.str(db.family_name(&family));
    }
    out.u32(fallback.len() as u32);
    for family in fallback {
        out.str(family);
    }
    Some(out.0)
}

/// What fontdb reads from the environment as it finds the system's fonts
/// (on Linux, where fontconfig's configuration lives): a cache written
/// under other values isn't used.
type Environment = [Option<String>; 3];
fn environment() -> Environment {
    ["HOME", "XDG_CONFIG_HOME", "FONTCONFIG_FILE"].map(|name| std::env::var(name).ok())
}

/// The generic families, in the order the cache keeps their faces' names.
const GENERIC: [fontdb::Family<'static>; 5] = [
    fontdb::Family::Serif,
    fontdb::Family::SansSerif,
    fontdb::Family::Cursive,
    fontdb::Family::Fantasy,
    fontdb::Family::Monospace,
];

/// The cached fonts, if every font directory is as it was, with the font
/// files' stamps to check later (`check_later`).
fn decode(bytes: &[u8], env: &Environment) -> Option<(FontSystem, Stamps)> {
    let mut input = Reader(bytes.strip_prefix(FORMAT)?);
    for value in env {
        if input.option_str()? != value.as_deref() {
            return None;
        }
    }
    for _ in 0..input.u32()? {
        let path = input.str()?;
        if stamp(Path::new(path)) != (input.u64()?, input.u64()?) {
            return None;
        }
    }
    let files = (0..input.u32()?)
        .map(|_| Some((PathBuf::from(input.str()?), (input.u64()?, input.u64()?))))
        .collect::<Option<Vec<_>>>()?;
    let mut db = fontdb::Database::new();
    let mut axes = Vec::new();
    for _ in 0..input.u32()? {
        let source = Source::File(input.str()?.into());
        let index = input.u32()?;
        let families = (0..input.u32()?)
            .map(|_| {
                let name = input.str()?.to_owned();
                // Only whether a name is the US English one is kept: fontdb
                // lists it first and nothing here reads the others' languages.
                let english = input.u8()? == 1;
                Some((
                    name,
                    if english {
                        Language::English_UnitedStates
                    } else {
                        Language::Unknown
                    },
                ))
            })
            .collect::<Option<Vec<_>>>()?;
        let post_script_name = input.str()?.to_owned();
        let style = [Style::Normal, Style::Italic, Style::Oblique]
            .get(input.u8()? as usize)
            .copied()?;
        let weight = Weight(input.u16()?);
        let stretch = stretch(input.u16()?)?;
        let monospaced = input.u8()? == 1;
        let axis = match input.u8()? {
            1 => Some((f32::from_bits(input.u32()?), f32::from_bits(input.u32()?))),
            _ => None,
        };
        let id = db.push_face_info(fontdb::FaceInfo {
            id: fontdb::ID::dummy(),
            source,
            index,
            families,
            post_script_name,
            style,
            weight,
            stretch,
            monospaced,
        });
        axes.push((id, axis));
    }
    // As the load that wrote it chose them (on Linux, fontconfig's aliases).
    let generic: Vec<&str> = GENERIC.iter().map(|_| input.str()).collect::<Option<_>>()?;
    // Read where they are, by `Names`: no list made of them.
    let left = input.u32()?;
    let fallback = Names {
        input: Reader(input.0),
        left,
    };
    // Checked once here, as UTF-8: `Names` reads them again unchecked, as
    // often as it is walked. All in one check where each is shorter than 128
    // bytes: their lengths' bytes are then ASCII, so the names between are
    // whole characters if the whole is.
    let names = input.0;
    let mut long = false;
    for _ in 0..left {
        let len = input.u32()?;
        long |= len >= 128;
        input.take(len as usize)?;
    }
    let names = Reader(&names[..names.len() - input.0.len()]);
    match long {
        false => std::str::from_utf8(names.0).map(drop).ok()?,
        true => {
            let mut names = names;
            for _ in 0..left {
                names.str()?;
            }
        }
    }
    if !input.0.is_empty() {
        return None;
    }
    // Set once cosmic-text has set its own (`new_with_db`), which replaced
    // them: every launch from the cache had Open Sans for sans-serif.
    let mut fonts = with_fallback(db, fallback);
    let db = fonts.db_mut();
    db.set_serif_family(generic[0]);
    db.set_sans_serif_family(generic[1]);
    db.set_cursive_family(generic[2]);
    db.set_fantasy_family(generic[3]);
    db.set_monospace_family(generic[4]);
    for (id, axis) in axes {
        fonts.set_weight_axis(id, axis);
    }
    Some((fonts, files))
}

fn stretch(number: u16) -> Option<Stretch> {
    use Stretch::*;
    [
        UltraCondensed,
        ExtraCondensed,
        Condensed,
        SemiCondensed,
        Normal,
        SemiExpanded,
        Expanded,
        ExtraExpanded,
        UltraExpanded,
    ]
    .get(usize::from(number).checked_sub(1)?)
    .copied()
}

struct Writer(Vec<u8>);
impl Writer {
    fn u16(&mut self, v: u16) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn u32(&mut self, v: u32) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn u64(&mut self, v: u64) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn str(&mut self, s: &str) {
        self.u32(s.len() as u32);
        self.0.extend_from_slice(s.as_bytes());
    }
    fn option_str(&mut self, s: Option<&str>) {
        match s {
            Some(s) => {
                self.0.push(1);
                self.str(s);
            }
            None => self.0.push(0),
        }
    }
}

#[derive(Clone, Copy)]
struct Reader<'a>(&'a [u8]);

/// The `left` names `input` reads next, as `Reader::str` reads them, but
/// unchecked: made only of names `decode` has read with it already.
#[derive(Clone)]
struct Names<'a> {
    input: Reader<'a>,
    left: u32,
}
impl<'a> Iterator for Names<'a> {
    type Item = &'a str;
    fn next(&mut self) -> Option<&'a str> {
        self.left = self.left.checked_sub(1)?;
        let len = self.input.u32()? as usize;
        let bytes = self.input.take(len)?;
        // SAFETY: `decode` checked these names are UTF-8 before making
        // this, together or each alone.
        Some(unsafe { std::str::from_utf8_unchecked(bytes) })
    }
}
impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (head, rest) = self.0.split_at_checked(n)?;
        self.0 = rest;
        Some(head)
    }
    fn u8(&mut self) -> Option<u8> {
        Some(self.take(1)?[0])
    }
    fn u16(&mut self) -> Option<u16> {
        Some(u16::from_le_bytes(self.take(2)?.try_into().ok()?))
    }
    fn u32(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }
    fn u64(&mut self) -> Option<u64> {
        Some(u64::from_le_bytes(self.take(8)?.try_into().ok()?))
    }
    fn str(&mut self) -> Option<&'a str> {
        let len = self.u32()? as usize;
        std::str::from_utf8(self.take(len)?).ok()
    }
    fn option_str(&mut self) -> Option<Option<&'a str>> {
        match self.u8()? {
            0 => Some(None),
            1 => Some(Some(self.str()?)),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// With no font installed, text shapes to nothing, plain or not, rather
    /// than panicking (which left a window drawing nothing at all).
    #[test]
    fn text_shapes_to_nothing_with_no_font_installed() {
        use cosmic_text::{Attrs, Buffer, Metrics, Shaping};
        let mut fonts = FontSystem::new_with_locale_and_db("en-US".into(), fontdb::Database::new());
        for shaping in [Shaping::Basic, Shaping::Advanced] {
            let mut buffer = Buffer::new_empty(Metrics::new(14., 20.));
            buffer.set_text("Hello, wörld\nمرحبا", &Attrs::new(), shaping, None);
            buffer.shape_until_scroll(&mut fonts, false);
            let runs: Vec<_> = buffer.layout_runs().collect();
            assert!(!runs.is_empty());
            assert!(runs.iter().all(|run| run.glyphs.is_empty()));
        }
    }

    /// The desktop's face stands for sans-serif when it is installed, and
    /// is passed over when not.
    #[cfg(not(windows))]
    #[test]
    fn the_desktops_face_is_sans_serif() {
        let mut fonts = FontSystem::new();
        let default = fonts
            .db()
            .family_name(&fontdb::Family::SansSerif)
            .to_owned();
        let Some(installed) = fonts
            .db()
            .faces()
            .flat_map(|face| face.families.iter().map(|(name, _)| name.clone()))
            .find(|name| *name != default)
        else {
            return; // One family installed, or none.
        };
        set_desktop_sans_serif(Some("No Such Family zgx".into()));
        platform_families(&mut fonts);
        assert_eq!(fonts.db().family_name(&fontdb::Family::SansSerif), default);
        set_desktop_sans_serif(Some(installed.clone()));
        platform_families(&mut fonts);
        set_desktop_sans_serif(None);
        assert_eq!(
            fonts.db().family_name(&fontdb::Family::SansSerif),
            installed
        );
    }

    /// As fontdb reads fontconfig's configuration: its directories, and as
    /// parents the files read (an included one too), the directories holding
    /// them and the file named whether it exists or not; none named, fontdb's.
    /// (fontconfig-parser expands a `~` itself, from the process's HOME.)
    #[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
    #[test]
    fn the_cache_watches_what_fontconfig_read() {
        let dir = std::env::temp_dir().join(format!("zgx-fontconfig-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("conf.d")).unwrap();
        let file = dir.join("fonts.conf");
        std::fs::write(
            &file,
            format!(
                "<?xml version=\"1.0\"?><fontconfig><dir>/opt/fonts</dir>\
                 <include ignore_missing=\"yes\">{}</include></fontconfig>",
                dir.join("conf.d").display()
            ),
        )
        .unwrap();
        std::fs::write(
            dir.join("conf.d/10-more.conf"),
            "<?xml version=\"1.0\"?><fontconfig><dir>/srv/fonts</dir></fontconfig>",
        )
        .unwrap();
        let (mut roots, mut parents) = (Vec::new(), Vec::new());
        let named = Some(file.to_string_lossy().into_owned());
        fontconfig_roots(
            named,
            None,
            Some("/home/u".into()),
            &mut roots,
            &mut parents,
        );
        assert_eq!(roots, ["/opt/fonts", "/srv/fonts"].map(PathBuf::from));
        let canonical = |p: &Path| std::fs::canonicalize(p).unwrap();
        for watched in [
            canonical(&file),
            canonical(&dir.join("conf.d/10-more.conf")),
        ] {
            assert!(parents.contains(&watched), "{watched:?} in {parents:?}");
            assert!(parents.contains(&watched.parent().unwrap().to_owned()));
        }
        // A configuration that names no directory: fontdb's own.
        let (mut roots, mut parents) = (Vec::new(), Vec::new());
        let missing = Some(dir.join("absent.conf").to_string_lossy().into_owned());
        fontconfig_roots(
            missing,
            None,
            Some("/home/u".into()),
            &mut roots,
            &mut parents,
        );
        assert_eq!(
            roots,
            [
                "/usr/share/fonts/",
                "/usr/local/share/fonts/",
                "/home/u/.fonts",
                "/home/u/.local/share/fonts"
            ]
            .map(PathBuf::from)
        );
        assert!(
            parents.contains(&dir.join("absent.conf")),
            "the file named, though absent"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The generic families are Chrome's on Linux: sans-serif fontconfig's,
    /// the first installed family its aliases name, every `<prefer>` in the
    /// order read, then each `<accept>` (the last read's first), then
    /// `<default>`; serif and monospace Times New Roman's and Courier New's
    /// aliases, else fontconfig's. A monospaced family needs an upright
    /// face. Families none names stay.
    #[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
    #[test]
    fn generic_families_are_fontconfigs() {
        let dir = std::env::temp_dir().join(format!("zgx-fontconfig-alias-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let alias = |family: &str, kind: &str, names: &[&str]| {
            let names: String = names
                .iter()
                .map(|n| format!("<family>{n}</family>"))
                .collect();
            format!("<alias><family>{family}</family><{kind}>{names}</{kind}></alias>")
        };
        let file = dir.join("fonts.conf");
        std::fs::write(
            &file,
            format!(
                "<?xml version=\"1.0\"?><fontconfig>{}{}{}{}{}{}{}{}</fontconfig>",
                alias("sans-serif", "prefer", &["Noto Sans", "DejaVu Sans"]),
                alias("sans-serif", "prefer", &["Liberation Sans"]),
                alias("serif", "default", &["DejaVu Serif"]),
                alias("serif", "accept", &["Old Serif"]),
                alias("serif", "accept", &["New Serif"]),
                alias("monospace", "prefer", &["Slanted Mono", "dejavu sans mono"]),
                // fontconfig's metric aliases (30-metric-aliases.conf).
                alias("Times New Roman", "accept", &["Tinos", "Liberation Serif"]),
                alias("Courier New", "accept", &["Cousine", "Liberation Mono"]),
            ),
        )
        .unwrap();
        let config = fontconfig_config(
            Some(file.to_string_lossy().into()),
            None,
            None,
            &mut Vec::new(),
        );
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(
            fontconfig_order(&config.aliases, &["serif"]),
            ["New Serif", "Old Serif", "DejaVu Serif"]
        );
        let mut db = fontdb::Database::new();
        for (family, style) in [
            ("Liberation Sans", Style::Normal),
            ("DejaVu Sans", Style::Normal),
            ("Old Serif", Style::Normal),
            ("DejaVu Serif", Style::Normal),
            ("Slanted Mono", Style::Oblique),
            ("DejaVu Sans Mono", Style::Normal),
        ] {
            db.push_face_info(fontdb::FaceInfo {
                id: fontdb::ID::dummy(),
                source: Source::File(format!("/fonts/{family}.ttf").into()),
                index: 0,
                families: vec![(family.into(), Language::English_UnitedStates)],
                post_script_name: family.replace(' ', ""),
                style,
                weight: Weight::NORMAL,
                stretch: Stretch::Normal,
                monospaced: family.ends_with("Mono"),
            });
        }
        db.set_cursive_family("Kept Cursive");
        db.set_serif_family("Absent Serif");
        db.set_monospace_family("Slanted Mono");
        db.set_sans_serif_family("DejaVu Serif");
        alias_families(&config.aliases, &mut db);
        assert_eq!(db.family_name(&fontdb::Family::SansSerif), "DejaVu Sans");
        assert_eq!(db.family_name(&fontdb::Family::Serif), "Old Serif");
        assert_eq!(
            db.family_name(&fontdb::Family::Monospace),
            "DejaVu Sans Mono"
        );
        assert_eq!(db.family_name(&fontdb::Family::Cursive), "Kept Cursive");
        // With Chrome's own preferences installed, as fontconfig's metric
        // aliases name them, serif and monospace are those, over fontconfig's
        // serif and monospace and over a family already set.
        for family in ["Liberation Serif", "Liberation Mono"] {
            db.push_face_info(fontdb::FaceInfo {
                id: fontdb::ID::dummy(),
                source: Source::File(format!("/fonts/{family}.ttf").into()),
                index: 0,
                families: vec![(family.into(), Language::English_UnitedStates)],
                post_script_name: family.replace(' ', ""),
                style: Style::Normal,
                weight: Weight::NORMAL,
                stretch: Stretch::Normal,
                monospaced: family.ends_with("Mono"),
            });
        }
        db.set_serif_family("DejaVu Serif");
        db.set_sans_serif_family("Liberation Sans");
        alias_families(&config.aliases, &mut db);
        assert_eq!(db.family_name(&fontdb::Family::Serif), "Liberation Serif");
        assert_eq!(
            db.family_name(&fontdb::Family::Monospace),
            "Liberation Mono"
        );
        assert_eq!(db.family_name(&fontdb::Family::SansSerif), "DejaVu Sans");
    }

    /// fontconfig applies its aliases in turn, each to the list the ones
    /// before left: a family one alias adds, a later alias of it expands.
    #[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
    #[test]
    fn fontconfig_expands_an_alias_another_added() {
        let alias = |alias: &str, prefer: &[&str], accept: &[&str], default: &[&str]| {
            let names = |list: &[&str]| list.iter().map(|n| n.to_string()).collect();
            fontconfig_parser::Alias {
                alias: alias.into(),
                prefer: names(prefer),
                accept: names(accept),
                default: names(default),
            }
        };
        let aliases = [
            alias("sans-serif", &["DejaVu Sans", "Helvetica"], &[], &[]),
            alias("Helvetica", &[], &["Nimbus Sans"], &[]),
            alias("sans-serif", &[], &["WenQuanYi Zen Hei"], &["Loma"]),
            alias("sans", &["Early Sans"], &[], &[]),
            alias("Nimbus Sans", &[], &[], &["FreeSans"]),
            alias("dejavu sans", &[], &["DejaVu Sans"], &[]),
        ];
        assert_eq!(
            fontconfig_order(&aliases, &["sans-serif", "sans serif", "sans"]),
            [
                "DejaVu Sans",
                "Helvetica",
                "Nimbus Sans",
                "Early Sans",
                "WenQuanYi Zen Hei",
                "Loma",
                "FreeSans"
            ]
        );
    }

    /// A character the text's font lacks falls back to the first family in
    /// fontconfig's order that has it, as Chrome's does on Linux: here Greek
    /// from Geist to the second of two copies of DejaVu Sans, fontconfig's
    /// first, where cosmic-text's lists name DejaVu Sans itself, though its
    /// only face is medium and the text regular.
    #[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
    #[test]
    fn a_character_falls_back_in_fontconfigs_order() {
        use cosmic_text::{Attrs, Buffer, Family, Metrics, Shaping};
        let fonts_dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../zgx-desktop");
        let mut db = fontdb::Database::new();
        db.load_font_file(format!("{fonts_dir}/examples/support/fonts/Geist.ttf"))
            .expect("Geist");
        db.load_font_file(format!("{fonts_dir}/assets/DejaVuSans.ttf"))
            .expect("DejaVu Sans");
        let dejavu = db.faces().last().expect("DejaVu Sans").clone();
        // The second has only a medium face: fontconfig's order takes it
        // before the first's regular, family before weight.
        for (family, weight) in [("zgx First Sans", 400), ("zgx Second Sans", 500)] {
            let mut face = dejavu.clone();
            face.families = vec![(family.into(), Language::English_UnitedStates)];
            face.weight = fontdb::Weight(weight);
            db.push_face_info(face);
        }
        let face_of = |fonts: &mut FontSystem| {
            let mut buffer = Buffer::new_empty(Metrics::new(16., 20.));
            let attrs = Attrs::new().family(Family::Name("Geist"));
            buffer.set_text("aα", &attrs, Shaping::Advanced, None);
            buffer.shape_until_scroll(fonts, false);
            let run = buffer.layout_runs().next().expect("a line");
            let glyph = run.glyphs.last().expect("α");
            let face = fonts.db().face(glyph.font_id).expect("its face");
            face.families[0].0.clone()
        };
        let mut lists = FontSystem::new_with_locale_and_db("en-US".into(), db.clone());
        assert_eq!(face_of(&mut lists), "DejaVu Sans");
        let fonts = FontSystem::new_with_locale_and_db("en-US".into(), db);
        let mut fonts = falling_back(fonts, ["zgx Second Sans", "zgx First Sans"].into_iter());
        assert_eq!(face_of(&mut fonts), "zgx Second Sans");
    }

    /// The file is named for the format it holds.
    #[test]
    fn the_cache_file_is_named_for_its_format() {
        let format = std::str::from_utf8(FORMAT).unwrap();
        let number = format.trim_end().rsplit(' ').next().unwrap();
        assert_eq!(FILE, format!("system-fonts-v{number}"));
    }

    /// Another format's cache, or a half-written one, goes once unchanged a
    /// month; this format's, a recent one and other files stay.
    #[test]
    fn caches_of_other_formats_long_unused_are_removed() {
        let dir = std::env::temp_dir().join(format!("zgx-font-prune-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let now = SystemTime::now();
        let long_ago = now - UNUSED - Duration::from_secs(60);
        let lately = now - UNUSED + Duration::from_secs(60 * 60);
        let files = [
            ("system-fonts", long_ago, false),
            ("system-fonts-v2", long_ago, false),
            ("system-fonts-v3.123.partial", long_ago, false),
            (FILE, long_ago, true),
            ("system-fonts-v9", lately, true),
            ("bytecode", long_ago, true),
        ];
        for (name, at, _) in files {
            let file = std::fs::File::create(dir.join(name)).unwrap();
            file.set_modified(at).unwrap();
        }
        prune(&dir, now);
        for (name, _, kept) in files {
            assert_eq!(dir.join(name).exists(), kept, "{name}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The check the app runs once started: a cache whose font file changed
    /// in place goes, one whose fonts are as stamped stays; and taking the
    /// pending check leaves none to run again.
    #[test]
    fn a_started_app_checks_its_cache_once() {
        let dir = std::env::temp_dir().join(format!("zgx-font-check-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let font = dir.join("face.ttf");
        std::fs::write(&font, b"glyphs").unwrap();
        let cache = dir.join(FILE);
        std::fs::write(&cache, b"cache").unwrap();
        let as_written = vec![(font.clone(), stamp(&font))];
        check(&cache, &as_written);
        assert!(cache.exists(), "fonts as stamped keep the cache");
        std::fs::write(&font, b"other glyphs").unwrap();
        check(&cache, &as_written);
        assert!(!cache.exists(), "a font changed in place drops it");
        let _ = std::fs::remove_dir_all(&dir);
        // Taken, a pending check runs once.
        *PENDING.lock().unwrap() = None;
        check_pending();
        assert!(PENDING.lock().unwrap().is_none());
    }

    /// A cache in use is marked so once a day, not at every launch.
    #[test]
    fn a_cache_read_is_kept_fresh_daily() {
        let path = std::env::temp_dir().join(format!("zgx-font-fresh-{}", std::process::id()));
        let file = std::fs::File::create(&path).unwrap();
        let now = SystemTime::now();
        let modified = || std::fs::metadata(&path).unwrap().modified().unwrap();
        let hour_ago = now - Duration::from_secs(60 * 60);
        file.set_modified(hour_ago).unwrap();
        keep_fresh(&path, now);
        assert_eq!(modified(), hour_ago, "an hour old is fresh");
        let week_ago = now - Duration::from_secs(7 * 24 * 60 * 60);
        file.set_modified(week_ago).unwrap();
        keep_fresh(&path, now);
        assert!(
            modified() > week_ago + Duration::from_secs(60),
            "a week old is marked"
        );
        let _ = std::fs::remove_file(&path);
    }

    /// A cached fallback name that isn't UTF-8 is a cache not used: short
    /// names checked together, or each alone with a long one among them.
    #[test]
    fn a_cached_fallback_name_not_utf8_is_not_used() {
        let mut loaded = FontSystem::new();
        let env = environment();
        let lists = [
            vec!["zgx Sans".to_owned()],
            vec!["zgx Sans".to_owned(), "zgx ".repeat(40)],
        ];
        for list in lists {
            let Some(mut bytes) = encode(&mut loaded, &env, &list) else {
                return; // No system fonts cache on this platform.
            };
            assert!(decode(&bytes, &env).is_some(), "{list:?} decodes");
            // The last name's last byte, never in UTF-8.
            *bytes.last_mut().unwrap() = 0xFF;
            assert!(decode(&bytes, &env).is_none(), "{list:?} not UTF-8 doesn't");
        }
    }

    /// The cached database is the loaded one: the same faces, in the same
    /// order (matching breaks ties by it), with the same weight axes.
    #[test]
    fn a_decoded_cache_holds_the_loaded_faces() {
        let mut loaded = FontSystem::new();
        // Families the load chose, none cosmic-text's own (which it sets
        // again as a cache is read, as it did over these).
        let db = loaded.db_mut();
        db.set_serif_family("zgx Serif");
        db.set_sans_serif_family("zgx Sans");
        db.set_cursive_family("zgx Cursive");
        db.set_fantasy_family("zgx Fantasy");
        db.set_monospace_family("zgx Mono");
        let env = environment();
        // With a fallback order, which a decode reads past.
        let Some(bytes) = encode(&mut loaded, &env, &["zgx Sans".to_owned()]) else {
            return; // No system fonts cache on this platform.
        };
        let (mut cached, files) = decode(&bytes, &env).expect("an unchanged system decodes");
        // Its generic families, as the load chose them (fontconfig's aliases).
        assert_eq!(
            cached.db().family_name(&fontdb::Family::SansSerif),
            "zgx Sans"
        );
        for family in GENERIC {
            assert_eq!(
                loaded.db().family_name(&family),
                cached.db().family_name(&family)
            );
        }
        // Written under another environment fontdb reads, it isn't used.
        let elsewhere = [env[0].clone(), Some("/elsewhere".into()), env[2].clone()];
        assert!(
            decode(&bytes, &elsewhere).is_none(),
            "another XDG_CONFIG_HOME reloads"
        );
        assert!(!stale(&files), "an unchanged font file is not stale");
        if let Some(first) = files.first() {
            let touched = [(first.0.clone(), (first.1.0 ^ 1, first.1.1))];
            assert!(stale(&touched), "a font file changed in place is");
        }
        let faces = |fonts: &FontSystem| -> Vec<_> {
            fonts
                .db()
                .faces()
                .map(|f| {
                    let families: Vec<_> =
                        f.families.iter().map(|(name, _)| name.clone()).collect();
                    let source = format!("{:?}", f.source);
                    (
                        source,
                        f.index,
                        families,
                        f.post_script_name.clone(),
                        f.style,
                        f.weight,
                        f.stretch,
                        f.monospaced,
                    )
                })
                .collect()
        };
        assert_eq!(faces(&loaded), faces(&cached));
        let ids: Vec<_> = loaded.db().faces().map(|f| f.id).collect();
        let cached_ids: Vec<_> = cached.db().faces().map(|f| f.id).collect();
        for (a, b) in ids.into_iter().zip(cached_ids) {
            assert_eq!(loaded.weight_axis(a), cached.weight_axis(b));
        }
        assert!(
            decode(&bytes[..bytes.len() - 1], &env).is_none(),
            "a truncated cache is not used"
        );
        // The first watched path's modification time, as if it changed.
        // Past the environment it was written under.
        let mut at = FORMAT.len();
        for value in &env {
            at += 1 + value.as_ref().map_or(0, |v| 4 + v.len());
        }
        let dirs = u32::from_le_bytes(bytes[at..][..4].try_into().unwrap());
        if dirs > 0 {
            let mut changed = bytes.clone();
            let first = at + 4;
            let len = u32::from_le_bytes(changed[first..first + 4].try_into().unwrap()) as usize;
            changed[first + 4 + len] ^= 1;
            assert!(
                decode(&changed, &env).is_none(),
                "a changed directory reloads"
            );
        }
    }
}
