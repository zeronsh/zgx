//! The VM's interrupt, called by Luau at every loop back edge and call while
//! it is set: the script time budget, and garbage collected near the memory
//! limit.
//!
//! It is set only when there is something to do. A watchdog thread sets it
//! once a call's wall time passes its budget (`Alarm::due`), and the VM's
//! allocator once it holds more than halfway to its limit (`collect_at`,
//! through vendored mlua's `set_memory_alarm`). Until then a script loop
//! runs with no hook at all: with one counting every back edge (38
//! instructions, against a floor of 91 an iteration), a filter over a mail
//! app's 4,000 messages spent a tenth of its time in it. Set, the hook
//! counts in the Lua thread and checks at one call in 64, as it always did;
//! with nothing left to do (no budget passed, nothing to collect) it clears
//! itself.
//!
//! Setting the interrupt from the watchdog thread while the VM runs is what
//! Luau's `lua_Callbacks` documents as safe ("interrupt is safe to set from
//! an arbitrary thread"): the VM reads the slot afresh at every safepoint,
//! and a pointer-sized aligned store is atomic on every platform Luau
//! supports. Every write here is an atomic store to the slot (`Alarm::set`),
//! and the watchdog writes only under its lock, which a VM going away takes
//! before mlua clears the slot as it closes (`Installed::drop`).
//!
//! The watchdog costs nothing while no script runs: it sleeps until the
//! earliest call's budget passes and parks with no call running, woken only
//! by a call due before it would wake (`Watchdog::wake_by`). It hears of
//! outermost calls alone: an outermost call's start is an atomic store and
//! load, its end a store, and a burst of short calls wakes it about once a
//! budget. Nested calls and work off the clock only move the budget's end
//! later, so the interrupt may be set early, which only checks it sooner.
//! The budget itself is checked as before (`Deadline::exceeded`, the CPU
//! time from a reading up to 1 ms old), from the moment its wall time
//! passes: a runaway is stopped within its budget plus the watchdog's
//! wake-up and 64 interrupts.
//!
//! The watchdog sets a call's interrupt once, marking its due time fired
//! (`FIRED`), and sleeps on to the next call due. The interrupt then stays
//! set until the call ends: the check clears it only while the call's due
//! time is not marked, and looks again after clearing it, so a watchdog
//! marking the call meanwhile either is seen or sets it after the clearing
//! (all sequentially consistent, `check`).
//!
//! It is one of the crate's unsafe uses of Luau's C API, with
//! `data::sort_by_keys` and `value`'s table conversions. How a Luau error
//! leaves Rust frames, which all of them rely on: Luau is built as C++ with
//! exceptions (`luau0-src` leaves `LUA_USE_LONGJMP` unset), and mlua
//! declares its C API `extern "C-unwind"`, so an error (`lua_error`, a
//! failed allocation) is a C++ exception that unwinds through Rust frames
//! running their drops, to the `lua_pcall` that every script call and
//! `Lua::exec_raw` closure runs inside. A Rust panic must not reach Luau's
//! frames: it would unwind past `lua_pcall` without restoring the VM's call
//! state.
// The watchdog's thread, and what it alone runs, are not built for the
// browser, which has no threads (`Interrupts::publish`).
#![cfg_attr(target_arch = "wasm32", allow(dead_code))]
use crate::Deadline;
use crate::time::Instant;
use mlua::{Lua, ffi};
use std::{
    cell::{Cell, RefCell},
    ffi::{c_int, c_void},
    rc::{Rc, Weak},
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicPtr, AtomicU64, Ordering},
    },
    time::Duration,
};

/// Luau's interrupt slot as Rust writes it: the same size and alignment as
/// the function pointer it holds (`lua_Callbacks::interrupt`).
type Slot = AtomicPtr<c_void>;
const _: () = assert!(
    size_of::<Slot>()
        == size_of::<Option<unsafe extern "C-unwind" fn(*mut ffi::lua_State, c_int)>>()
        && align_of::<Slot>()
            == align_of::<Option<unsafe extern "C-unwind" fn(*mut ffi::lua_State, c_int)>>()
);

/// What a VM's interrupt checks.
pub(crate) struct Watch {
    /// The running call's time budget, if any (`Vm::guard`); `None` when the
    /// VM has no time budget configured.
    deadline: Option<Rc<Cell<Option<Deadline>>>>,
    /// The VM's main thread, for its memory alarm.
    main: *mut ffi::lua_State,
    /// The VM is still watched: `Installed` has not dropped, so `main` is
    /// alive and its memory alarm may point here.
    alive: Cell<bool>,
    /// Shared with the watchdog: the slot and the running call's due time.
    alarm: Arc<Alarm>,
    /// The VM's memory limit in bytes (0: none): less, for a metered script,
    /// what its states hold (`meter`).
    limit: Cell<usize>,
    /// What was live at the last collection.
    live: Cell<usize>,
    /// Collect once the VM holds this much: halfway from what was live at
    /// the last collection to the limit. Luau collects as the VM allocates,
    /// but builtins such as `table.clone` allocate without giving the
    /// collector a turn, and a loop of them between host calls would fill
    /// the VM with garbage until the limit failed the script.
    collect_at: Cell<usize>,
    /// The allocator passed its alarm (`on_memory`): at `collect_at`, or past
    /// `GC_TIGHT_FROM` with the collector's goal Luau's own. The interrupt
    /// looks at its next check.
    collect: Cell<bool>,
    /// The collector's goal past `GC_TIGHT_FROM`, if the host asked for one
    /// (`ScriptHost::large_heap_goal`): with none, nothing here changes it.
    large_goal: Option<c_int>,
    /// Whether the collector's goal is `large_goal` (`steer_goal`).
    tight: Cell<bool>,
    /// Whether the alarm set is the line where the goal tightens, rather than
    /// `collect_at`: what the interrupt does when it goes. Told by what the
    /// alarm was set for, not by measuring again: the allocator's count and
    /// the collector's differ, and one just past the line by the first may be
    /// just short of it by the second.
    alarm_tightens: Cell<bool>,
}
/// `LUA_GCSETGOAL`, in percent: Luau's own.
pub(crate) const GC_GOAL_DEFAULT: c_int = 200;
/// The heap past which the collector's goal is a host's large-heap goal
/// (`ScriptHost::large_heap_goal`); it goes back below three quarters of
/// this.
pub(crate) const GC_TIGHT_FROM: usize = 32 << 20;
/// The goal to set for a heap of `used` bytes, if it changes: `large` past
/// `GC_TIGHT_FROM`, Luau's own again only below three quarters of it, so a
/// heap near the line doesn't switch back and forth.
pub(crate) fn collector_goal_for(used: usize, tight: bool, large: c_int) -> Option<c_int> {
    match tight {
        false if used > GC_TIGHT_FROM => Some(large),
        true if used < GC_TIGHT_FROM * 3 / 4 => Some(GC_GOAL_DEFAULT),
        _ => None,
    }
}
impl Watch {
    /// The VM may hold `limit` from now: it collects halfway there.
    pub(crate) fn set_limit(&self, limit: usize) {
        let live = self.live.get();
        self.limit.set(limit);
        self.collect_at.set(live + limit.saturating_sub(live) / 2);
        self.set_memory_alarm();
    }
    /// The collector's goal for a heap of `used` bytes, set on `state` (the
    /// VM's, between instructions or between calls) if it changes. The goal
    /// is read only as a collection cycle ends, so it is set as the heap
    /// crosses the line (the allocator's alarm) or settles after a
    /// collection, not at every call.
    ///
    /// # Safety
    ///
    /// `state` is a thread of this watch's VM, on its thread, not allocating.
    pub(crate) unsafe fn steer_goal(&self, state: *mut ffi::lua_State, used: usize) {
        let Some(large) = self.large_goal else {
            return;
        };
        if let Some(goal) = collector_goal_for(used, self.tight.get(), large) {
            // SAFETY: as this function's.
            unsafe { self.set_goal(state, goal) };
        }
    }
    /// The collector's goal `goal`, on `state`.
    ///
    /// # Safety
    ///
    /// As for `steer_goal`.
    unsafe fn set_goal(&self, state: *mut ffi::lua_State, goal: c_int) {
        self.tight.set(goal != GC_GOAL_DEFAULT);
        // SAFETY: sets a field of the VM's global state: no allocation, no
        // error.
        unsafe { ffi::lua_gc(state, ffi::LUA_GCSETGOAL, goal) };
    }
    /// The allocator's alarm: at `collect_at` if there is a limit, and past
    /// `GC_TIGHT_FROM` while the goal is Luau's own; the lower of the two.
    fn set_memory_alarm(&self) {
        // A watch kept past its VM (by a meter) sets nothing.
        if !self.alive.get() {
            return;
        }
        let collect = (self.limit.get() > 0).then_some(self.collect_at.get());
        let tighten = (self.large_goal.is_some() && !self.tight.get()).then_some(GC_TIGHT_FROM);
        let at = match (collect, tighten) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        };
        self.alarm_tightens
            .set(tighten.is_some() && at == tighten && collect.is_none_or(|c| c > GC_TIGHT_FROM));
        let alarm = at.map(|_| mlua::MemoryAlarm {
            call: on_memory,
            data: std::ptr::from_ref(self).cast(),
        });
        // SAFETY: `main` is the VM's main thread, alive while `alive` is:
        // `Installed` clears it as it drops, before the VM goes. Called on
        // its thread, never while it allocates. `data` points at this
        // watch, which the alarm outlives only by never being called: it is
        // set again, or the VM goes, before the watch does (`Installed`
        // owns it, and clears the alarm as it drops).
        unsafe { mlua::set_memory_alarm(self.main, at.unwrap_or(0), alarm) };
    }
}

/// The allocator's alarm (`Watch::set_memory_alarm`): look at the next
/// interrupt.
/// It runs inside an allocation: it only marks the watch and sets the slot.
///
/// # Safety
///
/// `data` is the `Watch` that set the alarm (`Watch::set_memory_alarm`),
/// alive while the alarm is set; called on the VM's thread.
unsafe fn on_memory(data: *const c_void) {
    // SAFETY: as above.
    let watch = unsafe { &*data.cast::<Watch>() };
    watch.collect.set(true);
    // The line where the goal tightens: for the call's end (`publish`), the
    // interrupt left as it is; `collect_at`: for the interrupt's next check.
    if !watch.alarm_tightens.get() {
        watch.alarm.set_hook(Hook::Memory);
    }
}

