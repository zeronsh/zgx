//! How fontconfig says a family is drawn, as Chrome asks it on Linux
//! (`gfx::GetFontRenderParams`): the desktop's settings first (GTK's
//! `gtk-xft-*`, from XSETTINGS or the settings portal), then fontconfig's
//! say wherever its rules or defaults give a value. A pattern of the family
//! and pixel size goes through the configuration's `target="pattern"` rules,
//! fontconfig's defaults (`FcDefaultSubstitute`: hinting on, full), then its
//! `target="font"` rules, as `FcFontMatch` prepares the font it picks.
//!
//! In Chrome 158 in Xvfb, a system fontconfig naming slight hinting, rgb
//! and antialiasing left every XSETTINGS change unseen; with no rules at all,
//! XSETTINGS' antialiasing and order were taken and its hint style never
//! (the defaults give hintfull). Only the rules' plain values are read here
//! (`<bool>`, `<int>`, `<double>`, `<string>`, `<const>`): a test or edit of
//! anything else (`<if>`, `<name>`, arithmetic) leaves its rule out, as no
//! distribution's rendering rules use one.
use fontconfig_parser::{
    Constant, EditMode, Expression, FontConfig, MatchTarget, Property, PropertyKind, TestCompare,
    TestQual, Value,
};

/// How far outlines are fitted to the pixel grid (fontconfig's `hintstyle`,
/// `hinting` false being `None`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hinting {
    None,
    Slight,
    Medium,
    Full,
}

/// The order of a pixel's subpixels LCD text is drawn for (fontconfig's
/// `rgba`), `None` for greyscale.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Subpixel {
    None,
    Rgb,
    Bgr,
    Vrgb,
    Vbgr,
}

/// How text in a family is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rendering {
    pub antialias: bool,
    pub hinting: Hinting,
    pub subpixel: Subpixel,
}

/// The desktop's settings, as GTK gives them (`gtk-xft-antialias`,
/// `gtk-xft-hinting` with `gtk-xft-hintstyle`, `gtk-xft-rgba`): what Chrome
/// starts from (`GetGtkFontRenderParams`). `None` where the desktop says
/// nothing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Desktop {
    pub antialias: Option<bool>,
    pub hinting: Option<Hinting>,
    pub subpixel: Option<Subpixel>,
}

impl Desktop {
    /// Chrome's start: GTK's values, else `gfx::FontRenderParams`' own
    /// (antialiased, medium hinting, greyscale).
    fn start(self) -> Rendering {
        Rendering {
            antialias: self.antialias.unwrap_or(true),
            hinting: self.hinting.unwrap_or(Hinting::Medium),
            subpixel: self.subpixel.unwrap_or(Subpixel::None),
        }
    }
}

/// The properties a pattern carries here, each a list of values as
/// fontconfig keeps them (the first is the one read).
#[derive(Clone, Debug, Default, PartialEq)]
struct Pattern {
    family: Vec<String>,
    pixel_size: Vec<f64>,
    size: Vec<f64>,
    antialias: Vec<bool>,
    hinting: Vec<bool>,
    hint_style: Vec<f64>,
    rgba: Vec<f64>,
}

/// A value of a pattern's property.
#[derive(Clone, Debug, PartialEq)]
enum Item {
    Text(String),
    Number(f64),
    Flag(bool),
}

/// Which of `Pattern`'s lists a property is, if one.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Key {
    Family,
    PixelSize,
    Size,
    Antialias,
    Hinting,
    HintStyle,
    Rgba,
}

impl Key {
    fn of(kind: &PropertyKind) -> Option<Self> {
        Some(match kind {
            PropertyKind::Family => Key::Family,
            PropertyKind::PixelSize => Key::PixelSize,
            PropertyKind::Size => Key::Size,
            PropertyKind::Antialias => Key::Antialias,
            PropertyKind::Hinting => Key::Hinting,
            PropertyKind::HintStyle => Key::HintStyle,
            PropertyKind::Rgba => Key::Rgba,
            _ => return None,
        })
    }
}

