//! Shared retained overlay controls for ordinary and virtual viewports.
use crate::time::Instant;
use crate::{
    input::{EventPhase, InputEvent, Key, PointerButton},
    reactive::Signal,
    scene::{Color, Layout, NodeId, NodeKind, QuadStyle, Style, Transform},
    semantics::{Role, ScrollAxis, SemanticNode},
    theme::tok,
    widgets::Ui,
};
use std::{
    cell::Cell,
    rc::{Rc, Weak},
    time::Duration,
};

/// How a scrollbar is drawn and timed: zgx's own, or Windows 11's, and a
/// view's own over it (`ScrollbarStyle`).
#[derive(Clone, Copy)]
struct Look {
    /// The thumb's thickness at rest and widened (under the pointer, or
    /// dragged), how far its rounded ends sit in from the track's, and the
    /// most its corners round.
    thumb: f32,
    thumb_wide: f32,
    inset: f32,
    radius: f32,
    /// The track's thickness (where it takes the pointer), how far it sits
    /// from the view's edge, and the shortest thumb.
    track: f32,
    margin: f32,
    min_thumb: f64,
    /// How long an overlay scrollbar stays once its view stops scrolling
    /// (or the pointer leaves it), and how long it takes to fade out, a
    /// step a refresh (`Ui::set_refresh_interval`).
    linger: Duration,
    fade: Duration,
    /// Widening: how long the pointer rests on it first, how long after it
    /// leaves it narrows, and how long either takes. `None`: at once.
    widen: Option<(Duration, Duration, Duration)>,
    /// How much more opaque its thumb is under the pointer (1: the same).
    brighten: f32,
    /// The widening's and the fade's curves, from progress 0..1.
    widen_curve: fn(f32) -> f32,
    fade_curve: fn(f32) -> f32,
    /// Whether its track shows where scrollbars always show (GTK's has
    /// none).
    track_always: bool,
    /// Arrow buttons at its ends, each this long, shown as it widens
    /// (Windows'); `None`, none.
    arrows: Option<f32>,
    /// An arrow button held: how long until it repeats its step, and how
    /// often after.
    repeat: (Duration, Duration),
    /// How far its track stops short of each of its ends, the thumb drawn
    /// whole within it (an app's floating rail clearing a card's corners),
    /// where `inset` draws the thumb shorter than its place.
    ends: f32,
    /// How far the thumb sits from the view's edge; `None`: centred across
    /// its track (`margin` in from the edge).
    side: Option<f32>,
    /// Whether it fades in as it fades out (`fade`, `fade_curve`), not at
    /// once.
    fade_in: bool,
    /// Under the pointer or dragged, its thumb is `scrollbar.thumb.active`
    /// (not `brighten`ed); its track is drawn (`track_always`, under the
    /// pointer as an overlay) unless `track_fill` is false.
    active_token: bool,
    track_fill: bool,
    /// A press beside the thumb brings the thumb's middle under the
    /// pointer, dragged from there; otherwise it pages.
    press_jumps: bool,
    /// Let go (the pointer leaves it, a hint ends), it lingers `linger`
    /// from the last scroll, not from then.
    linger_from_scroll: bool,
    /// A press focuses it, for its keys.
    focusable: bool,
    /// An overlay scrollbar wherever the system shows scrollbars.
    always_overlay: bool,
    /// Whether assistive technology has it (a ScrollBar, its value the
    /// offset); an app's rail can leave it out, as its own did.
    accessible: bool,
    /// Whether its thumb is as long as the view's share of the view, less
    /// the track's `ends` (Chrome's macOS overlay scrollbar), rather than
    /// the share of the track left between them.
    view_share: bool,
    /// Whether, as an overlay over its view's own background, its thumb is
    /// picked from that ground's lightness as macOS and Chrome pick theirs:
    /// light over a dark ground, dark over a light one (unless an app's
    /// theme sets the thumb's colour).
    ground: bool,
    /// Where scrollbars always show, this look instead (Windows': Chrome's
    /// classic Fluent scrollbar, not WinUI's indicator).
    classic: Option<&'static Look>,
    /// Chrome's Fluent parts (`fluent_parts`): sized and placed in whole
    /// device pixels, its arrow buttons as thick as its track and `arrows`
    /// long, their carets Chrome's triangles; its colours Chrome's where
    /// the theme's scrollbar colours are zgx's or the system's.
    fluent: bool,
    /// Chrome's classic macOS scrollbar (`mac_thumb`): `fluent`'s parts
    /// with no buttons, its thumb drawn inset from its place and its track
    /// bordered, in Chrome's macOS colours.
    mac: bool,
}
/// What every look shares unless it says otherwise.
const PLAIN: Look = Look {
    thumb: 0.,
    thumb_wide: 0.,
    inset: 0.,
    radius: 0.,
    track: 0.,
    margin: 0.,
    min_thumb: 0.,
    linger: Duration::ZERO,
    fade: Duration::ZERO,
    widen: None,
    brighten: 1.,
    widen_curve: linear,
    fade_curve: linear,
    track_always: true,
    arrows: None,
    repeat: (Duration::ZERO, Duration::ZERO),
    ends: 0.,
    side: None,
    fade_in: false,
    active_token: false,
    track_fill: true,
    press_jumps: false,
    linger_from_scroll: false,
    focusable: true,
    always_overlay: false,
    accessible: true,
    view_share: false,
    ground: false,
    classic: None,
    fluent: false,
    mac: false,
};
/// zgx's, as Chrome draws macOS's overlay scrollbar: a thumb 7 across
/// (9 under the pointer), 2 from the view's edge in an 11 track, running
/// 2 short of each end, as long as the view's share of it less those, at
/// least 22; light over a dark ground of its view's, dark over a light
/// one.
const BUILT_IN: Look = Look {
    thumb: 7.,
    thumb_wide: 9.,
    inset: 0.,
    radius: f32::INFINITY,
    track: 11.,
    margin: 0.,
    min_thumb: 22.,
    ends: 2.,
    side: Some(2.),
    view_share: true,
    ground: true,
    linger: Duration::from_millis(1000),
    fade: Duration::from_millis(200),
    widen: None,
    brighten: 1.75,
    widen_curve: linear,
    fade_curve: linear,
    track_always: true,
    arrows: None,
    repeat: (Duration::ZERO, Duration::ZERO),
    ..PLAIN
};
/// Windows 11's, as WinUI 3 draws its ScrollBar (microsoft-ui-xaml's
/// `ScrollBar_themeresources.xaml`, `ScrollViewer_themeresources.xaml`): a
/// thin indicator (an 8 thumb inside a 6 transparent stroke) that widens
/// to 6 in a 12 track (`ScrollBarSize`) 0.4 s after the pointer arrives
/// (`ScrollBarExpandBeginTime`) and narrows 0.5 s after it leaves
/// (`ScrollBarContractBeginTime`), each over 167 ms
/// (`ScrollBarExpandDuration`), rounded 3 (`ScrollBarCornerRadius`), 1 from
/// the edge (`ScrollViewerScrollBarMargin`), at least 30 long; hidden 2 s
/// after scrolling stops (`ScrollViewerSeparatorContractDelay`), fading
/// over 83 ms (`ScrollBarOpacityChangeDuration`). Its thumb keeps one
/// colour under the pointer. Widened, arrow buttons 12 long show at its
/// ends (`ScrollBarSize`), a step a press, their carets (CaretSolid8,
/// drawn here as triangles) in the thumb's colour.
const WINDOWS: Look = Look {
    thumb: 2.,
    thumb_wide: 6.,
    inset: 2.,
    radius: 3.,
    track: 12.,
    margin: 1.,
    min_thumb: 30.,
    linger: Duration::from_millis(2000),
    fade: Duration::from_millis(83),
    widen: Some((
        Duration::from_millis(400),
        Duration::from_millis(500),
        Duration::from_millis(167),
    )),
    brighten: 1.,
    widen_curve: winui_curve,
    fade_curve: linear,
    track_always: true,
    arrows: Some(12.),
    // RepeatButton's `Delay` (500, its default) and the scrollbar's
    // `Interval` (50).
    repeat: (Duration::from_millis(500), Duration::from_millis(50)),
    classic: Some(&FLUENT),
    ..PLAIN
};
/// Windows' where scrollbars always show, as Chrome draws its classic
/// Fluent scrollbar there (`ScrollbarThemeFluent`, `NativeThemeFluent`): a
/// 15 track (`kScrollbarThickness`) with arrow buttons 18 long
/// (`kScrollbarButtonSideLength`) at its ends, a fully round thumb 9 across
/// (`kScrollbarThumbThickness`, an even number of pixels from either side)
/// and at least 17 long, centred; a press on the track pages, a held
/// button repeats after 250 ms every 50 (`InitialAutoscrollTimerDelay`,
/// `AutoscrollTimerDelay`).
const FLUENT: Look = Look {
    thumb: 9.,
    thumb_wide: 9.,
    radius: f32::INFINITY,
    track: 15.,
    min_thumb: 17.,
    arrows: Some(18.),
    repeat: (Duration::from_millis(250), Duration::from_millis(50)),
    fluent: true,
    ..PLAIN
};
/// GNOME's, as libadwaita and GTK draw an overlay scrollbar
/// (`widgets/_scrolling.scss`, `gtkscrolledwindow.c`): an indicator 3 wide
/// that widens to 8 as soon as the pointer is on it, over 200 ms linearly
/// (its CSS transition), fully round, at least 40 long, 4 from the edge,
/// its slider the text at 20% (40% under the pointer) over a trough at 10%
/// while widened; fading out over 1000 ms on an ease-out cubic 2 s after
/// scrolling stops. Where scrollbars always show, Chrome's classic Fluent
/// one, as Chrome draws it on Linux (`FLUENT`).
const GNOME: Look = Look {
    thumb: 3.,
    thumb_wide: 8.,
    inset: 2.,
    radius: f32::INFINITY,
    track: 12.,
    margin: 4.,
    min_thumb: 40.,
    linger: Duration::from_millis(2000),
    fade: Duration::from_millis(1000),
    widen: Some((Duration::ZERO, Duration::ZERO, Duration::from_millis(200))),
    brighten: 2.,
    widen_curve: linear,
    fade_curve: ease_out_cubic,
    track_always: false,
    arrows: None,
    repeat: (Duration::ZERO, Duration::ZERO),
    classic: Some(&FLUENT),
    ..PLAIN
};
/// macOS's: zgx's own (`BUILT_IN`), and where scrollbars always show
/// Chrome's classic one there (`MAC_CLASSIC`).
const MACOS: Look = Look {
    classic: Some(&MAC_CLASSIC),
    ..BUILT_IN
};
/// macOS's where scrollbars always show, as Chrome draws its legacy
/// scrollbar there (`ScrollbarThemeMac`'s legacy regular values,
/// `NativeThemeMac`): a 15 track with no buttons, bordered a pixel on
/// either side across, a fully round thumb inset 3 from its place and a
/// pixel more from the inner border (8 across), at least 20 long; a press
/// on the track pages.
const MAC_CLASSIC: Look = Look {
    thumb: 8.,
    thumb_wide: 8.,
    radius: f32::INFINITY,
    track: 15.,
    min_thumb: 20.,
    fluent: true,
    mac: true,
    ..PLAIN
};
const LOOK: Look = if cfg!(windows) {
    WINDOWS
} else if cfg!(target_os = "linux") {
    GNOME
} else if cfg!(target_os = "macos") {
    MACOS
} else {
    BUILT_IN
};