/// A VM's alarm, shared with the watchdog thread.
pub(crate) struct Alarm {
    /// Luau's interrupt slot in the VM's global state; null once the VM is
    /// going (`Installed::drop`, under the watchdog's lock).
    slot: AtomicPtr<Slot>,
    /// When the running call's wall time passes its budget, in nanoseconds
    /// from `epoch`, with `FIRED` once the watchdog has set the interrupt
    /// for it; 0 while no call runs.
    due: AtomicU64,
    /// When the watchdog last set the interrupt (nanoseconds from `epoch`):
    /// how late it woke, for a stopped call's account (`BudgetStop`).
    fired_at: AtomicU64,
}
/// Marks a due time the watchdog has set the interrupt for (`Alarm::due`;
/// nanoseconds from `epoch` reach it after 292 years).
const FIRED: u64 = 1 << 63;
/// Which interrupt hook function is installed in a VM's `lua_Callbacks::interrupt` slot.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Hook {
    Off,
    Normal,
    /// Installed on the VM whose allocator's memory alarm fired. On the
    /// desktop its next safepoint collects: one in 64 let a loop making
    /// megabytes of garbage a call reach the limit before it collected. In
    /// the browser its next 64-safepoint check does, without waiting on the
    /// thread's time-budget stride and without affecting any other VM on the
    /// same thread.
    Memory,
}
impl Alarm {
    /// The watchdog set the interrupt for the running call: it stays set.
    fn fired(&self) -> bool {
        self.due.load(Ordering::SeqCst) & FIRED != 0
    }
    /// Set the interrupt (or clear it): an atomic store, as Luau allows
    /// from any thread.
    fn set(&self, on: bool) {
        self.set_hook(if on { Hook::Normal } else { Hook::Off });
    }
    /// Install `hook` in this VM's interrupt slot: an atomic store, as Luau
    /// allows from any thread.
    fn set_hook(&self, hook: Hook) {
        let slot = self.slot.load(Ordering::Acquire);
        if slot.is_null() {
            return;
        }
        let ptr = match hook {
            Hook::Off => std::ptr::null_mut(),
            Hook::Normal => {
                interrupt as unsafe extern "C-unwind" fn(*mut ffi::lua_State, c_int) as *mut c_void
            }
            Hook::Memory => {
                interrupt_memory as unsafe extern "C-unwind" fn(*mut ffi::lua_State, c_int)
                    as *mut c_void
            }
        };
        // SAFETY: `slot` points at the interrupt slot of a VM that is alive:
        // it is nulled before the VM goes, under the watchdog's lock, which
        // the watchdog holds while it sets the slot; the VM's own thread
        // sets it only while the VM is alive. (Already so, left alone: a
        // store to the VM's callbacks is not free, and calls end often.)
        // The load too is sequentially consistent with `Alarm::due`, for
        // `check`'s clearing: the watchdog's, after its mark, sees a
        // clearing ordered before the mark rather than the hook it cleared.
        let slot = unsafe { &*slot };
        if slot.load(Ordering::SeqCst) != ptr {
            slot.store(ptr, Ordering::SeqCst);
        }
    }
}

/// When the watchdog's clock started: due times count from here.
fn epoch() -> Instant {
    static EPOCH: OnceLock<Instant> = OnceLock::new();
    *EPOCH.get_or_init(Instant::now)
}
/// `at` in nanoseconds from `epoch` (at least 1: 0 is no call; below `FIRED`
/// so a huge budget never masquerades as a fired alarm).
#[inline]
fn nanos(at: Instant) -> u64 {
    let since = at.saturating_duration_since(epoch());
    since
        .as_secs()
        .saturating_mul(1_000_000_000)
        .saturating_add(u64::from(since.subsec_nanos()))
        .clamp(1, FIRED - 1)
}

/// The thread that sets the interrupt of VMs whose call ran past its wall
/// budget, one for the process.
struct Watchdog {
    alarms: Mutex<Vec<std::sync::Weak<Alarm>>>,
    /// Its thread, set once it is spawned (until then, it has not parked).
    thread: OnceLock<std::thread::Thread>,
    /// When it next wakes by itself (nanoseconds from `epoch`; `u64::MAX`
    /// while parked for good): a call due before then wakes it.
    sleep_until: AtomicU64,
    /// How many times it has woken (tests: an idle app wakes it no more).
    #[cfg(test)]
    wakes: AtomicU64,
}
/// How long before a call's budget passes the watchdog sets its interrupt:
/// a thread's timed wake-up can come late by a few milliseconds (the system
/// coalesces timers), and the check then stops the script as soon as its
/// budget is spent. Only a call running almost its whole budget runs its
/// last moments with the interrupt set.
const EARLY: u64 = 5_000_000;
/// In the browser, how many interrupt checks one in looks at most
/// (`check`): where safepoints are quick.
#[cfg(target_arch = "wasm32")]
const WASM_CHECK_EVERY: u32 = 1024;
/// In the browser, how many safepoints into a call its first look comes at
/// most, where its budget starts (`Deadline::lazy`): most calls (a row's
/// text and style functions) end first and read no clock. Fewer where the
/// thread's looks came slowly (`WasmLooks::first`), so slow safepoints (a
/// Rust call, a long `string.rep`) don't hold a runaway call long before it.
#[cfg(target_arch = "wasm32")]
const WASM_FIRST_LOOK: u32 = 256;
/// In the browser, the stride after a call's first look: short, as nothing
/// is known yet of how long its safepoints take (`pace` lengthens it).
#[cfg(target_arch = "wasm32")]
const WASM_SECOND_LOOK: u32 = 16;
/// In the browser, the time between looks the stride is paced to (`pace`):
/// a runaway call is stopped about this long past its budget, however long
/// its safepoints take.
#[cfg(target_arch = "wasm32")]
const WASM_LOOK_GAP: Duration = Duration::from_millis(1);
/// In the browser, a call found out of time: every check looks until the
/// next call starts (`check`).
#[cfg(any(target_arch = "wasm32", test))]
const OUT_OF_TIME: u32 = u32::MAX;
/// In the browser, advance the time-budget check counter and report whether
/// this 64-safepoint check should inspect the clock.
#[cfg(any(target_arch = "wasm32", test))]
fn wasm_should_check_time(checks: &Cell<u32>, stride: u32) -> bool {
    match checks.get() {
        OUT_OF_TIME => true,
        n => {
            let next = n + 1;
            checks.set(if next >= stride { 0 } else { next });
            n == 0
        }
    }
}
/// Snapshot of the browser's time-check pacing state across a suspended
/// parent alarm, so returning from an unbudgeted nested call preserves check
/// progress, stride, and any `OUT_OF_TIME` state without resetting the first
/// look.
#[cfg(any(target_arch = "wasm32", test))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct WasmLooksState {
    checks: u32,
    stride: u32,
    first: u32,
    looked: Option<Instant>,
    call_first: u32,
}
/// In the browser, how the thread's checks look (`check`), set afresh as
/// each call starts (`Interrupts::publish`).
#[cfg(any(target_arch = "wasm32", test))]
struct WasmLooks {
    /// Checks since the last that looked, or `OUT_OF_TIME`.
    checks: Cell<u32>,
    /// One check in how many looks (`pace`).
    stride: Cell<u32>,
    /// How many safepoints into the next call its first look comes: cut to
    /// a stride `pace` made shorter, and doubled as each call starts, up to
    /// `WASM_FIRST_LOOK`.
    first: Cell<u32>,
    /// When the call's checks last looked, if they have.
    looked: Cell<Option<Instant>>,
    /// How many safepoints into this call its first look was (`first`, as
    /// it was when the call started).
    call_first: Cell<u32>,
}
#[cfg(any(target_arch = "wasm32", test))]
impl WasmLooks {
    fn should_check_time(&self) -> bool {
        wasm_should_check_time(&self.checks, self.stride.get())
    }
    fn save(&self) -> WasmLooksState {
        WasmLooksState {
            checks: self.checks.get(),
            stride: self.stride.get(),
            first: self.first.get(),
            looked: self.looked.get(),
            call_first: self.call_first.get(),
        }
    }
    fn restore_shifted(&self, state: WasmLooksState, paused: Duration) {
        self.checks.set(state.checks);
        self.stride.set(state.stride);
        self.first.set(state.first);
        self.looked.set(
            state
                .looked
                .map(|looked| looked.checked_add(paused).unwrap_or(looked)),
        );
        self.call_first.set(state.call_first);
    }
}
/// How a nested guarded call restores its parent's alarm on exit.
#[derive(Clone, Copy)]
pub(crate) enum AlarmRestore {
    /// The nested call left the parent's alarm untouched.
    Unchanged,
    /// The nested call advanced the parent's alarm to an earlier deadline.
    Advanced,
    /// The nested call suspended the parent's time alarm: on native, records
    /// whether the parent had already fired (and its firing timestamp) so
    /// restoration re-arms the hook synchronously without waiting for another
    /// watchdog scan; on wasm32, carries the parent's saved pacing state so
    /// check progress and `OUT_OF_TIME` survive across unbudgeted callbacks.
    Suspended {
        #[cfg(not(target_arch = "wasm32"))]
        fired_at: Option<u64>,
        #[cfg(target_arch = "wasm32")]
        looks: WasmLooksState,
    },
}
/// In the browser, how the looks went for the last call stopped for its
/// time (`last_looks`): what a test of the stop's promptness reads, as time
/// alone (wall time, here) also counts what the machine took from the page.
#[cfg(target_arch = "wasm32")]
#[derive(Clone, Copy, Debug)]
pub struct WasmStopLooks {
    /// The time between the look that stopped it and the one before.
    pub gap: Duration,
    /// The safepoints between those two looks.
    pub stride: u32,
    /// How many safepoints into the call its first look was.
    pub first: u32,
}
#[cfg(target_arch = "wasm32")]
thread_local! {
    static WASM_STOP_LOOKS: Cell<Option<WasmStopLooks>> = const { Cell::new(None) };
}
/// The looks of the last call stopped for its time on this thread.
#[cfg(target_arch = "wasm32")]
pub(crate) fn last_looks() -> Option<WasmStopLooks> {
    WASM_STOP_LOOKS.with(Cell::get)
}
#[cfg(target_arch = "wasm32")]
thread_local! {
    static WASM_LOOKS: WasmLooks = const {
        WasmLooks {
            checks: Cell::new(0),
            stride: Cell::new(WASM_FIRST_LOOK),
            first: Cell::new(WASM_FIRST_LOOK),
            looked: Cell::new(None),
            call_first: Cell::new(WASM_FIRST_LOOK),
        }
    };
}
/// A check looking at `now`: after a call's first look, `WASM_SECOND_LOOK`
/// (or the first look's stride, if shorter);
/// then paced so looks come about `WASM_LOOK_GAP` apart, fewer checks apart
/// where they came later, twice as many where they came in under half of
/// it, from 1 to `WASM_CHECK_EVERY`.
#[cfg(target_arch = "wasm32")]
fn pace(now: Instant) -> (Option<Instant>, u32) {
    WASM_LOOKS.with(|looks| {
        let stride = looks.stride.get();
        let last = looks.looked.replace(Some(now));
        let paced = match last {
            // No fewer safepoints than the first look waited for, where
            // the thread's looks came slowly (`WasmLooks::first`).
            None => WASM_SECOND_LOOK.min(looks.first.get()),
            Some(last) => {
                let gap = now.saturating_duration_since(last);
                if gap > WASM_LOOK_GAP {
                    let scaled = u128::from(stride) * WASM_LOOK_GAP.as_nanos() / gap.as_nanos();
                    let scaled = scaled.max(1) as u32;
                    looks.first.set(looks.first.get().min(scaled));
                    scaled
                } else if gap < WASM_LOOK_GAP / 2 {
                    stride.saturating_mul(2).min(WASM_CHECK_EVERY)
                } else {
                    stride
                }
            }
        };
        looks.stride.set(paced);
        // The last look and the stride since, for a stop's account: values
        // it read anyway, nothing more worked out per look.
        (last, stride)
    })
}
impl Watchdog {
    /// The process's watchdog.
    fn get() -> &'static Watchdog {
        static WATCHDOG: OnceLock<&'static Watchdog> = OnceLock::new();
        WATCHDOG.get_or_init(Watchdog::spawn)
    }
    /// A watchdog of its own, on its own thread (the process's, or a test's).
    fn spawn() -> &'static Watchdog {
        epoch();
        let watchdog: &'static Watchdog = Box::leak(Box::new(Watchdog {
            alarms: Mutex::new(Vec::new()),
            thread: OnceLock::new(),
            sleep_until: AtomicU64::new(u64::MAX),
            #[cfg(test)]
            wakes: AtomicU64::new(0),
        }));
        // In the browser (wasm32) there are no threads: calls set their own
        // interrupt (`Interrupts::publish`).
        #[cfg(not(target_arch = "wasm32"))]
        {
            let thread = std::thread::Builder::new()
                .name("zgx script watchdog".into())
                .spawn(move || {
                    prompt_wakes();
                    watchdog.run()
                })
                .expect("the script watchdog thread");
            let _ = watchdog.thread.set(thread.thread().clone());
        }
        watchdog
    }
    /// A call due at `due` started: wake if that is before the next wake.
    /// With `run`'s check after it publishes when it sleeps until, one of
    /// the two sees the other (both sequentially consistent).
    fn wake_by(&self, due: u64) {
        if due < self.sleep_until.load(Ordering::SeqCst)
            && let Some(thread) = self.thread.get()
        {
            thread.unpark();
        }
    }
    fn run(&self) {
        loop {
            #[cfg(test)]
            self.wakes.fetch_add(1, Ordering::SeqCst);
            let next = self.scan();
            self.sleep_until.store(next, Ordering::SeqCst);
            // A call due before then, published while scanning, is seen
            // here, or sees `sleep_until` and unparks (`wake_by`).
            if self.earliest() < next {
                continue;
            }
            match next {
                // No call running: no timer left set (one a call ended
                // before it fired would wake it once more for nothing).
                u64::MAX => {
                    disarm();
                    std::thread::park()
                }
                next => {
                    let now = nanos(Instant::now());
                    if next > now {
                        sleep_for(Duration::from_nanos(next - now));
                    }
                }
            }
        }
    }
    fn lock(&self) -> std::sync::MutexGuard<'_, Vec<std::sync::Weak<Alarm>>> {
        self.alarms.lock().unwrap_or_else(|e| e.into_inner())
    }
    /// Set the interrupt of VMs past their call's budget, once a call
    /// (marking it `FIRED`); when to look next.
    fn scan(&self) -> u64 {
        let now = nanos(Instant::now());
        let mut alarms = self.lock();
        alarms.retain(|alarm| alarm.strong_count() > 0);
        let mut next = u64::MAX;
        for alarm in alarms.iter().filter_map(std::sync::Weak::upgrade) {
            match alarm.due.load(Ordering::SeqCst) {
                due if due == 0 || due & FIRED != 0 => {}
                // Marked first, then set: a check clearing the interrupt
                // meanwhile sees the mark, or the setting follows its
                // clearing (`check`). A call ended or begun since is left
                // to the next scan (`earliest`); the interrupt set as one
                // ends only checks once more.
                due if due <= now => {
                    let fired = alarm.due.compare_exchange(
                        due,
                        due | FIRED,
                        Ordering::SeqCst,
                        Ordering::SeqCst,
                    );
                    if fired.is_ok() {
                        alarm
                            .fired_at
                            .store(nanos(Instant::now()), Ordering::Relaxed);
                        alarm.set(true);
                    }
                }
                due => next = next.min(due),
            }
        }
        next
    }
    /// The earliest call due and not yet fired.
    fn earliest(&self) -> u64 {
        self.lock()
            .iter()
            .filter_map(std::sync::Weak::upgrade)
            .map(|alarm| alarm.due.load(Ordering::SeqCst))
            .filter(|due| *due != 0 && due & FIRED == 0)
            .min()
            .unwrap_or(u64::MAX)
    }
}

