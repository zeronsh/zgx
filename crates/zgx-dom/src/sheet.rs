//! Static styles as shared classes: each distinct look (an element's static
//! styles with its hover, pressed, focus and disabled ones) becomes one
//! rule, made once and given to every element that has it, so a thousand
//! rows styled alike carry one class name, not a thousand inline styles.
//! Looks are compared as styles, so a look seen before costs no CSS text;
//! its class name crosses to JS once, then by index.

use crate::ops::{self, Ops};
use std::{cell::RefCell, collections::HashMap};
use zgx::compose::__dom::Look;

/// What every element starts from: zgx's layout defaults, which are mostly
/// CSS flexbox's. `.z` is a box, `.zt` text; `.zb` a button, `.ze` an
/// editor, their browser looks reset; `.zc` lays out as its child
/// (`display: contents`); `.zr` holds absolute children. `.zo` is a scroll
/// view, whose rows keep their size as on the desktop, where they lay out
/// unbounded in its content, not shrunk to fit it (and a row's own `shrink`
/// wins: the rule weighs nothing).
pub(crate) const BASE_CSS: &str = "\
.z{display:flex;flex-direction:column;box-sizing:border-box;}\
.zr{position:relative;}\
:where(.zo>*,.zo>.zc>*,.zo>.zc>.zc>*,.zo>.zc>.zc>.zc>*){flex-shrink:0;}\
.zv{position:absolute;left:0;right:0;}\
.zl{display:block;overflow:hidden auto;height:240px;}\
.zb{font:inherit;color:inherit;background:none;text-align:inherit;cursor:default;margin:0;padding:0;border:0 solid transparent;}\
:where(.zb:focus-visible){outline:none;}\
.ze{font:inherit;color:inherit;background:transparent;outline:none;white-space:pre-wrap;margin:0;padding:0;border:0 solid transparent;}\
.zc{display:contents;}\
.zk{flex-direction:row;position:relative;}\
.zk>input{position:absolute;inset:0;width:100%;height:100%;margin:0;opacity:0;cursor:inherit;}\
.zg{appearance:none;font:inherit;color:inherit;margin:0;border:0 solid transparent;cursor:default;}\
.zg::-webkit-slider-container,.zg::-webkit-slider-runnable-track{color:inherit;}\
.zg::-webkit-slider-runnable-track{height:100%;background:linear-gradient(to right,var(--zgx-accent) calc(var(--zv,0) * 100%),var(--zgx-hover) 0) 5px 50%/calc(100% - 10px) min(100%,4px) no-repeat;}\
.zg:dir(rtl)::-webkit-slider-runnable-track{background-image:linear-gradient(to left,var(--zgx-accent) calc(var(--zv,0) * 100%),var(--zgx-hover) 0);}\
.zg::-webkit-slider-thumb{appearance:none;color:inherit;width:10px;height:min(100%,20px);background:currentColor;border:0;border-radius:0;}\
.zg::-moz-range-track{height:min(100%,4px);background:var(--zgx-hover);}\
.zg::-moz-range-progress{height:min(100%,4px);background:var(--zgx-accent);}\
.zg::-moz-range-thumb{width:10px;height:min(100%,20px);background:currentColor;border:0;border-radius:0;}\
.zq{appearance:none;border:0 solid transparent;color:inherit;}\
.zq::-webkit-progress-bar{background:transparent;}\
.zq::-webkit-progress-value{background:currentColor;}\
.zq::-moz-progress-bar{background:currentColor;}\
.zq:indeterminate{background-image:linear-gradient(currentColor,currentColor);background-size:30% 100%;background-repeat:no-repeat;animation:zq 1.4s cubic-bezier(.333,0,.667,1) infinite;}\
.zq:indeterminate::-moz-progress-bar{background:none;}\
@keyframes zq{from{background-position-x:-42.857%;}to{background-position-x:142.857%;}}\
.ze[data-placeholder]:empty::before{content:attr(data-placeholder);color:GrayText;pointer-events:none;}\
.zt{display:block;box-sizing:border-box;}\
.zt:empty::before{content:\"\\200b\";}\
.zs0{user-select:none;}.zs1{user-select:text;}\
.zu{align-items:center;justify-content:center;border:1px dashed currentColor;opacity:.6;min-height:24px;}\
.zd,.zp{color:inherit;background:none;border:0 solid transparent;padding:0;max-width:calc(100vw - 8px);max-height:calc(100vh - 8px);}\
.zd:not([open]),.zp:not(:popover-open){display:none;}\
.zd::backdrop{background:var(--zbd,rgba(0,0,0,.5));}\
.zp{position:fixed;inset:auto;margin:0;overflow:visible;}\
.zp[data-layer]{inset:0;width:auto;height:auto;max-width:none;max-height:none;pointer-events:none;}\
.zp[data-layer]>*{pointer-events:auto;}\
.zp[role=tooltip]{transition:opacity .14s ease-out;}\
.zp.za{overflow:visible;}\
.za::before{content:\"\";position:absolute;z-index:-1;left:var(--zx);top:var(--zy);width:var(--zs);height:var(--zs);background:inherit;transform:translate(-50%,-50%) rotate(45deg);}\
@starting-style{.zp[role=tooltip]:popover-open{opacity:0;}}\
@keyframes zf{from{opacity:0;}}\
.zcv{position:absolute;left:0;top:0;width:100%;height:100%;display:block;}\
";