/// A view's own scrollbar over the platform's look (`View::scrollbar_style`):
/// each field set replaces the platform's, the rest stay. An app's floating
/// rail, say: thin, its ends clear of a card's corners, coloured by the
/// theme's active thumb under the pointer, gone with no track.
#[derive(Clone, Default)]
pub struct ScrollbarStyle {
    /// Over the platform's look (Windows' arrow buttons and widening,
    /// GNOME's), or with `false` over zgx's own on every platform: the
    /// same bar wherever the app runs.
    pub platform: Option<bool>,
    /// The thumb's thickness.
    pub thickness: Option<f32>,
    /// Its thickness under the pointer or dragged (`thickness` if only
    /// that is set).
    pub active_thickness: Option<f32>,
    /// How thick the strip that takes the pointer is (the track).
    pub strip: Option<f32>,
    /// How far the thumb sits from the view's edge (otherwise centred
    /// across the strip).
    pub side: Option<f32>,
    /// How far the track stops short of each end, the thumb whole within
    /// it.
    pub ends: Option<f32>,
    /// How far the thumb's drawing is inset from its place at each end.
    pub inset: Option<f32>,
    /// The shortest thumb.
    pub min_thumb: Option<f32>,
    /// How long it stays once its view stops scrolling.
    pub linger: Option<Duration>,
    /// How long it fades.
    pub fade: Option<Duration>,
    /// Whether it fades in as it fades out, not at once.
    pub fade_in: Option<bool>,
    /// Its fade's curve.
    pub ease: Option<ScrollbarEase>,
    /// How long its track is, from the view's start (shorter than the view:
    /// a transcript's rail stopping above a composer over its foot).
    pub track: Option<Rc<dyn Fn() -> f32>>,
    /// While this holds it shows (what can't be seen to scroll until it is
    /// tried: a table a pointer rests on).
    pub hint: Option<Rc<dyn Fn() -> bool>>,
    /// Under the pointer or dragged, the theme's active thumb colour (not
    /// the thumb's own, brighter).
    pub active_color: Option<bool>,
    /// Whether its track is drawn.
    pub track_fill: Option<bool>,
    /// A press beside the thumb brings the thumb's middle under the pointer
    /// and drags from there (not a page).
    pub press_jumps: Option<bool>,
    /// Let go, it lingers from the last scroll, not from then.
    pub linger_from_scroll: Option<bool>,
    /// Whether a press focuses it (for its keys).
    pub focusable: Option<bool>,
    /// Shown as an overlay scrollbar even where the system always shows
    /// scrollbars.
    pub always_overlay: Option<bool>,
    /// Whether assistive technology has it, a ScrollBar whose value is the
    /// offset (`false`: an app's rail it hides, the view itself scrolling
    /// as before).
    pub accessible: Option<bool>,
}
/// A scrollbar's fade curve (`ScrollbarStyle::ease`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScrollbarEase {
    /// At an even pace.
    Linear,
    /// 1 − (1 − p)², CSS's and anime's `outQuad`.
    OutQuad,
    /// 1 − (1 − p)³.
    OutCubic,
}
impl ScrollbarStyle {
    fn over(&self, platform: Look) -> Look {
        let mut look = match self.platform {
            Some(false) => BUILT_IN,
            _ => platform,
        };
        let set = |to: &mut f32, value: Option<f32>| {
            if let Some(value) = value.filter(|v| v.is_finite() && *v >= 0.) {
                *to = value;
            }
        };
        // Its own thickness and none under the pointer: the same then.
        if self.active_thickness.is_none() {
            set(&mut look.thumb_wide, self.thickness);
        }
        set(&mut look.thumb, self.thickness);
        set(&mut look.thumb_wide, self.active_thickness);
        set(&mut look.track, self.strip);
        set(&mut look.ends, self.ends);
        // Its own ends: its thumb the share of the track between them, as
        // an app's rail draws its whole within them.
        if self.ends.is_some() {
            look.view_share = false;
        }
        set(&mut look.inset, self.inset);
        if let Some(side) = self.side.filter(|v| v.is_finite() && *v >= 0.) {
            look.side = Some(side);
        }
        if let Some(min) = self.min_thumb.filter(|v| v.is_finite() && *v >= 0.) {
            look.min_thumb = min as f64;
        }
        if let Some(linger) = self.linger {
            look.linger = linger;
        }
        if let Some(fade) = self.fade {
            look.fade = fade;
        }
        if let Some(ease) = self.ease {
            look.fade_curve = match ease {
                ScrollbarEase::Linear => linear,
                ScrollbarEase::OutQuad => ease_out_quad,
                ScrollbarEase::OutCubic => ease_out_cubic,
            };
        }
        let flag = |to: &mut bool, value: Option<bool>| {
            if let Some(value) = value {
                *to = value;
            }
        };
        flag(&mut look.fade_in, self.fade_in);
        flag(&mut look.active_token, self.active_color);
        flag(&mut look.track_fill, self.track_fill);
        flag(&mut look.press_jumps, self.press_jumps);
        flag(&mut look.linger_from_scroll, self.linger_from_scroll);
        flag(&mut look.focusable, self.focusable);
        flag(&mut look.always_overlay, self.always_overlay);
        flag(&mut look.accessible, self.accessible);
        look
    }
}

fn linear(p: f32) -> f32 {
    p.clamp(0., 1.)
}

/// An ease-out quad: 1 − (1 − p)².
fn ease_out_quad(p: f32) -> f32 {
    1. - (1. - p.clamp(0., 1.)).powi(2)
}

/// An ease-out cubic (GTK's indicator fade): 1 − (1 − p)³.
fn ease_out_cubic(p: f32) -> f32 {
    1. - (1. - p.clamp(0., 1.)).powi(3)
}

/// WinUI's widening curve, `cubic-bezier(0, 0, 0, 1)`: x = t³ and
/// y = 3t² − 2t³, so at progress `p`, t = ∛p.
fn winui_curve(p: f32) -> f32 {
    let t = p.clamp(0., 1.).cbrt();
    t * t * (3. - 2. * t)
}

/// An arrow button's step, run again while it is held.
type Step = Rc<dyn Fn()>;