/// The watchdog's thread asks to be run promptly as its waits end: a
/// runaway script runs until it wakes, the interface waiting. It sleeps
/// nearly always, so this costs nothing while no call runs.
fn prompt_wakes() {
    // macOS: the interactive class, as the main thread's.
    #[cfg(target_os = "macos")]
    // SAFETY: sets the calling thread's own QoS class; no pointers.
    unsafe {
        libc::pthread_set_qos_class_self_np(libc::qos_class_t::QOS_CLASS_USER_INTERACTIVE, 0);
    }
    // Linux: no timer slack (50 µs by default, more for a background
    // process), for this thread alone.
    #[cfg(target_os = "linux")]
    // SAFETY: `PR_SET_TIMERSLACK` takes the slack in nanoseconds; no
    // pointers.
    unsafe {
        libc::prctl(libc::PR_SET_TIMERSLACK, 1 as libc::c_ulong);
    }
    // Windows: ahead of the app's other threads when its wait ends.
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetCurrentThread() -> *mut c_void;
            fn SetThreadPriority(thread: *mut c_void, priority: i32) -> i32;
        }
        /// `THREAD_PRIORITY_HIGHEST` (`processthreadsapi.h`).
        const HIGHEST: i32 = 2;
        // SAFETY: a pseudo handle to this thread, and a priority level.
        unsafe { SetThreadPriority(GetCurrentThread(), HIGHEST) };
    }
}

/// The watchdog's timed wait: until `wait` has passed, or something
/// unparks it sooner (a call due before then, `Watchdog::wake_by`).
#[cfg(not(target_os = "macos"))]
fn sleep_for(wait: Duration) {
    std::thread::park_timeout(wait);
}
/// No timer set for the watchdog (`park_timeout` leaves none).
#[cfg(not(target_os = "macos"))]
fn disarm() {}
#[cfg(target_os = "macos")]
thread_local! {
    /// The watchdog thread's strict timer (`sleep_for`; null until its
    /// first timed wait).
    static TIMER: std::cell::Cell<*mut c_void> = const { std::cell::Cell::new(std::ptr::null_mut()) };
}
/// The watchdog's timer set to never fire, as it parks with no call
/// running: an idle app has no timer set, and the system coalesces its
/// wake-ups as it likes.
#[cfg(target_os = "macos")]
fn disarm() {
    unsafe extern "C" {
        fn dispatch_source_set_timer(source: *mut c_void, start: u64, interval: u64, leeway: u64);
    }
    TIMER.with(|timer| {
        if !timer.get().is_null() {
            // SAFETY: the watchdog's timer, alive for good; `u64::MAX`
            // (`DISPATCH_TIME_FOREVER`) as its start never fires it.
            unsafe { dispatch_source_set_timer(timer.get(), u64::MAX, u64::MAX, 0) };
        }
    });
}
/// The watchdog's timed wait on macOS: a strict dispatch timer unparks it.
/// A parked thread's own timed wait is coalesced with the system's other
/// timers, and in a process the system has put in the background (an
/// occluded app under App Nap, a launchd job) it came back 117 to 197 ms
/// late for 25 ms, letting a runaway script run that much past its
/// budget. A strict timer (`DISPATCH_TIMER_STRICT`) is not coalesced: it
/// came back within 2 ms there. One timer, made on the first wait and
/// set again for each; one firing after the thread woke for another
/// reason only makes it scan once more.
#[cfg(target_os = "macos")]
fn sleep_for(wait: Duration) {
    type Object = *mut c_void;
    #[link(name = "System", kind = "dylib")]
    unsafe extern "C" {
        static _dispatch_source_type_timer: c_void;
        fn dispatch_get_global_queue(identifier: isize, flags: usize) -> Object;
        fn dispatch_source_create(
            kind: *const c_void,
            handle: usize,
            mask: usize,
            queue: Object,
        ) -> Object;
        fn dispatch_source_set_timer(source: Object, start: u64, interval: u64, leeway: u64);
        fn dispatch_set_context(object: Object, context: *mut c_void);
        fn dispatch_source_set_event_handler_f(source: Object, handler: extern "C" fn(*mut c_void));
        fn dispatch_resume(object: Object);
        fn dispatch_time(when: u64, delta: i64) -> u64;
    }
    /// `DISPATCH_TIMER_STRICT` (`<dispatch/source.h>`).
    const STRICT: usize = 1;
    /// `DISPATCH_TIME_FOREVER`: never, and no repeat.
    const FOREVER: u64 = u64::MAX;
    /// `QOS_CLASS_USER_INTERACTIVE`, the queue its handler runs on.
    const INTERACTIVE: isize = 0x21;
    extern "C" fn fire(context: *mut c_void) {
        // SAFETY: the context is the watchdog's thread, leaked as the
        // timer was made (it lives as long as the process, as the
        // watchdog does).
        let thread = unsafe { &*context.cast::<std::thread::Thread>() };
        thread.unpark();
    }
    TIMER.with(|timer| {
        if timer.get().is_null() {
            let thread: &'static std::thread::Thread = Box::leak(Box::new(std::thread::current()));
            // SAFETY: libdispatch's documented calls: a global queue, a
            // timer source on it (`_dispatch_source_type_timer` is what
            // `DISPATCH_SOURCE_TYPE_TIMER` names), its context the thread
            // above, its handler `fire`, started unset (never firing)
            // before it is resumed, as a new source must be.
            unsafe {
                let queue = dispatch_get_global_queue(INTERACTIVE, 0);
                let source = dispatch_source_create(
                    std::ptr::addr_of!(_dispatch_source_type_timer),
                    0,
                    STRICT,
                    queue,
                );
                if source.is_null() {
                    return std::thread::park_timeout(wait);
                }
                dispatch_set_context(source, std::ptr::from_ref(thread).cast_mut().cast());
                dispatch_source_set_event_handler_f(source, fire);
                dispatch_source_set_timer(source, FOREVER, FOREVER, 0);
                dispatch_resume(source);
                timer.set(source);
            }
        }
        let delta = i64::try_from(wait.as_nanos()).unwrap_or(i64::MAX);
        // SAFETY: the timer made above, alive for good; set to fire once,
        // `wait` from now, with no leeway.
        unsafe { dispatch_source_set_timer(timer.get(), dispatch_time(0, delta), FOREVER, 0) };
        std::thread::park();
    });
}