impl Pattern {
    fn items(&self, key: Key) -> Vec<Item> {
        match key {
            Key::Family => self.family.iter().cloned().map(Item::Text).collect(),
            Key::PixelSize => self.pixel_size.iter().copied().map(Item::Number).collect(),
            Key::Size => self.size.iter().copied().map(Item::Number).collect(),
            Key::Antialias => self.antialias.iter().copied().map(Item::Flag).collect(),
            Key::Hinting => self.hinting.iter().copied().map(Item::Flag).collect(),
            Key::HintStyle => self.hint_style.iter().copied().map(Item::Number).collect(),
            Key::Rgba => self.rgba.iter().copied().map(Item::Number).collect(),
        }
    }
    fn set(&mut self, key: Key, items: Vec<Item>) {
        let numbers = |items: &[Item]| {
            items
                .iter()
                .filter_map(|i| match i {
                    Item::Number(n) => Some(*n),
                    _ => None,
                })
                .collect()
        };
        let flags = |items: &[Item]| {
            items
                .iter()
                .filter_map(|i| match i {
                    Item::Flag(b) => Some(*b),
                    _ => None,
                })
                .collect()
        };
        match key {
            Key::Family => {
                self.family = items
                    .into_iter()
                    .filter_map(|i| match i {
                        Item::Text(t) => Some(t),
                        _ => None,
                    })
                    .collect()
            }
            Key::PixelSize => self.pixel_size = numbers(&items),
            Key::Size => self.size = numbers(&items),
            Key::Antialias => self.antialias = flags(&items),
            Key::Hinting => self.hinting = flags(&items),
            Key::HintStyle => self.hint_style = numbers(&items),
            Key::Rgba => self.rgba = numbers(&items),
        }
    }
}

/// A plain value of `kind` (`<const>` by its meaning for `kind`), or `None`
/// for an expression this doesn't evaluate.
fn plain(expression: &Expression, kind: &PropertyKind) -> Option<Item> {
    let Expression::Simple(value) = expression else {
        return None;
    };
    Some(match value {
        Value::Int(n) => Item::Number(f64::from(*n)),
        Value::Double(n) => Item::Number(*n),
        Value::String(text) => Item::Text(text.clone()),
        Value::Bool(flag) => Item::Flag(*flag),
        Value::Constant(constant) => constant_item(*constant, kind)?,
        _ => return None,
    })
}

fn constant_item(constant: Constant, kind: &PropertyKind) -> Option<Item> {
    match kind {
        PropertyKind::Antialias | PropertyKind::Hinting => None,
        _ => constant
            .get_value(kind.clone())
            .map(|n| Item::Number(f64::from(n))),
    }
}

/// fontconfig's comparison of a pattern's value with a test's: families by
/// letters alone (case and blanks aside, as `FcCompareFamily`).
fn compares(value: &Item, compare: TestCompare, against: &Item) -> bool {
    use std::cmp::Ordering;
    let family = |t: &str| {
        t.chars()
            .filter(|c| !c.is_whitespace())
            .flat_map(char::to_lowercase)
            .collect::<String>()
    };
    let order = match (value, against) {
        (Item::Text(a), Item::Text(b)) => {
            let (a, b) = (family(a), family(b));
            match compare {
                TestCompare::Contains => return a.contains(&b),
                TestCompare::NotContains => return !a.contains(&b),
                _ => a.cmp(&b),
            }
        }
        (Item::Number(a), Item::Number(b)) => match a.partial_cmp(b) {
            Some(order) => order,
            None => return false,
        },
        (Item::Flag(a), Item::Flag(b)) => a.cmp(b),
        _ => return false,
    };
    match compare {
        TestCompare::Eq | TestCompare::Contains => order == Ordering::Equal,
        TestCompare::NotEq | TestCompare::NotContains => order != Ordering::Equal,
        TestCompare::Less => order == Ordering::Less,
        TestCompare::LessEq => order != Ordering::Greater,
        TestCompare::More => order == Ordering::Greater,
        TestCompare::MoreEq => order != Ordering::Less,
    }
}