/// An overlay scrollbar's showing (`Ui::set_overlay_scrollbars`).
pub(crate) struct Fade {
    /// 1 shown, 0 hidden.
    alpha: Signal<f32>,
    /// When it starts fading; `None` while it stays (held) or is hidden.
    fade_at: Cell<Option<Instant>>,
    /// Its next step: `fade_at`, then each frame of the fade.
    next: Cell<Option<Instant>>,
    /// In the document's list of fades.
    listed: Cell<bool>,
    /// How far the thumb has widened, 0 to 1 (`Look::widen`); where it is
    /// going and when that starts; and, while it moves, from where, since
    /// when, and its next step.
    widened: Signal<f32>,
    aim: Cell<Option<(f32, Instant)>>,
    moving: Cell<Option<(f32, f32, Instant)>>,
    step: Cell<Option<Instant>>,
    /// An arrow button held (`Look::repeat`): when it next steps, and the
    /// step.
    repeat: std::cell::RefCell<Option<(Instant, Step)>>,
    /// Its view's look (`ScrollbarStyle` over the platform's).
    look: Look,
    /// Fading in (`Look::fade_in`): from what, since when.
    rise: Cell<Option<(f32, Instant)>>,
    /// When its view last scrolled (`Look::linger_from_scroll`).
    scrolled_at: Cell<Option<Instant>>,
}
impl Fade {
    /// Widen (`to` 1) or narrow (0) after `delay`, unless it is there or
    /// going there already.
    fn aim(&self, to: f32, delay: Duration, now: Instant) {
        let going = match (self.moving.get(), self.aim.get()) {
            (_, Some((aimed, _))) => aimed,
            (Some((_, target, _)), None) => target,
            (None, None) => self.widened.with_untracked(|w| *w),
        };
        if going == to {
            return;
        }
        // Turned back before it started: it stays as it is.
        if self.aim.get().is_some() && self.moving.get().is_none() {
            self.aim.set(None);
            if self.widened.with_untracked(|w| *w) == to {
                return;
            }
        }
        self.aim.set(Some((to, now + delay)));
    }
    /// When its widening next steps, if it does.
    fn widen_due(&self) -> Option<Instant> {
        match (self.aim.get(), self.step.get()) {
            (Some((_, at)), Some(step)) => Some(at.min(step)),
            (aim, step) => aim.map(|(_, at)| at).or(step),
        }
    }
    /// The user scrolled its view: it shows, then lingers.
    fn show(&self, now: Instant) {
        self.scrolled_at.set(Some(now));
        self.appear(now);
        self.linger(now);
    }
    /// Under the pointer, dragged or hinted: it stays.
    fn hold(&self) {
        self.hold_at(crate::clock::now());
    }
    fn hold_at(&self, now: Instant) {
        self.appear(now);
        self.fade_at.set(None);
        self.next.set(self.rise.get().map(|_| now));
    }
    /// Fully shown, at once or fading in (`Look::fade_in`) from where it is.
    fn appear(&self, now: Instant) {
        let alpha = self.alpha.with_untracked(|alpha| *alpha);
        if !self.look.fade_in || self.look.fade.is_zero() {
            self.rise.set(None);
            self.alpha.set(1.);
        } else if alpha < 1. && self.rise.get().is_none() {
            self.rise.set(Some((alpha, now)));
            self.next.set(Some(now));
        }
    }
    /// Let go: it stays `linger`, from now or from its last scroll.
    fn linger(&self, now: Instant) {
        let at = match (self.look.linger_from_scroll, self.scrolled_at.get()) {
            (true, Some(at)) => (at + self.look.linger).max(now),
            // Never scrolled: it goes now.
            (true, None) => now,
            (false, _) => now + self.look.linger,
        };
        self.fade_at.set(Some(at));
        self.next
            .set(Some(self.rise.get().map_or(at, |_| now.min(at))));
    }
    /// Whether it shows (or is fading in, from nothing at its first step):
    /// drawn, and taking the pointer.
    fn shows(&self) -> bool {
        self.rise.get().is_some() || self.alpha.with_untracked(|alpha| *alpha > 0.)
    }
    fn hide(&self) {
        self.alpha.set(0.);
        self.rise.set(None);
        self.fade_at.set(None);
        self.next.set(None);
    }
}

/// When the next overlay scrollbar steps toward hidden. None shown, none.
pub(crate) fn next_fade(ui: &Ui) -> Option<Instant> {
    let fades = ui.scrollbar_fades().borrow();
    if fades.is_empty() {
        return None;
    }
    fades
        .iter()
        .filter_map(|fade| {
            let fade = fade.upgrade()?;
            let repeat = fade.repeat.borrow().as_ref().map(|(at, _)| *at);
            [fade.next.get(), fade.widen_due(), repeat]
                .into_iter()
                .flatten()
                .min()
        })
        .min()
}

/// Step the overlay scrollbars due by `now` toward hidden; whether any did.
pub(crate) fn advance_fades(ui: &Ui, now: Instant) -> bool {
    let fades: Vec<Rc<Fade>> = {
        let mut list = ui.scrollbar_fades().borrow_mut();
        if list.is_empty() {
            return false;
        }
        list.retain(|fade| fade.strong_count() > 0);
        list.iter().filter_map(Weak::upgrade).collect()
    };
    let mut stepped = false;
    for fade in fades {
        // An arrow button held: its step again, and again after `repeat.1`.
        let due = fade
            .repeat
            .borrow()
            .as_ref()
            .filter(|(at, _)| *at <= now)
            .map(|(_, step)| step.clone());
        if let Some(step) = due {
            step();
            if let Some((at, _)) = fade.repeat.borrow_mut().as_mut() {
                *at = now + fade.look.repeat.1;
            }
            stepped = true;
        }
        let look = fade.look;
        if let Some((_, _, duration)) = look.widen {
            stepped |= step_widening(&fade, now, duration, ui.refresh_interval());
        }
        // A step due within half a refresh of now is this frame's: a frame
        // a refresh on from the last comes a hair before its step as often
        // as after it, and would take every other step. (Each step works
        // its value out from the time, so early is no harm.)
        let slack = ui.refresh_interval() / 2;
        if fade.next.get().is_none_or(|next| next > now + slack) {
            continue;
        }
        // Fading in (`Look::fade_in`): a step a refresh, then on to its
        // linger, if it lingers.
        if let Some((from, since)) = fade.rise.get() {
            let done = now.saturating_duration_since(since).as_secs_f32() / look.fade.as_secs_f32();
            if done >= 1. {
                fade.alpha.set(1.);
                fade.rise.set(None);
                fade.next.set(fade.fade_at.get().map(|at| at.max(now)));
            } else {
                fade.alpha.set(from + (1. - from) * (look.fade_curve)(done));
                fade.next.set(Some(now + ui.refresh_interval()));
            }
            stepped = true;
            continue;
        }
        let Some(at) = fade.fade_at.get() else {
            continue;
        };
        let done = now.saturating_duration_since(at).as_secs_f32() / look.fade.as_secs_f32();
        if done >= 1. {
            fade.hide();
        } else {
            fade.alpha.set(1. - (look.fade_curve)(done));
            fade.next.set(Some(now + ui.refresh_interval()));
        }
        stepped = true;
    }
    stepped
}

/// A scrollbar's thumb along a track `length` long (its arrows or ends
/// taking `reserve` at each end) for a view showing `shown` of `total`: the
/// thumb's length (at least `min`), how far it travels, and where its
/// travel starts.
fn thumb_geometry(
    length: f64,
    shown: f64,
    total: f64,
    reserve: f64,
    min: f64,
    view_share: bool,
) -> (f64, f64, f64) {
    let room = (length - 2. * reserve).max(0.);
    // The view's share of the view less the ends (`Look::view_share`), or
    // of the room between them.
    let share = match view_share {
        true => length * shown / total.max(1.) - 2. * reserve,
        false => room * shown / total.max(1.),
    };
    let thumb = share.max(min).min(room);
    ((thumb).max(0.), (room - thumb).max(0.), reserve)
}

/// An arrow button's wash under the pointer (`SubtleFillColorSecondary`).
fn wash_kind(color: Color, radius: f32) -> NodeKind {
    NodeKind::Quad(QuadStyle {
        fill: color,
        radius,
        ..Default::default()
    })
}

/// An arrow button's caret, a triangle `width` across pointing `toward`
/// (0 up, 1 right, 2 down, 3 left), centred in a `cell` square.
fn caret(color: Color, cell: f32, toward: u8) -> NodeKind {
    let (w, h) = (6., 3.5);
    let (cx, cy) = (cell / 2., cell / 2.);
    let points = match toward {
        0 => [
            (cx - w / 2., cy + h / 2.),
            (cx + w / 2., cy + h / 2.),
            (cx, cy - h / 2.),
        ],
        2 => [
            (cx - w / 2., cy - h / 2.),
            (cx + w / 2., cy - h / 2.),
            (cx, cy + h / 2.),
        ],
        3 => [
            (cx + h / 2., cy - w / 2.),
            (cx + h / 2., cy + w / 2.),
            (cx - h / 2., cy),
        ],
        _ => [
            (cx - h / 2., cy - w / 2.),
            (cx - h / 2., cy + w / 2.),
            (cx + h / 2., cy),
        ],
    };
    let mut path = crate::canvas::Path::builder();
    path.move_to(points[0].0, points[0].1)
        .line_to(points[1].0, points[1].1)
        .line_to(points[2].0, points[2].1)
        .close();
    let mut canvas = crate::canvas::Canvas::new();
    if let Ok(path) = path.build() {
        canvas.fill(path, color);
    }
    NodeKind::Canvas(std::sync::Arc::new(canvas))
}

/// Chrome's classic Fluent scrollbar (`Look::fluent`) at device scale
/// `scale`, each part in whole device pixels as Blink sizes it: the track
/// as thick as its points rounded (`ScrollbarThickness`), at most the
/// view's `cross`; the thumb as its points rounded less a pixel where that
/// leaves an odd number around it (`ThumbThickness`); each arrow button its
/// points rounded long, or half the track where two do not fit
/// (`ButtonSize`); the thumb the view's share (`shown` of `total`) of the
/// track between them rounded, at least its least truncated
/// (`MinimumThumbLength`), placed `at` (0..1) of the rest truncated, a
/// pixel in once it has moved at all (`ThumbPosition`). Thickness, thumb
/// thickness, button length, then the thumb's start and length along
/// `length`, in points.
#[cold]
#[inline(never)]
fn fluent_parts(
    look: &Look,
    scale: f32,
    (length, cross): (f32, f32),
    (shown, total, at): (f32, f32, f32),
) -> [f32; 5] {
    // Unset (no host gave the window's scale): whole points, as at 1x.
    let scale = if scale > 0. { scale } else { 1. };
    let px = |points: f32| (points * scale).round();
    // macOS's truncated (`ScrollbarThemeMac::ScrollbarThickness`).
    let bar = match look.mac {
        true => (look.track * scale).trunc(),
        false => px(look.track),
    };
    let thickness = bar.min(px(cross)).max(0.);
    let thumb = px(look.thumb).min(thickness);
    let thumb = (thumb - (thickness - thumb).rem_euclid(2.)).max(0.);
    let length = px(length).max(0.);
    let button = px(look.arrows.unwrap_or(0.));
    let button = if length < 2. * button {
        (length / 2.).floor()
    } else {
        button
    };
    let track = length - 2. * button;
    let least = (look.min_thumb as f32 * scale).trunc();
    let thumb_length = (shown / total.max(1.) * track)
        .round()
        .max(least)
        .min(track)
        .max(0.);
    let moved = at.clamp(0., 1.) * (track - thumb_length);
    let moved = if moved > 0. && moved < 1. {
        1.
    } else {
        moved.trunc()
    };
    [
        thickness / scale,
        thumb / scale,
        button / scale,
        (button + moved) / scale,
        thumb_length / scale,
    ]
}