thread_local! {
    /// Each VM's watch, by its main thread. Few VMs run on a thread (the
    /// root script's and those beside it), so a list serves.
    static WATCHES: RefCell<Vec<(usize, Weak<Watch>)>> = const { RefCell::new(Vec::new()) };
}

/// The interrupt and alarms installed on a VM; dropped, the VM is no
/// longer watched.
pub(crate) struct Installed {
    main: usize,
    watch: Rc<Watch>,
    /// Shared watchdog thread: `None` when the VM has no time budget (memory
    /// alarm / `large_heap_goal` only).
    watchdog: Option<&'static Watchdog>,
    /// Active `Vm::guard` nesting depth on this VM, tracked whenever an
    /// `Installed` watch exists so `large_heap_goal` tightening always waits
    /// until the outermost call finishes even when no deadline is configured.
    guard_depth: Cell<u32>,
}
impl Installed {
    /// What the interrupt checks, to change the limit it collects by.
    pub(crate) fn watch(&self) -> Rc<Watch> {
        self.watch.clone()
    }
    /// Record entry into a guarded call on this watched VM.
    #[inline]
    pub(crate) fn enter_call(&self) {
        self.guard_depth.set(self.guard_depth.get() + 1);
    }
    /// Record exit from a guarded call; returns `true` when the outermost
    /// call on this VM just finished.
    #[inline]
    pub(crate) fn exit_call(&self) -> bool {
        let next = self.guard_depth.get().saturating_sub(1);
        self.guard_depth.set(next);
        next == 0
    }
    /// The VM's heap settled at `used` bytes after a collection between
    /// calls (`collect_garbage`): a goal tightened for a heap that has since
    /// shrunk goes back to Luau's own.
    pub(crate) fn heap_settled(&self, used: usize) {
        // SAFETY: the VM's main thread, alive while this is (`Drop`), between
        // calls into it.
        unsafe {
            self.watch
                .steer_goal(self.main as *mut ffi::lua_State, used)
        };
        self.watch.set_memory_alarm();
    }
    /// The heap passed the line during the call just ended: the goal
    /// tightens, between calls.
    #[cold]
    #[inline(never)]
    fn tighten(&self) {
        self.watch.collect.set(false);
        if let Some(goal) = self.watch.large_goal {
            // SAFETY: the VM's main thread, alive while this is (`Drop`),
            // between calls into it.
            unsafe { self.watch.set_goal(self.main as *mut ffi::lua_State, goal) };
        }
        self.watch.set_memory_alarm();
        self.watch.alarm.set(false);
    }
    /// An unbudgeted outermost call ended: tighten the collector's goal if the
    /// allocator's alarm noticed the heap cross `GC_TIGHT_FROM` during it.
    /// Costs a single non-atomic `Cell` read on the common path.
    #[inline]
    pub(crate) fn finish_unbudgeted_call(&self) {
        if self.watch.collect.get() && self.watch.alarm_tightens.get() {
            self.tighten_unbudgeted();
        }
    }
    /// Cold path for [`finish_unbudgeted_call`]: only tighten when no outer
    /// guarded or budgeted call is active on this VM.
    #[cold]
    #[inline(never)]
    fn tighten_unbudgeted(&self) {
        if self.guard_depth.get() != 0 || self.watch.alarm.due.load(Ordering::Relaxed) != 0 {
            return;
        }
        self.watch.collect.set(false);
        if let Some(goal) = self.watch.large_goal {
            // SAFETY: the VM's main thread, alive while this is (`Drop`),
            // between calls into it.
            unsafe { self.watch.set_goal(self.main as *mut ffi::lua_State, goal) };
        }
        self.watch.set_memory_alarm();
    }
    /// Advance the native watchdog wakeup if a nested finite call's deadline is
    /// earlier than the currently published alarm (and the alarm has not
    /// already fired), so a shorter child budget (e.g. a 20 ms `call` nested
    /// under a 10 s `load`) still stops on time. Returns `true` if the alarm
    /// was modified and the parent should restore its own deadline on exit.
    /// Costs a single relaxed atomic load when the child is due no earlier
    /// than the parent (the common same-budget nested call).
    #[inline]
    pub(crate) fn publish_if_earlier(&self, deadline: Instant) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let due = nanos(deadline).saturating_sub(EARLY).max(1);
            let current = self.watch.alarm.due.load(Ordering::Relaxed);
            if current == 0 || (current & FIRED == 0 && due < current) {
                self.publish(Some(deadline));
                return true;
            }
            false
        }
        #[cfg(target_arch = "wasm32")]
        {
            if self.watch.alarm.due.load(Ordering::Relaxed) == 0 {
                self.publish(Some(deadline));
                return true;
            }
            false
        }
    }
    /// Suspend an active parent time alarm while an unbudgeted nested call
    /// runs, clearing the interrupt hook unless a memory collection is pending.
    /// On native, serializes with `Watchdog::scan` and snapshots whether the
    /// parent had already fired (plus its firing timestamp) so an in-flight
    /// firing completes first and an already-fired parent can be restored
    /// synchronously; on wasm32, snapshots `WASM_LOOKS` so returning to the
    /// parent preserves check progress and any `OUT_OF_TIME` state.
    #[inline]
    pub(crate) fn suspend_time_alarm(&self) -> AlarmRestore {
        #[cfg(target_arch = "wasm32")]
        let looks = WASM_LOOKS.with(WasmLooks::save);
        let alarm = &self.watch.alarm;
        #[cfg(not(target_arch = "wasm32"))]
        let fired_at = {
            let _guard = self.watchdog.map(Watchdog::lock);
            let prev = alarm.due.swap(0, Ordering::SeqCst);
            let fired_at = (prev & FIRED != 0).then(|| alarm.fired_at.load(Ordering::Relaxed));
            if !self.watch.collect.get() || self.watch.alarm_tightens.get() {
                alarm.set(false);
            }
            fired_at
        };
        #[cfg(target_arch = "wasm32")]
        {
            alarm.due.store(0, Ordering::SeqCst);
            if !self.watch.collect.get() || self.watch.alarm_tightens.get() {
                alarm.set(false);
            }
        }
        AlarmRestore::Suspended {
            #[cfg(not(target_arch = "wasm32"))]
            fired_at,
            #[cfg(target_arch = "wasm32")]
            looks,
        }
    }
    /// Restore a parent call's published alarm after a nested call suspended
    /// or advanced it. On native:
    /// - if the parent had already fired before suspension, restores `FIRED`
    ///   and installs the hook synchronously under the watchdog lock;
    /// - if the parent was unfired and its shifted deadline is already due,
    ///   records the firing and installs the hook synchronously under the
    ///   watchdog lock (so repeated unbudgeted callbacks cannot outrun the
    ///   watchdog);
    /// - if an unfired suspended parent still has time left, republishes its
    ///   deadline without taking the watchdog lock a second time (suspension
    ///   and any inner nested completion already cleared any stale time hook
    ///   under the lock);
    /// - if a child advanced the alarm, serializes cleanup under the watchdog
    ///   lock so any in-flight child firing finishes before restoring.
    ///
    /// On wasm32, restores the parent's saved pacing state with `looked`
    /// shifted forward by `paused` so suspended callback time is excluded from
    /// clock pacing.
    #[inline]
    pub(crate) fn restore_alarm(&self, deadline: Instant, restore: AlarmRestore, paused: Duration) {
        let due = nanos(deadline).saturating_sub(EARLY).max(1);
        let alarm = &self.watch.alarm;
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = paused;
            match restore {
                AlarmRestore::Suspended {
                    fired_at: Some(fired_at),
                } => {
                    let _guard = self.watchdog.map(Watchdog::lock);
                    alarm.fired_at.store(fired_at, Ordering::Relaxed);
                    alarm.due.store(due | FIRED, Ordering::SeqCst);
                    alarm.set(true);
                }
                AlarmRestore::Suspended { fired_at: None } => {
                    let now = nanos(Instant::now());
                    if due <= now {
                        let _guard = self.watchdog.map(Watchdog::lock);
                        alarm.fired_at.store(now, Ordering::Relaxed);
                        alarm.due.store(due | FIRED, Ordering::SeqCst);
                        alarm.set(true);
                    } else {
                        alarm.due.store(due, Ordering::SeqCst);
                        if let Some(watchdog) = self.watchdog {
                            watchdog.wake_by(due);
                        }
                    }
                }
                AlarmRestore::Advanced | AlarmRestore::Unchanged => {
                    let now = nanos(Instant::now());
                    let overdue = due <= now;
                    {
                        let _guard = self.watchdog.map(Watchdog::lock);
                        if overdue {
                            alarm.fired_at.store(now, Ordering::Relaxed);
                            alarm.due.store(due | FIRED, Ordering::SeqCst);
                            alarm.set(true);
                        } else {
                            alarm.due.store(due, Ordering::SeqCst);
                            if !self.watch.collect.get() || self.watch.alarm_tightens.get() {
                                alarm.set(false);
                            }
                        }
                    }
                    if !overdue && let Some(watchdog) = self.watchdog {
                        watchdog.wake_by(due);
                    }
                }
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            alarm.due.store(due | FIRED, Ordering::SeqCst);
            alarm.fired_at.store(due, Ordering::SeqCst);
            if let AlarmRestore::Suspended { looks } = restore {
                WASM_LOOKS.with(|current| current.restore_shifted(looks, paused));
            }
            let hook = if self.watch.collect.get() && !self.watch.alarm_tightens.get() {
                Hook::Memory
            } else {
                Hook::Normal
            };
            alarm.set_hook(hook);
        }
    }
    /// End a published budgeted call: disarm the watchdog alarm and, if
    /// `outermost` (`guard_depth == 0`), tighten any pending large-heap goal.
    /// On native, nested completions (`!outermost`) serialize with
    /// `Watchdog::scan` so an in-flight firing cannot install a stale hook
    /// after the child disarms (which a deferred `large_heap_goal` flag would
    /// otherwise leave armed in the resumed unbudgeted parent).
    #[inline]
    pub(crate) fn finish_published(&self, outermost: bool) {
        let alarm = &self.watch.alarm;
        #[cfg(not(target_arch = "wasm32"))]
        let _guard = (!outermost)
            .then_some(self.watchdog)
            .flatten()
            .map(Watchdog::lock);
        alarm.due.store(0, Ordering::SeqCst);
        if !self.watch.collect.get() {
            alarm.set(false);
        } else if self.watch.alarm_tightens.get() {
            if outermost {
                self.tighten();
            } else {
                alarm.set(false);
            }
        }
    }
    /// Whether the collector's goal is the tight one, for tests.
    #[cfg(test)]
    pub(crate) fn goal_is_tight(&self) -> bool {
        self.watch.tight.get()
    }
    /// Whether this watch is registered with a watchdog thread, for tests.
    #[cfg(test)]
    pub(crate) fn has_watchdog(&self) -> bool {
        self.watchdog.is_some()
    }
    /// Whether the watchdog counts a call running, and the interrupt set.
    #[cfg(test)]
    pub(crate) fn state(&self) -> (bool, bool) {
        let slot = self.watch.alarm.slot.load(Ordering::Acquire);
        // SAFETY: the VM is alive while this is (`Drop`).
        let set = !slot.is_null() && unsafe { !(*slot).load(Ordering::Acquire).is_null() };
        (self.watch.alarm.due.load(Ordering::SeqCst) != 0, set)
    }
    /// An outermost call began, with its wall-clock expiry, or ended (`None`): tell
    /// the watchdog when it is due. With no call running and nothing to
    /// collect, the interrupt has nothing to do.
    #[inline]
    pub(crate) fn publish(&self, deadline: Option<Instant>) {
        let alarm = &self.watch.alarm;
        match deadline {
            Some(deadline) => {
                // Set early (`EARLY`): the check decides when the budget is
                // spent, so the stop stays as prompt as the check's.
                let due = nanos(deadline).saturating_sub(EARLY).max(1);
                #[cfg(not(target_arch = "wasm32"))]
                {
                    alarm.due.store(due, Ordering::SeqCst);
                    if let Some(watchdog) = self.watchdog {
                        watchdog.wake_by(due);
                    }
                }
                // No threads in the browser, so no watchdog: the call starts
                // with its interrupt set, as the watchdog would have set it,
                // and the check counts its budget out.
                #[cfg(target_arch = "wasm32")]
                {
                    alarm.due.store(due | FIRED, Ordering::SeqCst);
                    // Set as it starts, fired at its due time as far as a
                    // stop's report goes: no clock read for it.
                    alarm.fired_at.store(due, Ordering::SeqCst);
                    // A new call's first look is `WasmLooks::first`
                    // safepoints in, where its budget starts: a shorter call
                    // reads no clock.
                    WASM_LOOKS.with(|looks| {
                        let first = looks.first.get().saturating_mul(2).min(WASM_FIRST_LOOK);
                        looks.first.set(first);
                        looks.call_first.set(first);
                        looks.checks.set(1);
                        looks.stride.set(first);
                        looks.looked.set(None);
                    });
                    let hook = if self.watch.collect.get() && !self.watch.alarm_tightens.get() {
                        Hook::Memory
                    } else {
                        Hook::Normal
                    };
                    alarm.set_hook(hook);
                }
            }
            None => {
                self.finish_published(true);
            }
        }
    }
}
impl Drop for Installed {
    fn drop(&mut self) {
        // The watchdog sets slots under its lock: nulled under it, this one
        // is not set again, before mlua clears the slot as the VM closes.
        if let Some(watchdog) = self.watchdog {
            let mut alarms = watchdog.lock();
            self.watch
                .alarm
                .slot
                .store(std::ptr::null_mut(), Ordering::Release);
            alarms.retain(|alarm| alarm.strong_count() > 0);
        } else {
            self.watch
                .alarm
                .slot
                .store(std::ptr::null_mut(), Ordering::Release);
        }
        // SAFETY: the VM is alive (it drops after this) and not allocating.
        unsafe { mlua::set_memory_alarm(self.watch.main, 0, None) };
        self.watch.alive.set(false);
        let _ = WATCHES.try_with(|w| {
            w.borrow_mut()
                .retain(|(main, watch)| *main != self.main && watch.strong_count() > 0)
        });
    }
}