/// `pattern` through `config`'s rules of `target`, in order.
fn substitute(config: &FontConfig, target: MatchTarget, pattern: &mut Pattern) {
    'rules: for rule in config.matches.iter().filter(|m| m.target == target) {
        for test in &rule.tests {
            let kind = test.value.kind();
            let Some(key) = Key::of(&kind) else {
                continue 'rules;
            };
            let Some(against) = property_expression(&test.value).and_then(|e| plain(e, &kind))
            else {
                continue 'rules;
            };
            let values = pattern.items(key);
            let passes = match test.qual {
                // An absent property fails `any` and passes `all`, as
                // fontconfig's `FcConfigMatchValueList` has it.
                TestQual::Any => values.iter().any(|v| compares(v, test.compare, &against)),
                TestQual::All => values.iter().all(|v| compares(v, test.compare, &against)),
            };
            if !passes {
                continue 'rules;
            }
        }
        for edit in &rule.edits {
            let kind = edit.value.kind();
            let Some(key) = Key::of(&kind) else {
                continue;
            };
            let Some(item) = property_expression(&edit.value).and_then(|e| plain(e, &kind)) else {
                continue;
            };
            let mut values = pattern.items(key);
            match edit.mode {
                EditMode::Assign
                | EditMode::AssignReplace
                | EditMode::Prepend
                | EditMode::PrependFirst => values.insert(0, item),
                EditMode::Append | EditMode::AppendLast => values.push(item),
                EditMode::Delete | EditMode::DeleteAll => values.clear(),
            }
            if matches!(edit.mode, EditMode::Assign | EditMode::AssignReplace) {
                values.truncate(1);
            }
            pattern.set(key, values);
        }
    }
}

fn property_expression(property: &Property) -> Option<&Expression> {
    Some(match property {
        Property::Family(e)
        | Property::PixelSize(e)
        | Property::Size(e)
        | Property::Antialias(e)
        | Property::Hinting(e)
        | Property::HintStyle(e)
        | Property::Rgba(e) => e,
        _ => return None,
    })
}

/// How `family` at `pixel_size` is drawn: `desktop`'s settings where
/// `config`'s rules and fontconfig's defaults leave a value unset.
pub fn rendering(
    config: &FontConfig,
    family: &str,
    pixel_size: f64,
    desktop: Desktop,
) -> Rendering {
    let mut pattern = Pattern {
        family: vec![family.to_owned()],
        pixel_size: vec![pixel_size],
        ..Pattern::default()
    };
    substitute(config, MatchTarget::Pattern, &mut pattern);
    // `FcDefaultSubstitute`: hinting on, full; the size in points at
    // fontconfig's 75 dots an inch.
    if pattern.hinting.is_empty() {
        pattern.hinting.push(true);
    }
    if pattern.hint_style.is_empty() {
        pattern.hint_style.push(3.);
    }
    if pattern.size.is_empty() {
        pattern.size.push(pixel_size * 72. / 75.);
    }
    substitute(config, MatchTarget::Font, &mut pattern);
    let mut out = desktop.start();
    if let Some(&antialias) = pattern.antialias.first() {
        out.antialias = antialias;
    }
    if let Some(&hinting) = pattern.hinting.first() {
        let style = pattern.hint_style.first().copied().unwrap_or(0.);
        out.hinting = match (hinting, style as u32) {
            (false, _) | (true, 0) => Hinting::None,
            (true, 1) => Hinting::Slight,
            (true, 2) => Hinting::Medium,
            _ => Hinting::Full,
        };
    }
    if let Some(&rgba) = pattern.rgba.first() {
        out.subpixel = match rgba as u32 {
            1 => Subpixel::Rgb,
            2 => Subpixel::Bgr,
            3 => Subpixel::Vrgb,
            4 => Subpixel::Vbgr,
            _ => Subpixel::None,
        };
    }
    // Subpixel text needs antialiasing; antialiasing off hints fully, as
    // Cairo and Chrome force it.
    if !out.antialias {
        out.subpixel = Subpixel::None;
        out.hinting = Hinting::Full;
    }
    out
}

/// The desktop's settings now, fontconfig's configuration as first read,
/// and each family and size's rendering as worked out under them.
#[derive(Default)]
struct State {
    desktop: Desktop,
    config: Option<FontConfig>,
    /// By family, then pixel size's bits: looked up without an allocation.
    known: std::collections::HashMap<Box<str>, Vec<(u32, Rendering)>>,
}

static STATE: std::sync::Mutex<Option<State>> = std::sync::Mutex::new(None);

/// Give the desktop's text settings (GTK's, from XSETTINGS or the settings
/// portal). Whether they changed: if so, text drawn before was drawn
/// otherwise, and its renderer gives it up (`GpuRenderer::fonts_replaced`).
pub fn set_desktop(desktop: Desktop) -> bool {
    let mut state = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let state = state.get_or_insert_with(State::default);
    if state.desktop == desktop {
        return false;
    }
    state.desktop = desktop;
    state.known.clear();
    true
}