/// Chrome's Fluent arrow, its icon font's solid caret (Segoe Fluent Icons'
/// `CaretUpSolid8` and the rest, drawn here as the outline they show) in a
/// button `w` by `h` device pixels pointing `toward` (0 up, 1 right, 2
/// down, 3 left), at device scale `scale`: in a square 9 across at an 18
/// button, its sides' ceiling at others, centred and moved a pixel toward
/// the end it points at (`NativeThemeFluent::GetArrowRect`).
#[cold]
#[inline(never)]
fn fluent_caret(color: Color, (w, h): (f32, f32), toward: u8, scale: f32) -> NodeKind {
    let factor = w.max(h) / 18.;
    let side = (9. * factor).ceil();
    let nudge = factor.round();
    let (x, y) = ((w - side) / 2., (h - side) / 2.);
    let (x, y) = match toward {
        0 => (x, y - nudge),
        2 => (x, y + nudge),
        3 => (x - nudge, y),
        _ => (x + nudge, y),
    };
    // Its outline pointing up in a unit square (as measured from Chrome's
    // screenshots at 1, 1.5 and 2): a flat top a quarter across, sides
    // widening 0.6 to the full width, its foot's corners rounded.
    const UP: [(f32, f32); 6] = [
        (0.375, 0.13),
        (0.625, 0.13),
        (1., 0.755),
        (1., 0.81),
        (0., 0.81),
        (0., 0.755),
    ];
    let place = |(u, v): (f32, f32)| {
        let (u, v) = match toward {
            0 => (u, v),
            2 => (u, 1. - v),
            3 => (v, u),
            _ => (1. - v, u),
        };
        ((x + u * side) / scale, (y + v * side) / scale)
    };
    let p = UP.map(place);
    // Its foot, between its rounded corners.
    let [far, far_corner, near, near_corner] =
        [(0.92, 0.87), (1., 0.87), (0.08, 0.87), (0., 0.87)].map(place);
    let mut path = crate::canvas::Path::builder();
    path.move_to(p[0].0, p[0].1)
        .line_to(p[1].0, p[1].1)
        .line_to(p[2].0, p[2].1)
        .line_to(p[3].0, p[3].1)
        .quadratic_to(far_corner.0, far_corner.1, far.0, far.1)
        .line_to(near.0, near.1)
        .quadratic_to(near_corner.0, near_corner.1, p[4].0, p[4].1)
        .line_to(p[5].0, p[5].1)
        .close();
    let mut canvas = crate::canvas::Canvas::new();
    if let Ok(path) = path.build() {
        canvas.fill(path, color);
    }
    NodeKind::Canvas(std::sync::Arc::new(canvas))
}

/// Chrome's Fluent colours (`fluent_ui_color_mixer.cc`): the thumb and its
/// arrows', the same under the pointer or pressed, and the track's, light
/// or dark.
fn fluent_colors(dark: bool) -> [Color; 3] {
    match dark {
        true => [
            Color(0x9F, 0x9F, 0x9F, 255),
            Color(0xD1, 0xD1, 0xD1, 255),
            Color(0x2C, 0x2C, 0x2C, 255),
        ],
        false => [
            Color(0x8B, 0x8B, 0x8B, 255),
            Color(0x63, 0x63, 0x63, 255),
            Color(0xFC, 0xFC, 0xFC, 255),
        ],
    }
}

/// Chrome's regular Fluent arrow where its icon font isn't installed (as
/// on Linux and macOS: `NativeThemeBase::PathForArrow`, filled without
/// antialiasing) in a button `w` by `h` device pixels pointing `toward` (0
/// up, 1 right, 2 down, 3 left), at device scale `scale`: a triangle in
/// `GetArrowRect`'s square (9 at an 18 button, its sides' ceiling at
/// others, a pixel more where that centres it in whole pixels, its corner
/// floored), moved toward its end, as tall as half the square and a pixel;
/// drawn as the whole pixels whose centres it holds, a rectangle a row (a
/// column across): shapes a renderer draws as quads, with no raster made.
#[cold]
#[inline(never)]
fn fluent_triangle(color: Color, (w, h): (f32, f32), toward: u8, scale: f32) -> NodeKind {
    let mut canvas = crate::canvas::Canvas::new();
    let scale = if scale > 0. { scale } else { 1. };
    for (line, start, end) in fluent_triangle_rows((w, h), toward) {
        let (x, y, width, height) = match toward {
            0 | 2 => (start, line, end - start, 1.),
            _ => (line, start, 1., end - start),
        };
        let rect = crate::scene::Rect::new(x / scale, y / scale, width / scale, height / scale);
        canvas.fill(crate::canvas::Path::rectangle(rect), color);
    }
    NodeKind::Canvas(std::sync::Arc::new(canvas))
}

/// `fluent_triangle`'s pixels in a button `w` by `h` device pixels pointing
/// `toward`: each row's (a column's, across) line, and its first and end
/// pixel across.
fn fluent_triangle_rows((w, h): (f32, f32), toward: u8) -> Vec<(f32, f32, f32)> {
    let factor = w.max(h) / 18.;
    let side = (9. * factor).ceil();
    let side = side + (w.min(h) - side).rem_euclid(2.);
    let (x, y) = (((w - side) / 2.).floor(), ((h - side) / 2.).floor());
    let nudge = factor.round();
    let (x, y) = match toward {
        0 => (x, y - nudge),
        2 => (x, y + nudge),
        3 => (x - nudge, y),
        _ => (x + nudge, y),
    };
    // Along its axis (down for up and down, across for the others): its
    // base, its tip, and its middle across, as up and right draw them.
    let tall = (side.round() / 2.).floor() + 1.;
    let (base, tip, middle) = match toward {
        0 | 2 => {
            let base = y + side - (tall / 2.).floor() + 1.;
            (base, base - tall, x + side / 2.)
        }
        _ => {
            let base = x + (tall / 2.).floor();
            (base, base + tall, y + side / 2.)
        }
    };
    // Down and left mirror up and right about the square's middle.
    let (base, tip) = match toward {
        2 => (2. * y + side - base, 2. * y + side - tip),
        3 => (2. * x + side - base, 2. * x + side - tip),
        _ => (base, tip),
    };
    // Each edge from its nearest pixel boundary, as Skia's scan converter
    // rounds it.
    let edge = |at: f32| (at + 0.5).floor();
    let (from, to) = (base.min(tip), base.max(tip));
    let mut rows = Vec::new();
    let mut line = edge(from);
    while line < edge(to) {
        // Half its width at this row's centre.
        let half = side / 2. * (line + 0.5 - tip).abs() / tall;
        let (start, end) = (edge(middle - half), edge(middle + half));
        if end > start {
            rows.push((line, start, end));
        }
        line += 1.;
    }
    rows
}

/// Chrome's classic macOS thumb (`Look::mac`) at device scale `scale`, in
/// its place (`fluent_parts`' `parts`): inset 3 rounded at either end and
/// side, and a border's pixel more on its start side across
/// (`PaintMacScrollbarThumb`), the insets shrunk where they would leave it
/// less than 6 across or 18 along (`ConstrainInsets`). Its start across
/// and thickness, then its start and length along, in points.
#[cold]
#[inline(never)]
fn mac_thumb(scale: f32, parts: [f32; 5]) -> [f32; 4] {
    let scale = if scale > 0. { scale } else { 1. };
    let px = |points: f32| (points * scale).round();
    let (base, border) = (px(3.), scale.floor());
    // Each pair's sum kept to what leaves `min`, the far one truncated.
    let constrain = |width: f32, min: f32, near: f32, far: f32| {
        let (asked, room) = (near + far, width - min);
        if asked == 0. || asked < room {
            (near, far)
        } else if room < 0. {
            (0., 0.)
        } else {
            let far = (far * (room / asked)).trunc();
            (room - far, far)
        }
    };
    let (thickness, start, length) = (px(parts[0]), px(parts[3]), px(parts[4]));
    let (across, across_far) = constrain(thickness, px(6.), base + border, base);
    let (along, along_far) = constrain(length, px(18.), base, base);
    [
        across / scale,
        (thickness - across - across_far).max(0.) / scale,
        (start + along) / scale,
        (length - along - along_far).max(0.) / scale,
    ]
}

/// Chrome's classic macOS colours (`NativeThemeMac`): the thumb at rest
/// and under the pointer, the track, its inner border (beside the view's
/// content) and its outer one, light or dark (the dark track a gradient
/// from #2D2D2D to #2B2B2B, here its middle).
fn mac_colors(dark: bool) -> [Color; 5] {
    match dark {
        true => [
            Color(0x6B, 0x6B, 0x6B, 255),
            Color(0x93, 0x93, 0x93, 255),
            Color(0x2C, 0x2C, 0x2C, 255),
            Color(0x3D, 0x3D, 0x3D, 255),
            Color(0x51, 0x51, 0x51, 255),
        ],
        false => [
            Color(0, 0, 0, 0x3A),
            Color(0, 0, 0, 0x80),
            Color(0xFA, 0xFA, 0xFA, 255),
            Color(0xE8, 0xE8, 0xE8, 255),
            Color(0xED, 0xED, 0xED, 255),
        ],
    }
}