/// Watch `lua`: its interrupt, set when `deadline` passes (if `Some`) or
/// garbage needs collecting before `limit` (or tightening at `large_goal`).
/// Only spawns/attaches the process watchdog when `deadline` is `Some`.
pub(crate) fn install(
    lua: &Lua,
    deadline: Option<Rc<Cell<Option<Deadline>>>>,
    limit: usize,
    large_goal: Option<c_int>,
) -> Installed {
    let watchdog = deadline.is_some().then(Watchdog::get);
    install_on(watchdog, lua, deadline, limit, large_goal)
}

/// `install`, watched by `watchdog` (if any).
fn install_on(
    watchdog: Option<&'static Watchdog>,
    lua: &Lua,
    deadline: Option<Rc<Cell<Option<Deadline>>>>,
    limit: usize,
    large_goal: Option<c_int>,
) -> Installed {
    let (main, slot) = (
        Cell::new(std::ptr::null_mut()),
        Cell::new(std::ptr::null_mut()),
    );
    // SAFETY: `exec_raw` hands the closure the VM's state, valid while it
    // runs. `lua_mainthread` and `lua_callbacks` only read the VM's global
    // state, and `lua_callbacks` points into it, live as long as the VM:
    // the interrupt's slot there is written only through `Alarm::set` until
    // mlua clears it as the VM closes. Nothing here raises an error.
    let _ = unsafe {
        lua.exec_raw::<()>((), |state| {
            let main_thread = ffi::lua_mainthread(state);
            main.set(main_thread);
            let callbacks = ffi::lua_callbacks(main_thread);
            slot.set(std::ptr::addr_of_mut!((*callbacks).interrupt).cast::<Slot>());
        })
    };
    let alarm = Arc::new(Alarm {
        slot: AtomicPtr::new(slot.get()),
        due: AtomicU64::new(0),
        fired_at: AtomicU64::new(0),
    });
    let watch = Rc::new(Watch {
        deadline,
        main: main.get(),
        alive: Cell::new(true),
        alarm: alarm.clone(),
        limit: Cell::new(limit),
        live: Cell::new(0),
        collect_at: Cell::new(limit / 2),
        collect: Cell::new(false),
        large_goal,
        tight: Cell::new(false),
        alarm_tightens: Cell::new(false),
    });
    watch.set_memory_alarm();
    if let Some(watchdog) = watchdog {
        watchdog.lock().push(Arc::downgrade(&alarm));
    }
    let main = main.get() as usize;
    WATCHES.with(|w| {
        let mut w = w.borrow_mut();
        w.retain(|(_, watch)| watch.strong_count() > 0);
        w.push((main, Rc::downgrade(&watch)));
    });
    Installed {
        main,
        watch,
        watchdog,
        guard_depth: Cell::new(0),
    }
}

/// How a call out of time was stopped: what a test that bounds it says
/// when it fails (`zgx_script::last_budget_stop`).
#[doc(hidden)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BudgetStop {
    /// How long after the call's wall budget (less `EARLY`) the watchdog
    /// set its interrupt; `None` if it had not (the memory alarm had).
    pub watchdog_late: Option<Duration>,
    /// How long after that the check raised the error.
    pub raised_after: Option<Duration>,
    /// The CPU time the call had used then.
    pub cpu: Duration,
}
thread_local! {
    /// The first stop of the last call stopped on this thread.
    static LAST_STOP: Cell<Option<(u64, BudgetStop)>> = const { Cell::new(None) };
}
/// Which call was last stopped for its time on this thread (none yet): a
/// mark that a load's stop changes.
pub(crate) fn stop_mark() -> Option<u64> {
    LAST_STOP.with(|stop| stop.get().map(|(at, _)| at))
}
/// The last call stopped for its time on this thread, as it was stopped.
pub(crate) fn last_stop() -> Option<BudgetStop> {
    LAST_STOP.with(|stop| stop.get().map(|(_, stop)| stop))
}
/// Keep the first stop of a call (a `pcall` catching the error meets it
/// again, each time).
#[cold]
fn record_stop(alarm: &Alarm, deadline: &Deadline) {
    let due = alarm.due.load(Ordering::Relaxed);
    let fired_at = alarm.fired_at.load(Ordering::Relaxed);
    let fired = due & FIRED != 0;
    if LAST_STOP.with(|stop| stop.get().is_some_and(|(at, _)| at == due)) {
        return;
    }
    let now = nanos(Instant::now());
    let stop = BudgetStop {
        watchdog_late: fired.then(|| Duration::from_nanos(fired_at.saturating_sub(due & !FIRED))),
        raised_after: fired.then(|| Duration::from_nanos(now.saturating_sub(fired_at))),
        cpu: deadline.cpu_used(),
    };
    LAST_STOP.with(|last| last.set(Some((due, stop))));
}

/// What a check finds the script should do.
enum Verdict {
    Continue,
    OutOfTime,
}

/// The hook Luau calls while it is set. The common case is a counter, kept
/// apart from the check so it saves no registers.
///
/// # Safety
///
/// Only Luau calls it, with the running thread's `state`. For Luau's sake
/// it never panics (see the module), and it raises an error only from a VM
/// safepoint (`gc < 0`: a loop back edge, a call or a return, where the VM
/// has saved its frame, `VM_PROTECT`), never from the collector's calls.
/// Script code runs only inside mlua's protected calls, so the error
/// always has a `lua_pcall` (or `lua_resume`) to unwind to.
unsafe extern "C-unwind" fn interrupt(state: *mut ffi::lua_State, gc: c_int) {
    // A call from the collector itself: not a point to raise an error at
    // (mlua's hook ignored these too).
    if gc >= 0 {
        return;
    }
    // Interrupts since the last check, counted in the running Lua thread's
    // own word (`lua_getthreaddata`, which nothing else uses): cheaper than
    // a thread local, and a loop always counts on its own thread. A new
    // thread's word starts at null (Luau's `preinit_state`).
    // SAFETY: reads and writes the running thread's data word, a plain
    // field of `state`: no allocation, no error. The word is never
    // dereferenced, so any value is fine (it wraps rather than panics).
    let ticks = (unsafe { ffi::lua_getthreaddata(state) } as usize).wrapping_add(1);
    unsafe { ffi::lua_setthreaddata(state, ticks as *mut c_void) };
    if ticks.is_multiple_of(64) {
        // SAFETY: as for this hook.
        unsafe { every_64th(state) }
    }
}

/// The VM-local hook installed while a memory alarm is pending on this VM.
/// On the desktop it services the collection at the next safepoint. In the
/// browser it counts 64 safepoints like `interrupt`, then services it
/// without waiting on the thread's time-budget stride.
unsafe extern "C-unwind" fn interrupt_memory(state: *mut ffi::lua_State, gc: c_int) {
    if gc >= 0 {
        return;
    }
    #[cfg(target_arch = "wasm32")]
    {
        let ticks = (unsafe { ffi::lua_getthreaddata(state) } as usize).wrapping_add(1);
        unsafe { ffi::lua_setthreaddata(state, ticks as *mut c_void) };
        if !ticks.is_multiple_of(64) {
            return;
        }
    }
    // SAFETY: as for `interrupt`.
    unsafe { every_64th_memory(state) }
}

/// One interrupt in 64: check, and raise the error when out of time.
///
/// # Safety
///
/// As for `interrupt`, from which alone it is called (`gc < 0`).
#[cold]
#[inline(never)]
unsafe extern "C-unwind" fn every_64th(state: *mut ffi::lua_State) {
    // SAFETY: `state` is the running thread of a VM Luau is executing.
    unsafe { every_64th_with(state, false) }
}