/// How `family` at `pixel_size` CSS pixels is drawn on this system, as
/// Chrome asks fontconfig for a system face (`FontRenderStyle::QuerySystem`).
pub fn system(family: &str, pixel_size: f32) -> Rendering {
    let mut state = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let state = state.get_or_insert_with(State::default);
    let size = pixel_size.to_bits();
    let known = state
        .known
        .get(family)
        .and_then(|sizes| sizes.iter().find(|(s, _)| *s == size));
    if let Some(&(_, known)) = known {
        return known;
    }
    let config = state.config.get_or_insert_with(load);
    let found = rendering(config, family, f64::from(pixel_size), state.desktop);
    state
        .known
        .entry(family.into())
        .or_default()
        .push((size, found));
    found
}

/// fontconfig's configuration, its rules in fontconfig's order: the file
/// `FONTCONFIG_FILE` names, else `/etc/fonts/fonts.conf`, whose `conf.d`
/// takes the user's (`50-user.conf`) in its place.
fn load() -> FontConfig {
    let mut config = FontConfig::default();
    let file = std::env::var_os("FONTCONFIG_FILE")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| "/etc/fonts/fonts.conf".into());
    let _ = config.merge_config(&file);
    config
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(rules: &str) -> FontConfig {
        let mut config = FontConfig::default();
        let xml = format!(r#"<?xml version="1.0"?><fontconfig>{rules}</fontconfig>"#);
        for part in fontconfig_parser::parse_config_parts(&xml).unwrap() {
            if let fontconfig_parser::ConfigPart::Match(rule) = part {
                config.matches.push(rule);
            }
        }
        config
    }

    const GTK: Desktop = Desktop {
        antialias: Some(true),
        hinting: Some(Hinting::None),
        subpixel: Some(Subpixel::Bgr),
    };

    #[test]
    fn with_no_rules_the_desktop_gives_antialiasing_and_order_and_fontconfig_full_hinting() {
        let r = rendering(&config(""), "DejaVu Sans", 15., GTK);
        assert_eq!(
            r,
            Rendering {
                antialias: true,
                hinting: Hinting::Full,
                subpixel: Subpixel::Bgr
            }
        );
    }

    #[test]
    fn a_distributions_rules_win_over_the_desktop() {
        // Ubuntu's 10-hinting-slight, 10-sub-pixel-rgb, 10-yes-antialias.
        let ubuntu = config(
            r#"<match target="pattern"><edit name="hintstyle" mode="append"><const>hintslight</const></edit></match>
               <match target="pattern"><edit name="rgba" mode="append"><const>rgb</const></edit></match>
               <match target="pattern"><edit name="antialias" mode="append"><bool>true</bool></edit></match>"#,
        );
        let r = rendering(
            &ubuntu,
            "DejaVu Sans",
            15.,
            Desktop {
                antialias: Some(false),
                ..GTK
            },
        );
        assert_eq!(
            r,
            Rendering {
                antialias: true,
                hinting: Hinting::Slight,
                subpixel: Subpixel::Rgb
            }
        );
    }

    #[test]
    fn antialiasing_off_is_black_and_white_fully_hinted() {
        let off = config(
            r#"<match target="pattern"><edit name="antialias" mode="assign"><bool>false</bool></edit></match>"#,
        );
        let r = rendering(&off, "DejaVu Sans", 15., GTK);
        assert_eq!(
            r,
            Rendering {
                antialias: false,
                hinting: Hinting::Full,
                subpixel: Subpixel::None
            }
        );
        let desktop_off = rendering(
            &config(""),
            "DejaVu Sans",
            15.,
            Desktop {
                antialias: Some(false),
                ..GTK
            },
        );
        assert_eq!(desktop_off, r);
    }

    #[test]
    fn a_font_rule_tests_family_and_size() {
        // Debian's 20-unhint-small-dejavu-sans.conf.
        let small = config(
            r#"<match target="font"><test name="family"><string>DejaVu Sans</string></test>
               <test name="pixelsize" compare="less"><double>7.5</double></test>
               <edit name="hinting"><bool>false</bool></edit></match>"#,
        );
        assert_eq!(
            rendering(&small, "DejaVuSans", 7., GTK).hinting,
            Hinting::None
        );
        assert_eq!(
            rendering(&small, "DejaVu Sans", 8., GTK).hinting,
            Hinting::Full
        );
        assert_eq!(rendering(&small, "Lato", 7., GTK).hinting, Hinting::Full);
    }

    #[test]
    fn a_rule_this_cannot_evaluate_is_left_out() {
        let odd = config(
            r#"<match target="pattern"><test name="lang"><string>ja</string></test>
               <edit name="rgba"><const>vrgb</const></edit></match>
               <match target="pattern"><edit name="hintstyle"><if><bool>true</bool><const>hintnone</const><const>hintfull</const></if></edit></match>"#,
        );
        let r = rendering(&odd, "DejaVu Sans", 15., GTK);
        assert_eq!((r.subpixel, r.hinting), (Subpixel::Bgr, Hinting::Full));
    }

    /// What Chrome does with each rendering (`text::drawn_as`), as measured
    /// in its Linux headless shell: whole pixels without antialiasing at
    /// every scale and under medium or full hinting at 1x only; unhinted
    /// under none; slight as zgx draws anyway.
    #[test]
    fn each_rendering_is_drawn_as_chrome_draws_it() {
        use crate::text::{Drawn, drawn_as};
        use cosmic_text::CacheKeyFlags;
        let at = |antialias, hinting| Rendering {
            antialias,
            hinting,
            subpixel: Subpixel::None,
        };
        let whole = Drawn {
            flags: CacheKeyFlags::empty(),
            whole_pixels: true,
        };
        let black_and_white = Drawn {
            flags: CacheKeyFlags::MONOCHROME,
            whole_pixels: true,
        };
        let unhinted = Drawn {
            flags: CacheKeyFlags::DISABLE_HINTING,
            whole_pixels: false,
        };
        for scale in [1., 1.5, 2.] {
            assert_eq!(drawn_as(at(false, Hinting::Full), scale), black_and_white);
            assert_eq!(drawn_as(at(true, Hinting::None), scale), unhinted);
            assert_eq!(drawn_as(at(true, Hinting::Slight), scale), Drawn::default());
        }
        for hinting in [Hinting::Medium, Hinting::Full] {
            assert_eq!(drawn_as(at(true, hinting), 1.), whole);
            assert_eq!(drawn_as(at(true, hinting), 1.25), Drawn::default());
            assert_eq!(drawn_as(at(true, hinting), 2.), Drawn::default());
        }
    }

    /// A rendering is worked out once per family and size, and again only
    /// once the desktop's settings change.
    #[test]
    fn the_desktop_changing_is_told_once() {
        let desktop = Desktop {
            hinting: Some(Hinting::Full),
            ..GTK
        };
        set_desktop(desktop);
        assert!(!set_desktop(desktop));
        assert!(set_desktop(GTK));
        assert!(!set_desktop(GTK));
    }

    /// Black and white (`CacheKeyFlags::MONOCHROME`): the antialiased
    /// glyph's coverage, each pixel in or out at half.
    #[test]
    fn a_monochrome_glyph_is_its_coverage_in_or_out() {
        use cosmic_text::{
            Attrs, Buffer, CacheKeyFlags, Family, FontSystem, Metrics, Shaping, SwashCache,
        };
        let mut db = cosmic_text::fontdb::Database::new();
        db.load_font_data(include_bytes!("../../zgx-desktop/assets/DejaVuSans.ttf").to_vec());
        let mut fonts = FontSystem::new_with_locale_and_db("en-US".into(), db);
        let mut buffer = Buffer::new_empty(Metrics::new(15., 20.));
        let attrs = Attrs::new().family(Family::Name("DejaVu Sans"));
        buffer.set_text("g", &attrs, Shaping::Advanced, None);
        buffer.shape_until_scroll(&mut fonts, false);
        let glyph = &buffer.layout_runs().next().unwrap().glyphs[0];
        let key = glyph.physical((0., 0.), 1.).cache_key;
        let mut cache = SwashCache::new();
        let grey = cache.get_image_uncached(&mut fonts, key).unwrap();
        let mut black_and_white = key;
        black_and_white.flags |= CacheKeyFlags::MONOCHROME;
        let mono = cache
            .get_image_uncached(&mut fonts, black_and_white)
            .unwrap();
        assert!(grey.data.iter().any(|&c| c != 0 && c != 255));
        assert_eq!(mono.placement.left, grey.placement.left);
        assert_eq!(mono.placement.width, grey.placement.width);
        let threshold: Vec<u8> = grey
            .data
            .iter()
            .map(|&c| if c >= 128 { 255 } else { 0 })
            .collect();
        assert_eq!(mono.data, threshold);
    }
}