/// Chrome's classic macOS track (`PaintMacScrollBarTrackOrCorner`) `size`
/// across `horizontal` or not, at device scale `scale`: `fill`, its
/// `inner` border a pixel (floored) along the side toward the view's
/// content (its top, or beside the content: its right `on_left`), its
/// `outer` one along the other.
#[cold]
#[inline(never)]
fn mac_track(
    [fill, inner, outer]: [Color; 3],
    (width, height): (f32, f32),
    horizontal: bool,
    on_left: bool,
    scale: f32,
) -> NodeKind {
    let scale = if scale > 0. { scale } else { 1. };
    let border = scale.floor() / scale;
    let rect = crate::scene::Rect::new;
    let (inner_at, outer_at) = match (horizontal, on_left) {
        (true, _) => (
            rect(0., 0., width, border),
            rect(0., height - border, width, border),
        ),
        (false, false) => (
            rect(0., 0., border, height),
            rect(width - border, 0., border, height),
        ),
        (false, true) => (
            rect(width - border, 0., border, height),
            rect(0., 0., border, height),
        ),
    };
    let mut canvas = crate::canvas::Canvas::new();
    canvas.fill(
        crate::canvas::Path::rectangle(rect(0., 0., width, height)),
        fill,
    );
    canvas.fill(crate::canvas::Path::rectangle(inner_at), inner);
    canvas.fill(crate::canvas::Path::rectangle(outer_at), outer);
    NodeKind::Canvas(std::sync::Arc::new(canvas))
}

/// Start or step `fade`'s widening due by `now` (`duration` long, a step
/// each `interval`); whether it did.
fn step_widening(fade: &Fade, now: Instant, duration: Duration, interval: Duration) -> bool {
    if let Some((to, at)) = fade.aim.get()
        && at <= now
    {
        fade.aim.set(None);
        fade.moving
            .set(Some((fade.widened.with_untracked(|w| *w), to, now)));
    }
    let Some((from, to, since)) = fade.moving.get() else {
        fade.step.set(None);
        return false;
    };
    if fade.step.get().is_some_and(|step| step > now) {
        return false;
    }
    let p = now.saturating_duration_since(since).as_secs_f32() / duration.as_secs_f32();
    if p >= 1. {
        fade.widened.set(to);
        fade.moving.set(None);
        fade.step.set(None);
    } else {
        fade.widened
            .set(from + (to - from) * (fade.look.widen_curve)(p));
        fade.step.set(Some(now + interval));
    }
    true
}

/// The thumb (at rest, then emphasised) over a view whose own background
/// is `kind`'s fill, as Chrome picks macOS's overlay thumb: light (white
/// at half) where the fill's HSL lightness is at most a half, otherwise
/// dark (black at half), each 65% emphasised; `None` where the view has no
/// ground of its own (a fill not fully transparent).
fn ground_thumb(kind: &NodeKind) -> Option<[Color; 2]> {
    let fill = match kind {
        NodeKind::Rect(fill) => *fill,
        NodeKind::Quad(quad) | NodeKind::Panel { quad, .. } => quad.fill,
        _ => return None,
    };
    let Color(r, g, b, a) = fill;
    if a == 0 {
        return None;
    }
    let lightness = u16::from(r.max(g).max(b)) + u16::from(r.min(g).min(b));
    let knob = if lightness <= 255 { 255 } else { 0 };
    Some([Color(knob, knob, knob, 128), Color(knob, knob, knob, 166)])
}
/// `color` seen over a ground that wants a `knob` thumb (`ground_thumb`:
/// 255 light, 0 dark): as it is where it already is light (or dark) as
/// asked, else that knob at its own alpha.
fn against_ground(color: Color, knob: u8) -> Color {
    let Color(r, g, b, a) = color;
    let light = u16::from(r.max(g).max(b)) + u16::from(r.min(g).min(b)) > 255;
    if light == (knob == 255) {
        color
    } else {
        Color(knob, knob, knob, a)
    }
}
/// A rounded thumb of `color`, `thickness` across.
fn thumb_kind(color: Color, thickness: f32, radius: f32) -> NodeKind {
    NodeKind::Quad(QuadStyle {
        fill: color,
        radius: (thickness / 2.).min(radius),
        ..Default::default()
    })
}