/// The check on a VM with `Hook::Memory` installed.
///
/// # Safety
///
/// As for `interrupt_memory`, from which alone it is called (`gc < 0`).
#[cold]
#[inline(never)]
unsafe extern "C-unwind" fn every_64th_memory(state: *mut ffi::lua_State) {
    // SAFETY: `state` is the running thread of a VM Luau is executing.
    unsafe { every_64th_with(state, true) }
}

#[inline(always)]
unsafe extern "C-unwind" fn every_64th_with(state: *mut ffi::lua_State, memory_alarm: bool) {
    // SAFETY: `state` is the running thread of a VM Luau is executing.
    let verdict = unsafe { check(state, memory_alarm) };
    if let Verdict::OutOfTime = verdict {
        // Out of time, the next interrupt checks again: a script catching
        // the error with `pcall` meets it at its next loop or call, rather
        // than looping until a check lands inside the `pcall` again.
        // SAFETY: as above.
        unsafe { ffi::lua_setthreaddata(state, 63 as *mut c_void) };
        // SAFETY: pushes a string and raises it as the error. Luau's push
        // makes room for the slot itself (`ensure_stack`), and whatever it
        // writes over is abandoned by the error. `lua_error` does not
        // return: it unwinds (a C++ exception) through this frame and
        // `interrupt`'s, which hold nothing to drop, to the protected call
        // around the script.
        unsafe {
            ffi::lua_pushstring(state, c"script exceeded its time budget".as_ptr());
            ffi::lua_error(state);
        }
    }
}