/// `base`'s own declarations, folded into a look's rule so its elements
/// match one class, and the classes it keeps beside that rule's.
fn folded(base: &'static str) -> (&'static str, &'static str) {
    match base {
        "z" => (Z, ""),
        "zt" => (ZT, ""),
        "z zb" => (Z, "zb "),
        "z ze" => (Z, "ze "),
        "z zu" => (Z, "zu "),
        "z zc" => (Z, "zc "),
        "z zk" => (ZK, "zk "),
        "z zg" => (Z, "zg "),
        "z zq" => (Z, "zq "),
        "z zd" => (Z, "zd "),
        "z zp" => (Z, "zp "),
        "z zo" => (Z, "zo "),
        _ => ("", ""),
    }
}
const Z: &str = "display:flex;flex-direction:column;box-sizing:border-box;";
const ZT: &str = "display:block;box-sizing:border-box;";
const ZK: &str = "display:flex;flex-direction:row;box-sizing:border-box;";

/// How many looks are compared before the CSS text is: a view's rows
/// repeat a few.
const RECENT: usize = 64;

#[derive(Default)]
struct Sheet {
    /// Looks seen lately and their class names' indices, newest last.
    recent: Vec<(&'static str, Look, u32)>,
    /// Class names by their base classes and CSS, for looks unseen lately.
    by_css: HashMap<(&'static str, [Option<String>; 5]), u32>,
    /// Plain class names (`z zc`) by index.
    plain: HashMap<&'static str, u32>,
    /// An app's own class names (`View::class`), by index.
    apps: HashMap<String, u32>,
    /// Rules made, for class numbers.
    rules: u32,
    names: u32,
}

thread_local! {
    static SHEET: RefCell<Sheet> = RefCell::default();
}

impl Sheet {
    fn name(&mut self, ops: &mut Ops, name: &str) -> u32 {
        let index = self.names;
        self.names += 1;
        ops.define(&[ops::CLASS_NAME, index], name);
        index
    }
}

/// The index of the class name for base classes `base` (`z`, `zt zb`…)
/// alone.
pub(crate) fn plain(ops: &mut Ops, base: &'static str) -> u32 {
    SHEET.with(|sheet| {
        let mut sheet = sheet.borrow_mut();
        if let Some(index) = sheet.plain.get(base) {
            return *index;
        }
        let index = sheet.name(ops, base);
        sheet.plain.insert(base, index);
        index
    })
}

/// The index of one of an app's own class names (`View::class`), the
/// DOM's as the app wrote it.
pub(crate) fn app(ops: &mut Ops, class: &str) -> u32 {
    SHEET.with(|sheet| {
        let mut sheet = sheet.borrow_mut();
        if let Some(index) = sheet.apps.get(class) {
            return *index;
        }
        let index = sheet.name(ops, class);
        sheet.apps.insert(class.to_owned(), index);
        index
    })
}

/// The index of a class for a span's CSS and its look under the pointer
/// (`hover`, may be empty), its rules written the first time.
pub(crate) fn rules(ops: &mut Ops, css: &str, hover: &str) -> u32 {
    SHEET.with(|sheet| {
        let mut sheet = sheet.borrow_mut();
        let hover = (!hover.is_empty()).then(|| hover.to_owned());
        let key = ("zi", [Some(css.to_owned()), hover, None, None, None]);
        if let Some(index) = sheet.by_css.get(&key) {
            return *index;
        }
        let class = sheet.rules;
        sheet.rules += 1;
        if !css.is_empty() {
            ops.define(&[ops::RULE], &format!(".c{class}{{{css}}}"));
        }
        if let Some(hover) = &key.1[1] {
            ops.define(&[ops::RULE], &format!(".c{class}:hover{{{hover}}}"));
        }
        let index = sheet.name(ops, &format!("c{class}"));
        sheet.by_css.insert(key, index);
        index
    })
}

/// The index of the class name for `base` and `look`, its rules written the
/// first time.
pub(crate) fn class(ops: &mut Ops, base: &'static str, look: Look) -> u32 {
    if look.is_empty() {
        return plain(ops, base);
    }
    SHEET.with(|sheet| {
        let mut sheet = sheet.borrow_mut();
        if let Some(at) = sheet
            .recent
            .iter()
            .rposition(|(b, l, _)| *b == base && *l == look)
        {
            return sheet.recent[at].2;
        }
        let [hover, active, focus, disabled] = look.variants_css();
        let key = (base, [Some(look.css()), hover, active, focus, disabled]);
        let index = match sheet.by_css.get(&key) {
            Some(index) => *index,
            None => {
                let class = sheet.rules;
                sheet.rules += 1;
                let mut rule = |selector: String, css: &str| {
                    if !css.is_empty() {
                        ops.define(&[ops::RULE], &format!("{selector}{{{css}}}"));
                    }
                };
                let [own, hover, active, focus, disabled] = &key.1;
                let (base_css, kept) = folded(base);
                rule(
                    format!(".c{class}"),
                    &format!("{base_css}{}", own.as_deref().unwrap_or("")),
                );
                if let Some(css) = hover {
                    rule(format!(".c{class}:hover"), css);
                }
                if let Some(css) = focus {
                    // A checkbox's focus is its input's, inside it.
                    match base {
                        "z zk" => rule(format!(".c{class}:has(>input:focus-visible)"), css),
                        _ => rule(format!(".c{class}:focus-visible"), css),
                    }
                }
                if let Some(css) = active {
                    rule(format!(".c{class}:active"), css);
                }
                if let Some(css) = disabled {
                    rule(
                        format!(
                            ".c{class}:disabled,.c{class}[aria-disabled='true'],[data-off] .c{class}"
                        ),
                        css,
                    );
                }
                let index = match base_css {
                    "" => sheet.name(ops, &format!("{base} c{class}")),
                    _ => sheet.name(ops, &format!("{kept}c{class}")),
                };
                sheet.by_css.insert(key, index);
                index
            }
        };
        if sheet.recent.len() == RECENT {
            sheet.recent.remove(0);
        }
        sheet.recent.push((base, look, index));
        index
    })
}