pub(crate) fn mount(
    ui: &mut Ui,
    owner: NodeId,
    offset: Signal<f32>,
    size: Signal<(f32, f32)>,
    extent: Signal<f32>,
    horizontal: bool,
) {
    // Its view's own style, if it has one (`View::scrollbar_style`).
    let style = ui.take_scrollbar_style(owner);
    let style = style.as_deref();
    let look = style.map_or(LOOK, |style| style.over(LOOK));
    // Where scrollbars always show, its classic look (Windows': Chrome's
    // Fluent bar), the view's style over it too.
    let classic = look
        .classic
        .map(|classic| style.map_or(*classic, |style| style.over(*classic)));
    let overlay = ui.container(owner, Layout::Overlay, Style::default());
    // The view's own fade (`fade`) fades its rows, not its scrollbar.
    ui.scene.borrow_mut().set_outside_fade(overlay);
    // Its parts are placed by transforms from its corner, in points across
    // whichever way the view runs.
    ui.scene
        .borrow_mut()
        .set_direction(overlay, Some(crate::scene::Direction::Ltr));
    let track = ui.container(overlay, Layout::Overlay, Style::default());
    let theme = ui.theme_scope();
    let background = ui.scene.borrow_mut().append(
        track,
        NodeKind::Rect(theme.color_untracked(tok::SCROLLBAR_TRACK)),
        Style::default(),
    );
    // Its arrow buttons' carets (Windows'): decrease, increase.
    let arrows = look.arrows.or(classic.and_then(|c| c.arrows)).map(|cell| {
        let mut scene = ui.scene.borrow_mut();
        let color = Color(0, 0, 0, 0);
        let mut button = |toward| {
            // Its wash under the pointer, then its caret.
            let wash = scene.append(track, wash_kind(color, look.radius), Style::default());
            (
                wash,
                scene.append(track, caret(color, cell, toward), Style::default()),
            )
        };
        [button(0), button(2)]
    });
    // Which arrow button the pointer is on: 0 none, 1 decrease, 2 increase.
    let arrow_hover = ui.signal(0u8);
    let event_hover = arrow_hover.clone();
    let thumb = ui.scene.borrow_mut().append(
        track,
        thumb_kind(
            theme.color_untracked(tok::SCROLLBAR_THUMB),
            look.thumb,
            look.radius,
        ),
        Style::default(),
    );
    let main = move |size: (f32, f32)| if horizontal { size.0 } else { size.1 };
    // How long its arrow buttons are at each end as drawn (0 without),
    // for its events to place the thumb as the drawing does.
    let reserve = Rc::new(Cell::new(0f32));
    let event_reserve = reserve.clone();

    let event_size = size.clone();
    let event_extent = extent.clone();
    let event_offset = offset.clone();
    // How long its track is: the view's, or its own (`ScrollbarStyle::track`),
    // worked out apart from its view's scrolling.
    let track_length = style.and_then(|style| style.track.clone()).map(|length| {
        let signal = ui.signal(0_f32);
        let write = signal.clone();
        ui.bind(owner, move || {
            let length = length();
            write.set(if length.is_finite() {
                length.max(0.)
            } else {
                0.
            });
        });
        signal
    });
    let event_track = track_length.clone();
    // Shown while it holds (`ScrollbarStyle::hint`), worked out apart too.
    let hint = style.and_then(|style| style.hint.clone()).map(|hint| {
        let signal = ui.signal(false);
        let write = signal.clone();
        ui.bind(owner, move || {
            write.set(hint());
        });
        signal
    });
    // As an overlay scrollbar: shown as the user scrolls, then fading.
    let overlay_mode = match look.always_overlay {
        true => ui.signal(true),
        false => ui.overlay_scrollbars(),
    };
    let fade = Rc::new(Fade {
        alpha: ui.signal(1.),
        fade_at: Cell::new(None),
        next: Cell::new(None),
        listed: Cell::new(false),
        widened: ui.signal(0.),
        aim: Cell::new(None),
        moving: Cell::new(None),
        step: Cell::new(None),
        repeat: Default::default(),
        look,
        rise: Cell::new(None),
        scrolled_at: Cell::new(None),
    });
    let scene = ui.scene.clone();
    let focused = ui.signal(false);
    let write_focus = focused.clone();
    // Under the pointer, or dragged: the thumb widens and brightens.
    let active = ui.signal(false);
    let write_active = active.clone();
    let mut grab = None;
    let (event_fade, event_ui) = (fade.clone(), ui.downgrade());
    let event_mode = overlay_mode.clone();
    // Focusable for its keys, unless its style says not (then out of the
    // Tab order too, as an app's rail is).
    ui.on_event(track, look.focusable, move |cx| {
        if cx.phase == EventPhase::Capture {
            return;
        }
        let look = match classic {
            Some(classic) if !event_mode.with_untracked(|overlay| *overlay) => classic,
            _ => look,
        };
        if matches!(cx.event, InputEvent::Focus) {
            write_focus.set(true);
        }
        if matches!(cx.event, InputEvent::Blur) {
            write_focus.set(false);
        }
        match cx.event {
            InputEvent::PointerEnter | InputEvent::PointerMove { .. } => {
                write_active.set(true);
            }
            // A drag ended: the next move over the bar lights it again.
            InputEvent::PointerLeave if grab.is_none() => {
                write_active.set(false);
            }
            // Let go over it, it stays lit while the pointer rests there
            // (no move follows to say so); let go off it, it goes.
            InputEvent::PointerUp { x, y, .. } => {
                let over = scene.borrow().bounds(track);
                write_active.set(
                    x >= over.x
                        && x < over.x + over.width
                        && y >= over.y
                        && y < over.y + over.height,
                );
            }
            InputEvent::PointerCancel | InputEvent::Blur => {
                write_active.set(false);
            }
            _ => {}
        }
        if cx.default_prevented()
            && !matches!(
                cx.event,
                InputEvent::PointerUp { .. }
                    | InputEvent::PointerCancel
                    | InputEvent::Blur
                    | InputEvent::Focus
            )
        {
            return;
        }
        let length = main(event_size.get()) as f64;
        let total = event_extent.get() as f64;
        let limit = (total - length).max(0.);
        // Its track: the view's length, or its own.
        let along = event_track
            .as_ref()
            .map_or(length, |track| track.get() as f64);
        let reserve = event_reserve.get() as f64;
        let (thumb_length, travel, from) = thumb_geometry(
            along,
            length,
            total,
            reserve + look.ends as f64,
            look.min_thumb,
            look.view_share,
        );
        // Right to left, a horizontal bar counts from its right end.
        let rtl = horizontal && scene.borrow().direction(owner) == crate::scene::Direction::Rtl;
        let position = match cx.event {
            InputEvent::PointerDown { x, y, .. } | InputEvent::PointerMove { x, y } => {
                let bounds = scene.borrow().bounds(track);
                Some(if rtl {
                    along - (x as f64 - bounds.x as f64)
                } else if horizontal {
                    x as f64 - bounds.x as f64
                } else {
                    y as f64 - bounds.y as f64
                })
            }
            _ => None,
        };
        if position.is_some_and(|position| !position.is_finite()) {
            return;
        }
        // On which arrow button the pointer is, for its wash.
        if reserve > 0. {
            let on = match (&cx.event, position) {
                (InputEvent::PointerMove { .. }, Some(at)) if at < reserve => Some(1),
                (InputEvent::PointerMove { .. }, Some(at)) if at > along - reserve => Some(2),
                (InputEvent::PointerMove { .. }, Some(_)) | (InputEvent::PointerLeave, _) => {
                    Some(0)
                }
                _ => None,
            };
            if let Some(on) = on {
                event_hover.set(on);
            }
        }
        let before = event_offset.get() as f64;
        let next = match &cx.event {
            InputEvent::PointerDown {
                button: PointerButton::Primary,
                ..
            } if limit > 0. => {
                if look.focusable {
                    cx.focus();
                }
                let pointer = position.unwrap();
                let thumb_start = from + before / limit * travel;
                // On an arrow button: a step (as an arrow key's), again and
                // again while it is held (`Look::repeat`), each a wake.
                if reserve > 0. && (pointer < reserve || pointer > along - reserve) {
                    let step = if pointer < reserve { -40. } else { 40. };
                    if !look.repeat.0.is_zero() {
                        let (offset, size, extent) = (
                            event_offset.clone(),
                            event_size.clone(),
                            event_extent.clone(),
                        );
                        let again: Step = Rc::new(move || {
                            let length = main(size.get()) as f64;
                            let limit = (extent.get() as f64 - length).max(0.);
                            offset.set((offset.get() as f64 + step).clamp(0., limit) as f32);
                        });
                        *event_fade.repeat.borrow_mut() =
                            Some((crate::clock::now() + look.repeat.0, again));
                        if !event_fade.listed.replace(true)
                            && let Some(ui) = event_ui.upgrade()
                        {
                            ui.scrollbar_fades()
                                .borrow_mut()
                                .push(Rc::downgrade(&event_fade));
                        }
                        cx.capture_pointer();
                    }
                    Some(before + step)
                } else if pointer >= thumb_start && pointer <= thumb_start + thumb_length {
                    grab = Some(pointer - thumb_start);
                    cx.capture_pointer();
                    None
                } else if look.press_jumps {
                    // Beside it: its middle comes under the pointer, and
                    // follows it from there.
                    grab = Some(thumb_length / 2.);
                    cx.capture_pointer();
                    Some(if travel > 0. {
                        (pointer - thumb_length / 2. - from) / travel * limit
                    } else {
                        0.
                    })
                } else {
                    Some(
                        before
                            + if pointer < thumb_start {
                                -length
                            } else {
                                length
                            },
                    )
                }
            }
            InputEvent::PointerMove { .. } if grab.is_some() => Some(if travel > 0. {
                (position.unwrap() - grab.unwrap() - from) / travel * limit
            } else {
                0.
            }),
            InputEvent::PointerUp {
                button: PointerButton::Primary,
                ..
            }
            | InputEvent::PointerCancel
            | InputEvent::Blur => {
                grab = None;
                event_fade.repeat.borrow_mut().take();
                cx.release_pointer();
                None
            }
            // The wheel over the bar scrolls what it scrolls (a
            // Control-wheel zooms the window instead).
            InputEvent::Scroll {
                delta_x, delta_y, ..
            } if !crate::zoom::wheel_zooms() => {
                let delta = if rtl {
                    -*delta_x
                } else if horizontal {
                    *delta_x
                } else {
                    *delta_y
                };
                (delta.is_finite() && delta != 0.).then_some(before + delta as f64)
            }
            InputEvent::KeyDown { key, .. } => match key {
                Key::Home => Some(0.),
                Key::End => Some(limit),
                Key::PageUp => Some(before - length),
                Key::PageDown => Some(before + length),
                Key::ArrowLeft if rtl => Some(before + 40.),
                Key::ArrowRight if rtl => Some(before - 40.),
                Key::ArrowLeft | Key::ArrowUp => Some(before - 40.),
                Key::ArrowRight | Key::ArrowDown => Some(before + 40.),
                _ => None,
            },
            InputEvent::Increment => Some(before + 40.),
            InputEvent::Decrement => Some(before - 40.),
            InputEvent::SetNumericValue(value) if value.is_finite() => Some(*value),
            InputEvent::SetValue(value) => value.parse::<f64>().ok().filter(|v| v.is_finite()),
            _ => None,
        };
        if let Some(next) = next {
            event_offset.set(next.clamp(0., limit) as f32);
            cx.prevent_default();
            cx.stop_propagation();
        } else if matches!(
            cx.event,
            InputEvent::PointerDown {
                button: PointerButton::Primary,
                ..
            }
        ) {
            cx.prevent_default();
            cx.stop_propagation();
        }
    });
    let (weak, shown, mode) = (ui.downgrade(), fade.clone(), overlay_mode.clone());
    let (scrolled, held, focus) = (offset.clone(), active.clone(), focused.clone());
    let mut last = None;
    ui.bind(overlay, move || {
        // Off, this reads only the mode.
        if !mode.get() {
            if last.take().is_some() {
                shown.hold();
            }
            return;
        }
        let value = scrolled.get();
        let (pointer, focused) = (held.get(), focus.get());
        let hinted = hint.as_ref().is_some_and(|hint| hint.get());
        let Some(ui) = weak.upgrade() else {
            return;
        };
        if !shown.listed.replace(true) {
            ui.scrollbar_fades()
                .borrow_mut()
                .push(Rc::downgrade(&shown));
        }
        let now = crate::clock::now();
        // Windows': it widens a moment after the pointer arrives, narrows a
        // moment after it leaves (or a drag ends), each a wake.
        if let Some((widen, narrow, _)) = look.widen {
            match pointer {
                true => shown.aim(1., widen, now),
                false => shown.aim(0., narrow, now),
            }
        }
        match last.replace(value) {
            // Turned on: hidden until the user scrolls (or a hint holds).
            None if !hinted => shown.hide(),
            // Focused or hinted, it shows; under the pointer or dragged, it
            // stays while it shows.
            _ if focused || hinted => shown.hold_at(now),
            _ if pointer => {
                if shown.shows() {
                    shown.hold();
                }
            }
            // The user scrolled it, not the app.
            Some(before) if before != value && ui.is_dispatching() => shown.show(now),
            // Let go: it stays a moment, then fades.
            _ if shown.fade_at.get().is_none() && shown.shows() => shown.linger(now),
            _ => {}
        }
    });
    ui.retain(overlay, fade.clone());
    let weak = ui.downgrade();
    // What its Chrome-drawn parts were last drawn as (each arrow's colour,
    // device size, direction and scale; the macOS track's colours, size,
    // side and scale): a scroll moves the thumb alone, so they are made
    // again only when they change.
    type CaretKey = (Color, (f32, f32), u8, f32);
    type TrackKey = ([Color; 3], (f32, f32), bool, bool, f32);
    let drawn_carets: [Cell<Option<CaretKey>>; 2] = Default::default();
    // Each arrow button as last placed: its wash's and caret's colours,
    // size, place, direction, cell and scale.
    type ButtonKey = (Color, Color, (f32, f32), (f32, f32), u8, f32, f32);
    let placed_buttons: [Cell<Option<ButtonKey>>; 2] = Default::default();
    // Chrome's palette and borders for the look, and whether the theme
    // leaves the track's and thumb's colours to the platform, by the look
    // and the theme's revision they were found at.
    type Chromes = (Option<[Color; 3]>, Option<[Color; 2]>, bool, bool);
    type Found = ((bool, bool, u64), Chromes);
    let chromes: Cell<Option<Found>> = Cell::new(None);
    let drawn_track: Cell<Option<TrackKey>> = Cell::new(None);
    ui.bind(overlay, move || {
        let Some(mut ui) = weak.upgrade() else {
            return;
        };
        let overlay_mode = overlay_mode.get();
        let look = match classic {
            Some(classic) if !overlay_mode => classic,
            _ => look,
        };
        let alpha = if overlay_mode { fade.alpha.get() } else { 1. };
        // Fading in from nothing, it is there from its first step.
        let there = !overlay_mode || alpha > 0. || fade.rise.get().is_some();
        let (width, height) = size.get();
        let length = main((width, height));
        let total = extent.get();
        let limit = (total - length).max(0.);
        let visible = limit > 0. && length > 0. && width > 0. && height > 0.;
        if ui
            .input
            .options(track)
            .is_none_or(|options| options.disabled == visible)
        {
            ui.set_disabled(track, !visible);
        }
        let fixed = |width, height| Style {
            width: Some(width),
            height: Some(height),
            ..Default::default()
        };
        let mut scene = ui.scene.borrow_mut();
        // Right to left, a vertical bar is at the left (the start edge, as
        // browsers put it) and a horizontal thumb starts at the right.
        let rtl = scene.direction(owner) == crate::scene::Direction::Rtl;
        // Zero area lets underlying controls receive hits outside the track.
        scene.set_style(
            overlay,
            Style {
                margin: crate::scene::Insets {
                    right: width,
                    ..Default::default()
                },
                ..fixed(0., 0.)
            },
        );
        // Its track: the view's length, or its own from the view's start.
        let track_len = track_length.as_ref().map_or(length, |track| track.get());
        let cross = if horizontal { height } else { width };
        // Chrome's Fluent parts, in whole device pixels: thickness, thumb
        // thickness, button length, thumb start and length.
        let fluent = look.fluent.then(|| {
            let at = match limit > 0. {
                true => offset.get().clamp(0., limit) / limit,
                false => 0.,
            };
            fluent_parts(
                &look,
                scene.pixel_scale(),
                (track_len, cross),
                (length, total, at),
            )
        });
        let thickness = fluent.map_or(cross.min(look.track), |parts| parts[0]);
        // macOS's classic thumb, inset in its place: across its start and
        // thickness, along its start and length.
        let mac = match (look.mac, fluent) {
            (true, Some(parts)) => Some(mac_thumb(scene.pixel_scale(), parts)),
            _ => None,
        };
        // Hidden, the pointer reaches what is under it.
        let track_size = if !visible || !there {
            (0., 0.)
        } else if horizontal {
            (track_len, thickness)
        } else {
            (thickness, track_len)
        };
        scene.set_style(track, fixed(track_size.0, track_size.1));
        scene.set_style(background, fixed(track_size.0, track_size.1));
        scene.set_transform(
            track,
            if horizontal {
                Transform {
                    x: 0.,
                    y: height - thickness,
                }
            } else {
                Transform {
                    x: if rtl { 0. } else { width - thickness },
                    y: 0.,
                }
            },
        );
        // Windows' arrow buttons take their room as it widens (all of it
        // where scrollbars always show).
        let arrow_room = match (look.arrows, look.widen) {
            (Some(cell), Some(_)) if overlay_mode => cell * fade.widened.get(),
            (Some(cell), _) => cell,
            (None, _) => 0.,
        };
        let arrow_room = match fluent {
            Some(parts) => parts[2],
            None => arrow_room.min(track_len / 4.),
        };
        reserve.set(arrow_room);
        let (thumb_length, travel, from) = thumb_geometry(
            track_len as f64,
            length as f64,
            total as f64,
            (arrow_room + look.ends) as f64,
            look.min_thumb,
            look.view_share,
        );
        let (thumb_length, travel, from) = match (mac, fluent) {
            _ if !visible || !there => (0., 0., 0.),
            // Placed already, in whole device pixels.
            (Some(thumb), _) => (thumb[3], 0., thumb[2]),
            (None, Some(parts)) => (parts[4], 0., parts[3]),
            (None, None) => (thumb_length as f32, travel as f32, from as f32),
        };
        // Drawn slimmer than the track it hits in, centred across it, its
        // rounded ends inset along it.
        let active = active.get();
        // How wide: under the pointer (zgx's), or as far as it has widened
        // (Windows', always wide where scrollbars always show).
        let widened = match look.widen {
            None => f32::from(active),
            Some(_) if !overlay_mode => 1.,
            Some(_) => fade.widened.get(),
        };
        let across = match (mac, fluent) {
            (Some(thumb), _) => thumb[1],
            (None, Some(parts)) => parts[1],
            (None, None) => (look.thumb + (look.thumb_wide - look.thumb) * widened).min(thickness),
        };
        let along = if thumb_length > 0. {
            (thumb_length - 2. * look.inset).max(across)
        } else {
            0.
        };
        let drawn = if along <= 0. {
            (0., 0.)
        } else if horizontal {
            (along, across)
        } else {
            (across, along)
        };
        scene.set_style(thumb, fixed(drawn.0, drawn.1));
        let faded =
            |Color(r, g, b, a): Color, alpha: f32| Color(r, g, b, (a as f32 * alpha).round() as u8);
        // An overlay scrollbar's track shows under the pointer only (as far
        // as it has widened, Windows').
        let track_alpha = match look.widen {
            _ if !look.track_fill => 0.,
            Some(_) if overlay_mode => alpha * widened,
            _ if overlay_mode && !active => 0.,
            _ if !look.track_always => 0.,
            _ => alpha,
        };
        // Chrome's Fluent colours (thumb, under the pointer, track) for the
        // tokens the app's theme leaves to zgx or the system.
        let (track_color, thumb_color) = (
            theme.color(tok::SCROLLBAR_TRACK),
            theme.color(tok::SCROLLBAR_THUMB),
        );
        // macOS's, its track's borders after (the theme asked only for
        // these looks).
        // Kept while the theme's tokens and the look are as they were: a
        // scroll asks the theme nothing new.
        let chrome = (look.fluent, look.mac, theme.revision());
        let (palette, borders, platform_track, platform_thumb) = match chromes.get() {
            Some((at, found)) if at == chrome => found,
            _ => {
                let dark = || theme.theme_kind().is_dark();
                let (palette, borders) = match (look.fluent, look.mac) {
                    (true, true) => {
                        let [rest, on, track, inner, outer] = mac_colors(dark());
                        (Some([rest, on, track]), Some([inner, outer]))
                    }
                    (true, false) => (Some(fluent_colors(dark())), None),
                    _ => (None, None),
                };
                let found = (
                    palette,
                    borders,
                    palette.is_some() && theme.is_platform(tok::SCROLLBAR_TRACK),
                    palette.is_some() && theme.is_platform(tok::SCROLLBAR_THUMB),
                );
                chromes.set(Some((chrome, found)));
                found
            }
        };
        let track_color = match palette {
            Some([_, _, track]) if platform_track => track,
            _ => track_color,
        };
        let palette = palette.filter(|_| platform_thumb);
        match borders {
            // An app's track colour borders it too, as Chrome's does.
            Some([inner, outer]) if platform_track && track_alpha > 0. => {
                let colors = [track_color, inner, outer].map(|color| faded(color, track_alpha));
                let key = (colors, track_size, horizontal, rtl, scene.pixel_scale());
                if drawn_track.get() != Some(key) {
                    drawn_track.set(Some(key));
                    let kind = mac_track(colors, track_size, horizontal, rtl, key.4);
                    scene.set_kind(background, kind);
                }
            }
            _ => {
                drawn_track.set(None);
                scene.set_kind(background, NodeKind::Rect(faded(track_color, track_alpha)));
            }
        }
        // An overlay over its view's own ground (no track under it), light
        // or dark by that ground, where the app's theme leaves the thumb's
        // colour to zgx's.
        let ground = match (look.ground && overlay_mode).then(|| ground_thumb(scene.kind(owner))) {
            Some(Some(on)) if theme.is_built_in(tok::SCROLLBAR_THUMB) => Some(on),
            _ => None,
        };
        let thumb_color = ground.map_or(thumb_color, |[rest, _]| rest);
        // Another look's thumb, the system's (the text at some alpha), over
        // a ground of its view's own as dark as it (or as light): light over
        // a dark ground, dark over a light one, at its own alpha.
        let thumb_color = match (overlay_mode && !look.ground && palette.is_none())
            .then(|| ground_thumb(scene.kind(owner)))
        {
            Some(Some([Color(knob, ..), _])) if theme.is_platform(tok::SCROLLBAR_THUMB) => {
                against_ground(thumb_color, knob)
            }
            _ => thumb_color,
        };
        let thumb_color = palette.map_or(thumb_color, |[rest, _, _]| rest);
        let color = if let Some([rest, on, _]) = palette {
            // Chrome's: darker under the pointer or dragged, focused or not.
            if active { on } else { rest }
        } else if focused.get() || (active && look.active_token) {
            ground.map_or_else(|| theme.color(tok::SCROLLBAR_THUMB_ACTIVE), |[_, on]| on)
        } else if active && look.brighten != 1. {
            // Brighter: the colour's alpha raised (`Look::brighten`).
            let Color(r, g, b, a) = thumb_color;
            Color(r, g, b, (a as f32 * look.brighten).min(255.) as u8)
        } else {
            thumb_color
        };
        scene.set_kind(thumb, thumb_kind(faded(color, alpha), across, look.radius));
        let value = offset.get().clamp(0., limit);
        let position = if limit > 0. {
            from + (value as f64 / limit as f64 * travel as f64) as f32
        } else {
            from
        };
        let position = if rtl && horizontal {
            track_len - thumb_length - position
        } else {
            position
        };
        // Its carets, shown as it widens, in the thumb's colour: the
        // decrease one at its start (right to left, a horizontal bar's at
        // its right), each pointing that way.
        if let (Some(cell), Some([(decrease_wash, decrease), (increase_wash, increase)])) =
            (look.arrows, arrows)
        {
            let hovered = arrow_hover.get();
            let strength = if arrow_room > 0. && visible && there {
                // Windows' grow in as it widens; Chrome's are whole.
                alpha * fluent.map_or(arrow_room / cell, |_| 1.)
            } else {
                0.
            };
            let shown = faded(thumb_color, strength);
            let (start, end) = if horizontal {
                if rtl { (1, 3) } else { (3, 1) }
            } else {
                (0, 2)
            };
            // Square buttons centred across the track, or Chrome's Fluent
            // ones as thick as it.
            let (across, cell, (long, thick)) = match fluent {
                Some(_) => (0., arrow_room, (arrow_room, thickness)),
                None => ((thickness - cell) / 2., cell, (cell, cell)),
            };
            let (w, h) = match horizontal {
                true => (long, thick),
                false => (thick, long),
            };
            let (first, last) = match rtl && horizontal {
                true => (track_len - cell, 0.),
                false => (0., track_len - cell),
            };
            for (wash, node, toward, at, which) in [
                (decrease_wash, decrease, start, first, 1),
                (increase_wash, increase, end, last, 2),
            ] {
                let size = match strength > 0. {
                    true => (w, h),
                    false => (0., 0.),
                };
                // Under the pointer: a wash (the text at 5%), its caret in
                // the secondary text's colour
                // (`ScrollBarButtonArrowForegroundPointerOver`); Chrome's
                // Fluent caret darker, on the track's colour.
                let (wash_color, caret_color) = match (hovered == which && size.0 > 0., palette) {
                    (true, Some([_, on, _])) => (Color(0, 0, 0, 0), faded(on, strength)),
                    (true, None) => (
                        faded(theme.color(tok::TEXT_PRIMARY), 0.05 * strength),
                        faded(theme.color(tok::TEXT_SECONDARY), strength),
                    ),
                    (false, _) => (Color(0, 0, 0, 0), shown),
                };
                let place = match horizontal {
                    true => (at, across),
                    false => (across, at),
                };
                // Unset: whole points, as `fluent_parts` takes it.
                let scale = scene.pixel_scale();
                let scale = if scale > 0. { scale } else { 1. };
                // As it was: a scroll moves the thumb alone.
                let button = (wash_color, caret_color, size, place, toward, cell, scale);
                let placed = &placed_buttons[usize::from(which == 2)];
                if placed.get() == Some(button) {
                    continue;
                }
                placed.set(Some(button));
                let place = Transform {
                    x: place.0,
                    y: place.1,
                };
                // A wash with no colour takes no room in the frame's walks.
                let washed = match wash_color.3 > 0 {
                    true => size,
                    false => (0., 0.),
                };
                scene.set_style(wash, fixed(washed.0, washed.1));
                scene.set_kind(wash, wash_kind(wash_color, look.radius));
                scene.set_transform(wash, place);
                scene.set_style(node, fixed(size.0, size.1));
                let drawn = &drawn_carets[usize::from(which == 2)];
                match fluent {
                    Some(_) => {
                        let device = ((size.0 * scale).round(), (size.1 * scale).round());
                        let key = (caret_color, device, toward, scale);
                        if drawn.get() != Some(key) {
                            drawn.set(Some(key));
                            // Its icon font's caret on Windows (Segoe
                            // Fluent Icons), elsewhere Chrome's triangle.
                            let kind = match cfg!(windows) {
                                true => fluent_caret(caret_color, device, toward, scale),
                                false => fluent_triangle(caret_color, device, toward, scale),
                            };
                            scene.set_kind(node, kind);
                        }
                    }
                    None => {
                        drawn.set(None);
                        scene.set_kind(node, caret(caret_color, cell, toward));
                    }
                }
                scene.set_transform(node, place);
            }
        }
        // Centred across the track, which sits `margin` in from the edge, or
        // `side` from the view's edge (its right, or its left right to left;
        // a horizontal one's foot).
        let side = match look.side {
            // macOS's classic, from its track's start across.
            _ if mac.is_some() => mac.map_or(0., |thumb| thumb[0]),
            Some(side) if !horizontal && rtl => side,
            Some(side) => thickness - side - across,
            None => (thickness - look.margin * 2. - across) / 2. + look.margin,
        };
        let (start, side) = (position + look.inset, side.max(0.));
        scene.set_transform(
            thumb,
            if horizontal {
                Transform { x: start, y: side }
            } else {
                Transform { x: side, y: start }
            },
        );
        drop(scene);
        if visible && look.accessible {
            let mut semantic = SemanticNode::new(
                Role::ScrollBar,
                if horizontal {
                    "Horizontal scrollbar"
                } else {
                    "Vertical scrollbar"
                },
            );
            semantic.scroll_axis = Some(if horizontal {
                ScrollAxis::Horizontal
            } else {
                ScrollAxis::Vertical
            });
            semantic.min = Some(0.);
            semantic.max = Some(limit as f64);
            semantic.numeric_value = Some(value as f64);
            ui.semantics.borrow_mut().set(track, semantic);
        } else {
            ui.semantics.borrow_mut().remove(track);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::{
        FLUENT, MAC_CLASSIC, fluent_parts, fluent_triangle, fluent_triangle_rows, mac_thumb,
    };
    use crate::scene::{Color, NodeKind};

    /// The rows (a column's, across) a triangle fills: each its first pixel
    /// and how many, in device pixels.
    fn triangle_rows(button: (f32, f32), toward: u8, scale: f32) -> Vec<(f32, f32, f32)> {
        let NodeKind::Canvas(canvas) = fluent_triangle(Color(0, 0, 0, 255), button, toward, scale)
        else {
            panic!("a canvas");
        };
        let rows = fluent_triangle_rows(button, toward);
        // A rectangle a row, placed in points.
        assert_eq!(canvas.commands().len(), rows.len());
        for (draw, &(line, start, end)) in canvas.commands().iter().zip(&rows) {
            let crate::canvas::Draw::Fill { path, .. } = draw else {
                panic!("fills");
            };
            let Some(crate::canvas::Shape::Rect { rect, .. }) = path.shape() else {
                panic!("rectangles");
            };
            let (along, across) = match toward {
                0 | 2 => (rect.y, rect.x),
                _ => (rect.x, rect.y),
            };
            assert_eq!(
                ((along * scale).round(), (across * scale).round()),
                (line, start)
            );
            let _ = end;
        }
        rows.into_iter()
            .map(|(line, start, end)| (line, start, end - start))
            .collect()
    }

    /// Chrome's Fluent arrows where its icon font is missing, as its Linux
    /// screenshots show them (Chrome 158, `scrollbars_classic`): an up arrow
    /// in a 15 by 18 button, rows 6 to 10 from 1 to 9 pixels wide; at 2x
    /// (30 by 36) rows 12 to 20 from 2 to 18; the down arrow on the same
    /// rows of its button, mirrored; a right arrow in an 18 by 15 button,
    /// columns 7 to 11.
    #[test]
    fn fluent_triangles_fill_chromes_pixels() {
        let up = triangle_rows((15., 18.), 0, 1.);
        assert_eq!(
            up,
            [
                (6., 7., 1.),
                (7., 6., 3.),
                (8., 5., 5.),
                (9., 4., 7.),
                (10., 3., 9.)
            ]
        );
        let down = triangle_rows((15., 18.), 2, 1.);
        assert_eq!(
            down,
            [
                (6., 3., 9.),
                (7., 4., 7.),
                (8., 5., 5.),
                (9., 6., 3.),
                (10., 7., 1.)
            ]
        );
        let up_2x = triangle_rows((30., 36.), 0, 2.);
        assert_eq!(up_2x.len(), 9);
        assert_eq!(up_2x[0], (12., 14., 2.));
        assert_eq!(up_2x[8], (20., 6., 18.));
        let right = triangle_rows((18., 15.), 1, 1.);
        assert_eq!(right.first(), Some(&(7., 3., 9.)));
        assert_eq!(right.last(), Some(&(11., 7., 1.)));
    }

    /// Chrome's classic macOS thumb in its place: inset 3 rounded and a
    /// border's pixel (floored) across, 3 along, kept at least 18 long.
    #[test]
    fn mac_thumbs_inset_as_chromes() {
        let parts = |scale| fluent_parts(&MAC_CLASSIC, scale, (100., 100.), (100., 400., 0.));
        // 1x: 15 across, 25 along at the start.
        assert_eq!(mac_thumb(1., parts(1.)), [4., 8., 3., 19.]);
        // 2x: 30 across, 50 along; inset 6 and 2.
        assert_eq!(mac_thumb(2., parts(2.)), [4., 8., 3., 19.]);
        // 1.5x: 22 across (15 truncated), inset 5 and 1.
        let [across, thick, _, _] = mac_thumb(1.5, parts(1.5));
        assert_eq!((across * 1.5, thick * 1.5), (6., 11.));
        // A thumb 20 long keeps 18 of it, its insets 1 and 1.
        let short = fluent_parts(&MAC_CLASSIC, 1., (100., 100.), (10., 400., 0.));
        assert_eq!(short[4], 20.);
        assert_eq!(mac_thumb(1., short)[2..], [1., 18.]);
    }

    /// No window scale given (a scene no host has set): its parts in whole
    /// points, as at 1x, not none.
    #[test]
    fn fluent_parts_with_no_scale_are_in_points() {
        let parts = |scale| fluent_parts(&FLUENT, scale, (64., 112.), (64., 400., 0.5));
        assert_eq!(parts(0.), parts(1.));
        assert_eq!(parts(0.), [15., 9., 18., 23., 17.]);
    }

    /// Chrome's classic Fluent scrollbar's parts as its Windows screenshots
    /// show them (Chrome 157, `scrollbars_classic`), in device pixels: a
    /// 120 view showing 120 of 400 at its middle, then 900 of its 1200 down,
    /// and a 100 one across showing 100 of 400 scrolled 140.
    #[test]
    fn fluent_parts_land_where_chromes_do() {
        let device = |scale: f32, view: (f32, f32), at: f32| {
            fluent_parts(&FLUENT, scale, (view.0, 100.), (view.0, view.1, at))
                .map(|points| points * scale)
        };
        // Thickness, thumb thickness, button, thumb start, thumb length.
        assert_eq!(device(1., (120., 400.), 0.5), [15., 9., 18., 47., 25.]);
        assert_eq!(device(1.5, (120., 400.), 0.5), [23., 13., 27., 71., 38.]);
        assert_eq!(device(2., (120., 400.), 0.5), [30., 18., 36., 95., 50.]);
        // Its least thumb, near its end.
        assert_eq!(device(1., (120., 1200.), 900. / 1080.)[3..], [73., 17.]);
        assert_eq!(device(2., (120., 1200.), 900. / 1080.)[3..], [147., 34.]);
        // Across: a 100 track.
        assert_eq!(device(1., (100., 400.), 140. / 300.)[3..], [39., 17.]);
        assert_eq!(device(1.5, (100., 400.), 140. / 300.)[3..], [60., 25.]);
        assert_eq!(device(2., (100., 400.), 140. / 300.)[3..], [79., 34.]);
        // Too short for two buttons, each half of it, and no thumb.
        assert_eq!(device(1., (30., 400.), 0.)[2..], [15., 15., 0.]);
    }
}