/// The check at one interrupt in 64: garbage the allocator asked to have
/// collected, then the clock; with neither to do, the interrupt clears
/// itself. It must not panic (see the module): its thread local is read
/// with `try_with` (a VM can run while the thread's locals are being
/// destroyed) and borrowed only here and in `install` and `Installed::drop`,
/// none of which runs a script.
///
/// # Safety
///
/// `state` is the running thread of a VM Luau is executing, at a safepoint.
unsafe fn check(state: *mut ffi::lua_State, memory_alarm: bool) -> Verdict {
    // No watchdog in the browser: a call runs with its interrupt set from
    // its start (`publish`), so every safepoint lands here, and reading the
    // clock there (`performance.now`, through JS) cost more than the short
    // calls it watched. One check in a stride looks, up to `WASM_CHECK_EVERY`
    // where safepoints are quick, fewer where they are slow (`pace`): a
    // runaway loop is stopped about `WASM_LOOK_GAP` after its budget, and a
    // collection the allocator asked for uses this VM's `Hook::Memory` so it
    // runs on the next 64-safepoint check without disturbing other VMs or the
    // stride counter when no deadline is active. Once a call is out of time
    // every check looks, as on the desktop: the safepoint after a `pcall`
    // that caught the stop raises it again, outside it.
    #[cfg(target_arch = "wasm32")]
    if !memory_alarm && !WASM_LOOKS.with(WasmLooks::should_check_time) {
        return Verdict::Continue;
    }
    // SAFETY: reads the thread's VM's main thread.
    let main = unsafe { ffi::lua_mainthread(state) } as usize;
    let watch = WATCHES
        .try_with(|w| {
            w.borrow()
                .iter()
                .find(|(m, _)| *m == main)
                .and_then(|(_, watch)| watch.upgrade())
        })
        .ok()
        .flatten();
    let Some(watch) = watch else {
        return Verdict::Continue;
    };
    let limit = watch.limit.get();
    // SAFETY: the counts read the VM's totals.
    let used = |state| unsafe {
        ffi::lua_gc(state, ffi::LUA_GCCOUNT, 0) as usize * 1024
            + ffi::lua_gc(state, ffi::LUA_GCCOUNTB, 0) as usize
    };
    if watch.collect.get() && !watch.alarm_tightens.get() && limit > 0 {
        watch.collect.set(false);
        // SAFETY: the full collection runs at a safepoint, where the VM has
        // saved its frame and keeps the thread's top above every live
        // register, as it does for the collection steps its own instructions
        // take. Neither raises an
        // error (a collection only frees and shrinks). The collector may run
        // userdata destructors (Rust drops), as any allocation's step may;
        // no borrow of `WATCHES` is held meanwhile, so one dropping an
        // `Installed` is fine.
        unsafe { ffi::lua_gc(state, ffi::LUA_GCCOLLECT, 0) };
        let live = used(state);
        watch.live.set(live);
        watch.collect_at.set(live + limit.saturating_sub(live) / 2);
        // SAFETY: as above, at a safepoint.
        unsafe { watch.steer_goal(state, live) };
        watch.set_memory_alarm();
    }
    // Once this VM's pending memory collection is serviced, downgrade its
    // VM-local `Hook::Memory` back to `Hook::Normal` (if a budgeted call has
    // fired) or clear it. Cleared, the watchdog's firing is looked at again,
    // as below: one marked after the look sees the hook cleared before it.
    if memory_alarm && (!watch.collect.get() || watch.alarm_tightens.get() || limit == 0) {
        let fired = watch.alarm.fired();
        watch
            .alarm
            .set_hook(if fired { Hook::Normal } else { Hook::Off });
        if !fired && watch.alarm.fired() {
            watch.alarm.set(true);
        }
    }
    let current = watch.deadline.as_ref().and_then(|d| d.get());
    // When woken early by this VM's `Hook::Memory`, only inspect the time
    // budget (and advance `WASM_LOOKS`) if this VM actually has an active
    // deadline and its stride says it is time to look, so `pace()` is not
    // distorted and an unbudgeted VM never perturbs another VM's stride.
    #[cfg(target_arch = "wasm32")]
    let current = if memory_alarm && current.is_some() {
        WASM_LOOKS
            .with(WasmLooks::should_check_time)
            .then_some(current)
            .flatten()
    } else {
        current
    };
    // In the browser, one reading of the clock per look: it starts a lazy
    // budget, paces the stride and decides.
    #[cfg(target_arch = "wasm32")]
    let looked = current.map(|_| {
        let now = Instant::now();
        (now, pace(now))
    });
    match current {
        // Its first look: the budget starts now (`Deadline::lazy`).
        #[cfg(target_arch = "wasm32")]
        Some(d) if d.lazy() => {
            let started = looked.map(|(now, _)| d.started_at(now));
            // Due from its start, as `publish` sets it from a call's: a
            // stop's account (`record_stop`) counts from there, and tells
            // this call's stop from the last's (a lazy budget's due time
            // was the same for every call).
            if let Some(started) = started {
                let due = started
                    .due()
                    .map_or(FIRED - 1, |due| nanos(due).saturating_sub(EARLY).max(1));
                watch.alarm.due.store(due | FIRED, Ordering::SeqCst);
                watch.alarm.fired_at.store(due, Ordering::SeqCst);
            }
            if let Some(slot) = &watch.deadline {
                slot.set(started);
            }
            Verdict::Continue
        }
        #[cfg(target_arch = "wasm32")]
        Some(d) if looked.is_some_and(|(now, _)| d.exceeded_at(now)) => {
            record_stop(&watch.alarm, &d);
            WASM_LOOKS.with(|looks| {
                // The look that stopped it, not a later one raising it again
                // (after a `pcall` caught it, every check looks).
                if looks.checks.get() != OUT_OF_TIME
                    && let Some((now, (Some(before), stride))) = looked
                {
                    WASM_STOP_LOOKS.with(|last| {
                        last.set(Some(WasmStopLooks {
                            gap: now.saturating_duration_since(before),
                            stride,
                            first: looks.call_first.get(),
                        }));
                    });
                }
                looks.checks.set(OUT_OF_TIME);
            });
            Verdict::OutOfTime
        }
        #[cfg(not(target_arch = "wasm32"))]
        Some(d) if d.exceeded() => {
            record_stop(&watch.alarm, &d);
            Verdict::OutOfTime
        }
        // Nothing to collect and the call not yet fired: until the watchdog
        // or the allocator sets it again, loops run without it. Fired (a
        // nested call or work off the clock may have moved the budget's end
        // later since), it stays set until the call ends, and the check
        // (`Deadline::exceeded`, on the budget as it is) decides.
        _ if (!watch.collect.get() || watch.alarm_tightens.get()) && !watch.alarm.fired() => {
            // Then looked at again: a watchdog marking the call after the
            // look above is seen here, or else its mark, and so its setting,
            // follows this clearing in the order all of them share.
            watch.alarm.set(false);
            if watch.alarm.fired() {
                watch.alarm.set(true);
            }
            Verdict::Continue
        }
        _ => Verdict::Continue,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The interrupt is set only with something to do: not while calls run
    /// within their budget, but once the VM allocates past `collect_at`,
    /// and it stays set past a call's end until it has collected.
    #[test]
    fn the_interrupt_is_set_by_the_memory_alarm() {
        let lua = Lua::new();
        let limit = 8 << 20;
        lua.set_memory_limit(limit).unwrap();
        let deadline: Rc<Cell<Option<Deadline>>> = Rc::default();
        let installed = install(&lua, Some(deadline), limit, None);
        let slot = installed.watch.alarm.slot.load(Ordering::Acquire);
        let set = || unsafe { !(*slot).load(Ordering::Acquire).is_null() };
        installed.publish(Deadline::start(Duration::from_secs(60)).due());
        lua.load("local t = {} for i = 1, 100 do t[i] = i end")
            .exec()
            .unwrap();
        installed.publish(None);
        assert!(!set(), "no hook while calls run within their budget");
        // Past halfway to the limit (kept alive, so nothing frees it).
        lua.load("big = {} for i = 1, 200000 do big[i] = i end")
            .exec()
            .unwrap();
        // The alarm set the interrupt, whose check collected as the loop ran
        // on, then set the alarm again further up.
        assert!(installed.watch.live.get() > limit / 4, "collected");
        assert!(
            installed.watch.collect_at.get() > limit / 2,
            "the alarm set again"
        );
        // An alarm going off as a call ends keeps the interrupt set for it.
        unsafe { on_memory(std::ptr::from_ref(&*installed.watch).cast()) };
        installed.publish(None);
        assert!(set(), "a pending collection keeps it set past a call's end");
    }

    /// The goal Luau holds for `installed`'s VM, in percent (read by setting
    /// it back as it was, between calls).
    fn luau_goal(installed: &Installed) -> c_int {
        let state = installed.main as *mut ffi::lua_State;
        // SAFETY: the VM's main thread, between calls; `LUA_GCSETGOAL` only
        // sets a field and returns the one before.
        unsafe {
            let goal = ffi::lua_gc(state, ffi::LUA_GCSETGOAL, GC_GOAL_DEFAULT);
            ffi::lua_gc(state, ffi::LUA_GCSETGOAL, goal);
            goal
        }
    }

    /// The collector's goal tightens past `GC_TIGHT_FROM` and loosens only
    /// well below it: a small heap keeps Luau's own, a heap near the line
    /// doesn't switch back and forth.
    #[test]
    fn the_collector_tightens_for_a_large_heap_alone() {
        let large = 150;
        assert_eq!(
            collector_goal_for(8 << 20, false, large),
            None,
            "a small heap keeps Luau's"
        );
        assert_eq!(
            collector_goal_for(GC_TIGHT_FROM + 1, false, large),
            Some(large)
        );
        assert_eq!(
            collector_goal_for(GC_TIGHT_FROM - 1, true, large),
            None,
            "no switch just under"
        );
        assert_eq!(
            collector_goal_for(GC_TIGHT_FROM / 2, true, large),
            Some(GC_GOAL_DEFAULT)
        );
    }

    /// A heap growing past `GC_TIGHT_FROM` tightens the goal Luau holds once
    /// the call that took it there ends (a call runs at the goal it began
    /// with), with no call doing anything for it; once freed and collected
    /// between calls, the goal is Luau's own again. A small heap's is never
    /// set.
    #[test]
    fn a_large_heap_tightens_its_collector_once_its_call_ends() {
        let lua = Lua::new();
        let limit = 1 << 30;
        lua.set_memory_limit(limit).unwrap();
        let deadline: Rc<Cell<Option<Deadline>>> = Rc::default();
        let installed = install(&lua, Some(deadline), limit, Some(150));
        // An outermost call, as `Vm::guard` makes one, up to its end.
        let call = |code: &str| {
            installed.publish(Deadline::start(Duration::from_secs(60)).due());
            lua.load(code).exec().unwrap();
        };
        // A small heap: Luau's own goal, untouched.
        call("small = {} for i = 1, 20000 do small[i] = tostring(i) end");
        installed.publish(None);
        assert!(lua.used_memory() < GC_TIGHT_FROM);
        assert!(!installed.goal_is_tight());
        assert_eq!(luau_goal(&installed), GC_GOAL_DEFAULT);
        // Past the line, kept alive: the allocator's alarm marked it, and the
        // call goes on at Luau's goal; it tightens as the call ends.
        call("big = {} for i = 1, 1500000 do big[i] = tostring(i) end");
        assert!(
            lua.used_memory() > GC_TIGHT_FROM,
            "{} bytes",
            lua.used_memory()
        );
        assert!(!installed.goal_is_tight(), "not during the call");
        assert_eq!(luau_goal(&installed), GC_GOAL_DEFAULT);
        installed.publish(None);
        assert!(installed.goal_is_tight());
        assert_eq!(luau_goal(&installed), 150);
        // No full collection for crossing the line: `collect_at` is far off.
        assert_eq!(installed.watch.live.get(), 0);
        // Freed, collected between calls, settled: Luau's own again.
        call("big = nil small = nil");
        installed.publish(None);
        lua.gc_collect().unwrap();
        lua.gc_collect().unwrap();
        installed.heap_settled(lua.used_memory());
        assert!(!installed.goal_is_tight());
        assert_eq!(luau_goal(&installed), GC_GOAL_DEFAULT);
    }

    /// A host that asked for no large-heap goal (the default): a heap past
    /// the line keeps Luau's own, the alarm stays at `collect_at` alone, and
    /// settling sets nothing.
    #[test]
    fn without_a_large_heap_goal_the_collector_keeps_luaus() {
        let lua = Lua::new();
        let limit = 1 << 30;
        lua.set_memory_limit(limit).unwrap();
        let deadline: Rc<Cell<Option<Deadline>>> = Rc::default();
        let installed = install(&lua, Some(deadline), limit, None);
        assert!(
            !installed.watch.alarm_tightens.get(),
            "the alarm is collect_at's"
        );
        installed.publish(Deadline::start(Duration::from_secs(60)).due());
        lua.load("big = {} for i = 1, 1500000 do big[i] = tostring(i) end")
            .exec()
            .unwrap();
        assert!(lua.used_memory() > GC_TIGHT_FROM);
        assert!(!installed.watch.collect.get(), "no alarm at the line");
        installed.publish(None);
        assert!(!installed.goal_is_tight());
        assert_eq!(luau_goal(&installed), GC_GOAL_DEFAULT);
        installed.heap_settled(lua.used_memory());
        assert_eq!(luau_goal(&installed), GC_GOAL_DEFAULT);
    }

    /// With no call running the watchdog parks for good: an idle app wakes
    /// nothing. A call due wakes it, and it sleeps until that call is due.
    #[test]
    fn the_watchdog_parks_while_no_call_runs() {
        let lua = Lua::new();
        let deadline: Rc<Cell<Option<Deadline>>> = Rc::default();
        // A watchdog of its own: other tests' scripts run on the process's.
        let watchdog = Watchdog::spawn();
        let installed = install_on(Some(watchdog), &lua, Some(deadline), 0, None);
        let settled = |want: &dyn Fn(u64) -> bool| {
            let start = Instant::now();
            while !want(watchdog.sleep_until.load(Ordering::SeqCst)) {
                assert!(
                    start.elapsed() < Duration::from_secs(5),
                    "the watchdog never settled"
                );
                std::thread::sleep(Duration::from_millis(1));
            }
        };
        // Whatever it sleeps until (a call ended keeps it to that call's due
        // time, when it finds none and parks), a call due sooner wakes it.
        let soon = Deadline::start(Duration::from_millis(20));
        installed.publish(soon.due());
        installed.publish(None);
        settled(&|until| until == u64::MAX);
        let call = Deadline::start(Duration::from_secs(60));
        installed.publish(call.due());
        // (`EARLY` before its budget passes.)
        let due = nanos(call.due().unwrap()) - EARLY;
        settled(&|until| until == due);
        installed.publish(None);
        // It wakes at that call's due time (a minute on), finds no call and
        // parks for good: woken early here by a call due sooner.
        let soon = Deadline::start(Duration::from_millis(20));
        installed.publish(soon.due());
        installed.publish(None);
        settled(&|until| until == u64::MAX);
    }

    /// An idle app's watchdog wakes no more: parked with no call running,
    /// it has no timer left set (one a call ended before it fired, on
    /// macOS a strict one, would wake it once more for nothing).
    #[test]
    fn an_idle_watchdog_has_no_timer_left_to_wake_it() {
        let lua = Lua::new();
        let deadline: Rc<Cell<Option<Deadline>>> = Rc::default();
        let watchdog = Watchdog::spawn();
        let installed = install_on(Some(watchdog), &lua, Some(deadline), 0, None);
        let settled = |want: &dyn Fn(u64) -> bool| {
            let start = Instant::now();
            while !want(watchdog.sleep_until.load(Ordering::SeqCst)) {
                assert!(start.elapsed() < Duration::from_secs(5), "never settled");
                std::thread::sleep(Duration::from_millis(1));
            }
        };
        // A call sets its timer, 200 ms on (less `EARLY`)...
        let call = Deadline::start(Duration::from_millis(205));
        installed.publish(call.due());
        settled(&|until| until != u64::MAX);
        // ...and a call due sooner wakes it, but ends before it looks: it
        // finds none running and parks for good.
        installed.publish(Deadline::start(Duration::ZERO).due());
        installed.publish(None);
        settled(&|until| until == u64::MAX);
        std::thread::sleep(Duration::from_millis(20));
        let wakes = watchdog.wakes.load(Ordering::SeqCst);
        // Past the first call's time: nothing woke it.
        std::thread::sleep(Duration::from_millis(400));
        assert_eq!(watchdog.wakes.load(Ordering::SeqCst), wakes, "woken idle");
    }

    /// A call past its budget has its interrupt set once: the watchdog
    /// then parks rather than waking while the call runs on, and the check
    /// leaves the interrupt set until the call ends.
    #[test]
    fn the_watchdog_sets_a_call_past_its_budget_once() {
        let lua = Lua::new();
        let deadline: Rc<Cell<Option<Deadline>>> = Rc::default();
        let watchdog = Watchdog::spawn();
        let installed = install_on(Some(watchdog), &lua, Some(deadline.clone()), 0, None);
        let call = Deadline::start(Duration::ZERO);
        deadline.set(Some(call));
        installed.publish(call.due());
        let start = Instant::now();
        // A scan marks the call fired before it sets the interrupt, and
        // `sleep_until` reads u64::MAX before the first scan too: wait for
        // all three.
        while !installed.watch.alarm.fired()
            || installed.state() != (true, true)
            || watchdog.sleep_until.load(Ordering::SeqCst) != u64::MAX
        {
            assert!(start.elapsed() < Duration::from_secs(5), "never fired");
            std::thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(installed.state(), (true, true));
        // Its budget moved later (work off the clock): checks find it not
        // exceeded and leave the interrupt set.
        deadline.set(Some(Deadline::start(Duration::from_secs(60))));
        lua.load("local n = 0 for i = 1, 1000 do n += i end")
            .exec()
            .unwrap();
        assert_eq!(installed.state(), (true, true), "set until the call ends");
        installed.publish(None);
        assert_eq!(installed.state(), (false, false));
    }

    /// Memory alarms and `large_heap_goal` operate without a watchdog thread
    /// when no time budget (`deadline: None`) is configured.
    #[test]
    fn memory_alarm_and_large_heap_goal_work_without_a_watchdog() {
        // Memory limit without time budget: collects garbage and clears the
        // interrupt without a watchdog.
        let lua = Lua::new();
        let limit = 8 << 20;
        lua.set_memory_limit(limit).unwrap();
        let installed = install(&lua, None, limit, None);
        assert!(!installed.has_watchdog());
        lua.load("big = {} for i = 1, 200000 do big[i] = i end")
            .exec()
            .unwrap();
        assert!(installed.watch.live.get() > limit / 4, "collected");
        assert!(
            installed.watch.collect_at.get() > limit / 2,
            "the alarm set again"
        );
        installed.finish_unbudgeted_call();
        assert_eq!(installed.state(), (false, false));

        // Large-heap goal without time budget: tightens after the call ends
        // via `finish_unbudgeted_call`, and respects an active outer budgeted
        // call (`due != 0`) by deferring tightening to `publish(None)`.
        let lua = Lua::new();
        let installed = install(&lua, None, 0, Some(150));
        assert!(!installed.has_watchdog());
        lua.load("big = {} for i = 1, 1500000 do big[i] = tostring(i) end")
            .exec()
            .unwrap();
        assert!(lua.used_memory() > GC_TIGHT_FROM);
        assert!(!installed.goal_is_tight(), "not during the call");
        // Simulate an active outer budgeted call: must not tighten yet.
        installed.watch.alarm.due.store(12345, Ordering::SeqCst);
        installed.finish_unbudgeted_call();
        assert!(
            !installed.goal_is_tight(),
            "deferred while outer budgeted call is active"
        );
        // Once idle (`due == 0`), unbudgeted call completion tightens.
        installed.watch.alarm.due.store(0, Ordering::SeqCst);
        installed.finish_unbudgeted_call();
        assert!(installed.goal_is_tight());
        assert_eq!(luau_goal(&installed), 150);
    }

    /// In the browser (wasm32), pending memory alarms must be serviced on the
    /// next 64-safepoint interrupt without waiting for the time-budget stride,
    /// while staying strictly VM-local so an idle VM with a pending memory
    /// alarm never forces another budgeted VM off its cheap skip path.
    #[test]
    fn wasm_memory_alarm_bypasses_time_budget_stride_without_losing_pacing() {
        let checks = Cell::new(0);
        // First check on a budgeted VM (`n == 0`): inspects the time budget.
        assert!(wasm_should_check_time(&checks, 256));
        assert_eq!(checks.get(), 1);
        // Subsequent checks on a VM with `Hook::Normal` skip immediately until
        // the stride wraps, even if another idle VM holds `Hook::Memory`.
        assert!(!wasm_should_check_time(&checks, 256));
        assert_eq!(checks.get(), 2);
        assert!(!wasm_should_check_time(&checks, 256));
        assert_eq!(checks.get(), 3);
        // Once out of time, every check inspects the time budget.
        checks.set(OUT_OF_TIME);
        assert!(wasm_should_check_time(&checks, 256));

        // Two-VM slot isolation: VM1 holds `Hook::Memory` (pending alarm on an
        // idle VM) while VM2 keeps `Hook::Normal` untouched in its own slot.
        let lua1 = Lua::new();
        let limit = 8 << 20;
        lua1.set_memory_limit(limit).unwrap();
        let vm1 = install(&lua1, None, limit, None);
        let lua2 = Lua::new();
        let deadline2: Rc<Cell<Option<Deadline>>> = Rc::default();
        let vm2 = install(&lua2, Some(deadline2), 0, None);
        let slot_of = |installed: &Installed| {
            let slot = installed.watch.alarm.slot.load(Ordering::Acquire);
            // SAFETY: the VM is alive.
            unsafe { (*slot).load(Ordering::Acquire) }
        };
        let normal_ptr =
            interrupt as unsafe extern "C-unwind" fn(*mut ffi::lua_State, c_int) as *mut c_void;
        let memory_ptr = interrupt_memory as unsafe extern "C-unwind" fn(*mut ffi::lua_State, c_int)
            as *mut c_void;
        vm1.watch.collect.set(true);
        vm1.watch.alarm.set_hook(Hook::Memory);
        vm2.watch.alarm.set_hook(Hook::Normal);
        assert_eq!(slot_of(&vm1), memory_ptr, "VM1 carries Hook::Memory");
        assert_eq!(
            slot_of(&vm2),
            normal_ptr,
            "VM2 keeps Hook::Normal, unaffected by idle VM1's pending alarm"
        );
        // Running VM1 through its `Hook::Memory` services the collection and
        // clears VM1's slot, leaving VM2's slot intact.
        lua1.load("local n = 0 for i = 1, 200 do n += i end")
            .exec()
            .unwrap();
        assert_eq!(
            slot_of(&vm1),
            std::ptr::null_mut(),
            "VM1 cleared after service"
        );
        assert_eq!(slot_of(&vm2), normal_ptr, "VM2 unchanged");
    }

    /// Suspending and restoring a parent time alarm preserves any pending
    /// memory-collection hook while disarming and re-arming the watchdog.
    #[test]
    fn suspend_and_restore_time_alarm_preserve_pending_memory_hook() {
        let lua = Lua::new();
        let limit = 8 << 20;
        lua.set_memory_limit(limit).unwrap();
        let deadline: Rc<Cell<Option<Deadline>>> = Rc::default();
        let installed = install(&lua, Some(deadline), limit, None);
        let due = Deadline::start(Duration::from_secs(10)).due().unwrap();
        installed.publish(Some(due));
        assert_eq!(installed.state(), (true, false));

        // Simulate a pending memory-collection alarm: suspending the parent's
        // time alarm disarms `due` while leaving the memory hook armed.
        unsafe { on_memory(std::ptr::from_ref(&*installed.watch).cast()) };
        let saved = installed.suspend_time_alarm();
        assert_eq!(
            installed.state(),
            (false, true),
            "due disarmed while pending memory collection keeps hook armed"
        );

        // Restoring the parent alarm re-arms `due` and keeps the pending
        // memory hook intact until the next collection runs.
        installed.restore_alarm(due, saved, Duration::ZERO);
        assert_eq!(
            installed.state(),
            (true, true),
            "restored alarm preserves pending memory collection hook"
        );

        // Running Luau services the pending collection and clears the hook,
        // leaving only the unfired parent alarm armed.
        lua.load("local n = 0 for i = 1, 200 do n += i end")
            .exec()
            .unwrap();
        assert_eq!(installed.state(), (true, false));
        installed.publish(None);
        assert_eq!(installed.state(), (false, false));
    }

    /// Suspending an already-fired parent alarm snapshots `FIRED` and
    /// `fired_at`, and restoring it immediately re-installs the hook
    /// synchronously without waiting for another watchdog scan.
    #[test]
    fn restoring_an_already_fired_parent_alarm_rearms_hook_synchronously() {
        let lua = Lua::new();
        let deadline: Rc<Cell<Option<Deadline>>> = Rc::default();
        // Install with no watchdog so nothing can arm the hook asynchronously:
        // restoration itself must restore `FIRED` and install the hook.
        let installed = install_on(None, &lua, Some(deadline), 0, None);
        let due = Deadline::start(Duration::from_secs(10)).due().unwrap();
        let fired_at = 42_000_000u64;
        installed
            .watch
            .alarm
            .fired_at
            .store(fired_at, Ordering::Relaxed);
        installed
            .watch
            .alarm
            .due
            .store(nanos(due) | FIRED, Ordering::SeqCst);
        installed.watch.alarm.set(true);
        assert!(installed.watch.alarm.fired());
        assert_eq!(installed.state(), (true, true));

        let saved = installed.suspend_time_alarm();
        assert!(!installed.watch.alarm.fired());
        assert_eq!(
            installed.state(),
            (false, false),
            "suspended alarm clears due and hook"
        );

        installed.restore_alarm(due, saved, Duration::from_millis(50));
        assert!(
            installed.watch.alarm.fired(),
            "restored alarm retains FIRED immediately"
        );
        assert_eq!(
            installed.watch.alarm.fired_at.load(Ordering::Relaxed),
            fired_at,
            "restored alarm retains original firing timestamp"
        );
        assert_eq!(
            installed.state(),
            (true, true),
            "hook restored synchronously without waiting for a watchdog scan"
        );

        installed.publish(None);
        assert_eq!(installed.state(), (false, false));
    }

    /// Resuming an unfired parent whose shifted watchdog deadline is already
    /// due arms `FIRED` and installs the hook synchronously without waiting
    /// for another watchdog scan; a future unfired deadline restores without
    /// arming the hook.
    #[test]
    fn restoring_an_overdue_unfired_parent_alarm_arms_hook_synchronously() {
        let lua = Lua::new();
        let deadline: Rc<Cell<Option<Deadline>>> = Rc::default();
        // No watchdog thread: restoration itself must arm the overdue parent.
        let installed = install_on(None, &lua, Some(deadline), 0, None);

        // Future unfired parent: suspend + restore leaves it unfired & hook-free.
        let future = Deadline::start(Duration::from_secs(10)).due().unwrap();
        installed.publish(Some(future));
        let saved_future = installed.suspend_time_alarm();
        installed.restore_alarm(future, saved_future, Duration::ZERO);
        assert!(!installed.watch.alarm.fired());
        assert_eq!(installed.state(), (true, false));

        // Overdue unfired parent (`due <= now`): suspend + restore marks FIRED
        // and installs the hook synchronously.
        let overdue = Deadline::start(Duration::ZERO).due().unwrap();
        let saved_overdue = installed.suspend_time_alarm();
        assert!(!installed.watch.alarm.fired());
        assert_eq!(installed.state(), (false, false));
        installed.restore_alarm(overdue, saved_overdue, Duration::ZERO);
        assert!(
            installed.watch.alarm.fired(),
            "overdue parent marked FIRED synchronously"
        );
        assert_eq!(
            installed.state(),
            (true, true),
            "overdue parent hook installed synchronously without watchdog scan"
        );

        installed.publish(None);
        assert_eq!(installed.state(), (false, false));
    }

    /// Saving and restoring browser check pacing state across unbudgeted
    /// nested calls preserves check progress (so repeated short tasks cannot
    /// starve a budgeted parent's stride), shifts `looked` forward by the
    /// paused wall duration (so long unbudgeted tasks do not crush the stride),
    /// and preserves `OUT_OF_TIME` and `None`.
    #[test]
    fn wasm_looks_save_and_restore_preserve_progress_and_out_of_time() {
        let now = Instant::now();
        let looks = WasmLooks {
            checks: Cell::new(1),
            stride: Cell::new(4),
            first: Cell::new(16),
            looked: Cell::new(Some(now)),
            call_first: Cell::new(16),
        };
        // Advance through 3 checks interleaved with save/restore cycles (as if
        // an unbudgeted callback ran and even overwrote `looks` in between):
        // progress accumulates until the 4th check triggers a clock lookup.
        for expected_next in [2, 3, 0] {
            assert!(!looks.should_check_time());
            assert_eq!(looks.checks.get(), expected_next);
            let saved = looks.save();
            // Simulate a nested call clobbering `WASM_LOOKS`.
            looks.checks.set(1);
            looks.stride.set(256);
            looks.first.set(256);
            looks.looked.set(None);
            looks.call_first.set(256);
            looks.restore_shifted(saved, Duration::ZERO);
            assert_eq!(looks.save(), saved);
        }
        assert!(
            looks.should_check_time(),
            "accumulated checks across suspensions trigger a clock lookup"
        );

        // Shifting `looked` forward by the paused duration excludes suspended
        // callback time while leaving counter, stride, and `first` intact.
        let paused = Duration::from_millis(150);
        let saved = looks.save();
        looks.restore_shifted(saved, paused);
        assert_eq!(looks.looked.get(), now.checked_add(paused));
        assert_eq!(looks.stride.get(), saved.stride);
        assert_eq!(looks.first.get(), saved.first);

        // `None` (lazy deadline not yet started) stays `None` when shifted.
        looks.looked.set(None);
        let lazy_saved = looks.save();
        looks.restore_shifted(lazy_saved, paused);
        assert_eq!(looks.looked.get(), None);

        // `OUT_OF_TIME` also survives save/restore intact.
        looks.checks.set(OUT_OF_TIME);
        let oot = looks.save();
        looks.checks.set(1);
        looks.restore_shifted(oot, paused);
        assert_eq!(looks.checks.get(), OUT_OF_TIME);
        assert!(looks.should_check_time());
    }
}
