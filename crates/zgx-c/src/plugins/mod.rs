//! Plugins: wasm modules written with zgx's Odin bindings (built for
//! `wasi_wasm64p32`, Odin's `int` the 64 bits it is natively; their `main`
//! calling `ui.plugin(app)`), shown where the app puts their views.
//!
//! A plugin calls zgx as an app does: its imports (module `zgx`) are every
//! function of zgx's C interface, each translated at the edge
//! (`imports.rs`, written by `tests/plugin_generated.rs` from the headers).
//! Its pointers are offsets into its own memory, rebased to where that
//! memory lies in this process; what zgx gives back (a runtime, a state, a
//! view) it holds as a handle; what it gives zgx to call is called back
//! through its own exports, one for each kind of function
//! (`zgx_guest_<kind>`, `bindings/odin/zgx/guest_generated.odin`), with
//! what zgx hands such a function copied into the plugin's memory. The
//! system is theirs as an app's is: WASI, with every folder, the
//! environment and standard streams.

use std::{
    any::Any,
    cell::Cell,
    collections::HashMap,
    ffi::c_void,
    ptr,
    sync::{
        Condvar, Mutex, RwLock,
        atomic::{AtomicBool, Ordering},
    },
};

use wasmtime::{
    AsContextMut, Caller, Config, Engine, Func, Instance, Linker, Memory, Module, Store,
    StoreContextMut, TypedFunc, Val,
};
use zgx::{compose::View, reactive::Runtime};

#[rustfmt::skip]
mod imports;
mod special;

pub struct Plugin {
    gate: Gate,
    store: Store<Guest>,
    view: Option<TypedFunc<u32, u32>>,
    runtime: u32,
    index: u32,
}

/// What a call keeps here, and the rooms it made in the plugin's memory.
type Lent = (Vec<Box<dyn Any>>, Vec<u32>);

pub struct Guest {
    handles: Vec<usize>,
    held: HashMap<usize, u32>,
    memory: Option<Memory>,
    instance: Option<Instance>,
    exports: HashMap<&'static str, Func>,
    alloc: Option<TypedFunc<(u32, u32), u32>>,
    free: Option<TypedFunc<u32, ()>>,
    plugin: *mut Plugin,
    index: u32,
    /// What zgx lent the plugin, copied into its memory once: the host
    /// address, and where and how much room it has there.
    mirrors: HashMap<usize, (u32, u32)>,
    /// What a function of the plugin's gave zgx, and what zgx handed it
    /// (copied into its memory), kept until it's called again.
    lent: HashMap<u64, Lent>,
    /// Functions given with no `free`, made once for each.
    shared: HashMap<([u32; 8], u32, u32), usize>,
    /// The last `EXTRA_MAP`'s word, which says what its `EXTRA_MAP_TO`'s are.
    map_word: u32,
    wasi: wasmtime_wasi::p1::WasiP1Ctx,
}

// SAFETY: a plugin runs on one thread at a time, its `Gate` says which.
unsafe impl Send for Guest {}

impl Guest {
    pub(crate) fn hold(&mut self, host: usize) -> u32 {
        if host == 0 {
            return 0;
        }
        if let Some(&h) = self.held.get(&host) {
            return h;
        }
        self.handles.push(host);
        let h = self.handles.len() as u32;
        self.held.insert(host, h);
        h
    }

    pub(crate) fn host(&self, handle: u32) -> usize {
        match handle {
            0 => 0,
            h => self.handles.get(h as usize - 1).copied().unwrap_or(0),
        }
    }
}

/// Plugins by index: a property's function names its plugin so.
static PLUGINS: RwLock<Vec<usize>> = RwLock::new(Vec::new());

thread_local! {
    /// The plugin call running now on this thread, innermost: where a
    /// function zgx calls back while a plugin is inside zgx runs, through
    /// that call's own store.
    static INSIDE: Cell<*mut c_void> = const { Cell::new(ptr::null_mut()) };
}

/// A plugin's call into zgx, its store the one callbacks use until zgx
/// returns.
pub(crate) struct Inside(*mut c_void);

impl Inside {
    pub fn of(caller: &mut Caller<'_, Guest>) -> Self {
        Inside(caller as *mut Caller<'_, Guest> as *mut c_void)
    }

    pub fn run<R>(&self, f: impl FnOnce() -> R) -> R {
        let caller = self.0 as *mut Caller<'_, Guest>;
        // SAFETY: the plugin calling, live and this thread's.
        unsafe {
            let gate = &*ptr::addr_of!((*(*caller).data().plugin).gate);
            if gate.told.load(Ordering::Acquire) {
                let told = std::mem::take(&mut gate.lock().told);
                gate.told.store(false, Ordering::Release);
                deliver((*caller).as_context_mut(), told);
            }
        }
        let before = INSIDE.replace(self.0);
        let r = f();
        INSIDE.set(before);
        r
    }
}

/// Who runs a plugin now (one thread at a time, calling back into it as
/// deep as it likes), and what other threads told it meanwhile.
#[derive(Default)]
pub(crate) struct Gate {
    held: Mutex<Held>,
    free: Condvar,
    told: AtomicBool,
}

#[derive(Default)]
struct Held {
    by: usize,
    depth: u32,
    told: Vec<Told>,
}

/// A function of the plugin's called with only its words from another
/// thread while the plugin ran on its own: called there, as it next calls
/// zgx or as its call ends.
struct Told(&'static str, Vec<Val>);

// SAFETY: only numbers.
unsafe impl Send for Told {}

thread_local! {
    static THREAD: u8 = const { 0 };
}

fn this_thread() -> usize {
    THREAD.with(|t| t as *const u8 as usize)
}

impl Gate {
    fn lock(&self) -> std::sync::MutexGuard<'_, Held> {
        self.held.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// The plugin, this thread's to call until what it gives is dropped:
/// at once on the thread running it, or once it's free. With `told` (a
/// function's export and words) and the plugin running on another thread,
/// it's called there and this is none; none too for a plugin let go.
///
/// # Safety
/// `plugin` is null or live.
pub(crate) unsafe fn enter(
    plugin: *mut Plugin,
    told: Option<(&'static str, &[Val])>,
) -> Option<Entered> {
    if plugin.is_null() {
        return None;
    }
    // SAFETY: the caller's: live; the gate is shared between threads.
    let gate = unsafe { &*ptr::addr_of!((*plugin).gate) };
    let me = this_thread();
    let mut held = gate.lock();
    loop {
        if held.by == me {
            held.depth += 1;
            break;
        }
        if held.by == 0 {
            held.by = me;
            held.depth = 1;
            break;
        }
        if let Some((name, args)) = told {
            held.told.push(Told(name, args.to_vec()));
            gate.told.store(true, Ordering::Release);
            return None;
        }
        held = gate.free.wait(held).unwrap_or_else(|e| e.into_inner());
    }
    Some(Entered(plugin))
}

/// A thread's turn with a plugin.
pub(crate) struct Entered(*mut Plugin);

impl Drop for Entered {
    fn drop(&mut self) {
        // SAFETY: live while entered.
        let gate = unsafe { &*ptr::addr_of!((*self.0).gate) };
        loop {
            let mut held = gate.lock();
            if held.depth > 1 {
                held.depth -= 1;
                return;
            }
            let told = std::mem::take(&mut held.told);
            gate.told.store(false, Ordering::Release);
            if told.is_empty() {
                held.by = 0;
                held.depth = 0;
                drop(held);
                gate.free.notify_all();
                return;
            }
            drop(held);
            // SAFETY: still this thread's, nothing of it running.
            unsafe { deliver(store(self.0), told) };
        }
    }
}

/// Calls what other threads told the plugin.
fn deliver(cx: StoreContextMut<'_, Guest>, told: Vec<Told>) {
    let mut e = Edge::new(cx);
    for Told(name, args) in told {
        e.call(name, &args, 0);
    }
}

/// The store to call `plugin` through: the call into zgx running now, or
/// the plugin's own.
///
/// # Safety
/// `plugin` is live; any call `INSIDE` names is still running, below this.
pub(crate) unsafe fn store<'a>(plugin: *mut Plugin) -> StoreContextMut<'a, Guest> {
    let caller = INSIDE.get() as *mut Caller<'a, Guest>;
    // SAFETY: the caller's.
    unsafe {
        if caller.is_null() || (*caller).data().plugin != plugin {
            (*plugin).store.as_context_mut()
        } else {
            (*caller).as_context_mut()
        }
    }
}

/// A call crossing the edge: the plugin's memory, read and written in
/// place, and what lives until the call is over.
pub(crate) struct Edge<'a> {
    pub cx: StoreContextMut<'a, Guest>,
    pub base: *mut u8,
    pub keep: Vec<Box<dyn Any>>,
    /// Whether what's copied into the plugin stays there (what zgx gave
    /// back, the plugin's to read when it likes) or goes as the call ends
    /// (what a function of the plugin's is called with).
    pub kept: bool,
    made: Vec<u32>,
}

impl<'a> Edge<'a> {
    pub fn new(mut cx: StoreContextMut<'a, Guest>) -> Self {
        let base = match cx.data().memory {
            Some(m) => m.data_ptr(&mut cx),
            None => ptr::null_mut(),
        };
        Edge {
            cx,
            base,
            keep: Vec::new(),
            kept: false,
            made: Vec::new(),
        }
    }

    pub fn plugin(&self) -> *mut Plugin {
        self.cx.data().plugin
    }

    pub fn index(&self) -> u32 {
        self.cx.data().index
    }

    /// Where the plugin's `at` lies in this process (null for 0).
    pub fn ptr(&self, at: u32) -> *mut c_void {
        if at == 0 {
            ptr::null_mut()
        } else {
            self.base.wrapping_add(at as usize) as *mut c_void
        }
    }

    pub fn handle(&self, h: u32) -> *mut c_void {
        self.cx.data().host(h) as *mut c_void
    }

    pub fn hold(&mut self, p: *const c_void) -> u32 {
        self.cx.data_mut().hold(p as usize)
    }

    /// # Safety
    /// `at` is in the plugin's memory, `size_of::<T>()` bytes on.
    pub unsafe fn rd<T: Copy>(&self, at: u32) -> T {
        // SAFETY: the caller's.
        unsafe { ptr::read_unaligned(self.base.add(at as usize) as *const T) }
    }

    /// # Safety
    /// As `rd`'s.
    pub unsafe fn wr<T: Copy>(&self, at: u32, v: T) {
        // SAFETY: the caller's.
        unsafe { ptr::write_unaligned(self.base.add(at as usize) as *mut T, v) }
    }

    fn alloc(&mut self, size: usize, align: usize) -> u32 {
        let Some(alloc) = self.cx.data().alloc.clone() else {
            return 0;
        };
        let at = alloc
            .call(&mut self.cx, (size.max(1) as u32, align.max(1) as u32))
            .unwrap_or(0);
        if at != 0 {
            // SAFETY: `size` bytes the plugin just gave.
            unsafe { ptr::write_bytes(self.base.add(at as usize), 0, size) };
        }
        at
    }

    /// `size` bytes of the plugin's memory, zeroed: freed as the edge ends,
    /// or, `kept`, there for good (the same room again for the same `key`,
    /// where it's big enough).
    pub fn room(&mut self, key: *const c_void, size: usize, align: usize) -> u32 {
        if !self.kept {
            let at = self.alloc(size, align);
            if at != 0 {
                self.made.push(at);
            }
            return at;
        }
        if !key.is_null()
            && let Some(&(at, cap)) = self.cx.data().mirrors.get(&(key as usize))
            && cap as usize >= size
        {
            // SAFETY: `cap` bytes the plugin gave.
            unsafe { ptr::write_bytes(self.base.add(at as usize), 0, size) };
            return at;
        }
        let at = self.alloc(size, align);
        if !key.is_null() && at != 0 {
            self.cx
                .data_mut()
                .mirrors
                .insert(key as usize, (at, size as u32));
        }
        at
    }

    /// `len` bytes at `p`, copied into the plugin's memory (0 for null).
    pub fn out(&mut self, p: *const c_void, len: usize, align: usize) -> u32 {
        if p.is_null() {
            return 0;
        }
        let at = self.room(p, len, align);
        if at != 0 && len > 0 {
            // SAFETY: `len` bytes each side.
            unsafe { ptr::copy_nonoverlapping(p as *const u8, self.base.add(at as usize), len) };
        }
        at
    }

    /// `n` `T`s at `p`, each written into the plugin's memory by `f`,
    /// `size` bytes apart there.
    pub fn out_with<T>(
        &mut self,
        p: *const c_void,
        n: usize,
        size: u32,
        align: usize,
        f: impl Fn(&mut Edge<'a>, &T, u32),
    ) -> u32 {
        if p.is_null() {
            return 0;
        }
        let at = self.room(p, n * size as usize, align);
        if at == 0 {
            return 0;
        }
        for k in 0..n {
            // SAFETY: `n` `T`s at `p`, as the caller says.
            let v = unsafe { &*(p as *const T).add(k) };
            f(self, v, at + k as u32 * size);
        }
        at
    }

    /// The plugin's `n` things at `g`, `size` bytes apart, each made here
    /// by `f`: kept as long as the edge's keeping is (null for 0).
    pub fn array<T: 'static>(
        &mut self,
        g: u32,
        n: usize,
        size: u32,
        f: impl Fn(&mut Edge<'a>, u32) -> T,
    ) -> *mut c_void {
        if g == 0 {
            return ptr::null_mut();
        }
        let v: Vec<T> = (0..n).map(|k| f(self, g + k as u32 * size)).collect();
        self.keep_vec(v)
    }

    /// `len` bytes of the plugin's `at`, copied out to `to`.
    pub fn copy_out(&self, at: u32, to: *mut c_void, len: usize) {
        if at != 0 && !to.is_null() && len > 0 {
            // SAFETY: `len` bytes each side.
            unsafe { ptr::copy_nonoverlapping(self.base.add(at as usize), to as *mut u8, len) };
        }
    }

    pub fn keep<T: 'static>(&mut self, v: T) -> *mut c_void {
        let mut b = Box::new(v);
        let p = &mut *b as *mut T as *mut c_void;
        self.keep.push(b);
        p
    }

    pub fn keep_vec<T: 'static>(&mut self, mut v: Vec<T>) -> *mut c_void {
        if v.is_empty() {
            return ptr::NonNull::<T>::dangling().as_ptr() as *mut c_void;
        }
        let p = v.as_mut_ptr() as *mut c_void;
        self.keep.push(Box::new(v));
        p
    }

    /// The plugin's export `name` called with `args`; its result.
    pub fn call(&mut self, name: &'static str, args: &[Val], results: usize) -> Option<Val> {
        let f = match self.cx.data().exports.get(name) {
            Some(f) => *f,
            None => {
                let instance = self.cx.data().instance?;
                let Some(f) = instance.get_func(&mut self.cx, name) else {
                    eprintln!("zgx: a plugin has no {name}");
                    return None;
                };
                self.cx.data_mut().exports.insert(name, f);
                f
            }
        };
        let mut out = [Val::I32(0)];
        match f.call(&mut self.cx, args, &mut out[..results]) {
            Ok(()) => Some(out[0]),
            Err(e) => {
                eprintln!("zgx: a plugin's function failed: {e:?}");
                None
            }
        }
    }

    /// What it keeps, and the room it made in the plugin's memory, kept on
    /// until the function `key` names is called again: what zgx reads after
    /// a function it called returns (a row's tree, a text), and what the
    /// function was handed, which zgx lends as long.
    pub fn lend(&mut self, key: u64) {
        let kept = (
            std::mem::take(&mut self.keep),
            std::mem::take(&mut self.made),
        );
        if let Some((_, rooms)) = self.cx.data_mut().lent.insert(key, kept) {
            self.made = rooms;
        }
    }
}

impl Drop for Edge<'_> {
    fn drop(&mut self) {
        // What's kept and not lent goes with the call (a call's arguments,
        // which zgx reads before it returns).
        let Some(free) = self.cx.data().free.clone() else {
            return;
        };
        for at in std::mem::take(&mut self.made) {
            let _ = free.call(&mut self.cx, at);
        }
    }
}

/// Functions a plugin gave zgx to call, with what it gave with them: what
/// zgx calls them with in place of the plugin's own `data`.
pub(crate) struct Calls {
    pub plugin: *mut Plugin,
    pub fns: [u32; 8],
    pub data: u32,
    pub user: u32,
    pub free: u32,
}

impl Calls {
    /// Freed by [`free_calls`], which zgx is given with them.
    pub fn make(
        plugin: *mut Plugin,
        fns: [u32; 8],
        data: u32,
        user: u32,
        free: u32,
    ) -> *mut c_void {
        Box::into_raw(Box::new(Calls {
            plugin,
            fns,
            data,
            user,
            free,
        })) as *mut c_void
    }

    /// Given with no `free`: made once for each, and kept with the plugin.
    pub fn shared(plugin: *mut Plugin, fns: [u32; 8], data: u32, user: u32) -> *mut c_void {
        if fns.iter().all(|f| *f == 0) {
            return ptr::null_mut();
        }
        // SAFETY: a live plugin's.
        let guest = unsafe { (*plugin).store.data_mut() };
        *guest.shared.entry((fns, data, user)).or_insert_with(|| {
            Box::into_raw(Box::new(Calls {
                plugin,
                fns,
                data,
                user,
                free: 0,
            })) as usize
        }) as *mut c_void
    }
}

/// zgx's `zgx_free` for what `Calls::make` made: the plugin's own free,
/// then the calls themselves.
pub(crate) unsafe extern "C" fn free_calls(data: *mut c_void, _: *mut c_void) {
    if data.is_null() {
        return;
    }
    // SAFETY: made by `Calls::make`, freed once (zgx's promise).
    let calls = unsafe { Box::from_raw(data as *mut Calls) };
    if calls.free != 0 {
        let args = [
            Val::I32(calls.free as i32),
            Val::I32(calls.data as i32),
            Val::I32(calls.user as i32),
        ];
        // SAFETY: the plugin is live while zgx holds its functions.
        let Some(_entered) = (unsafe { enter(calls.plugin, Some(("zgx_guest_zgx_free", &args))) })
        else {
            return;
        };
        // SAFETY: as above.
        let mut e = Edge::new(unsafe { store(calls.plugin) });
        e.call("zgx_guest_zgx_free", &args, 0);
    }
}

/// A trampoline's `K` for a property's function: its `data` and `user`
/// are the plugin and function, and the plugin's own data and user.
pub(crate) const PACKED: usize = 8;

/// The words a property's function crosses as (`a`, `b`, `c`).
pub(crate) fn packed(index: u32, f: u32, data: u32, user: u32) -> (u64, u64, u64) {
    (
        zgx_script::native::bridged_fn(),
        (index as u64) << 32 | f as u64,
        (data as u64) << 32 | user as u64,
    )
}

/// The plugin, its function, and its data and user for a trampoline's
/// call: `K` the function's place among its `Calls`, or `PACKED`. And a
/// key for what it lends.
///
/// # Safety
/// `data` is what a trampoline of `K` was given with.
pub(crate) unsafe fn target<const K: usize>(
    data: *mut c_void,
    user: *mut c_void,
) -> (*mut Plugin, u32, u32, u32, u64) {
    if K == PACKED {
        let (d, u) = (data as u64, user as u64);
        let plugin = PLUGINS
            .read()
            .map_or(0, |p| p.get((d >> 32) as usize).copied().unwrap_or(0));
        return (
            plugin as *mut Plugin,
            d as u32,
            (u >> 32) as u32,
            u as u32,
            d,
        );
    }
    // SAFETY: made by `Calls`, as the caller says.
    let calls = unsafe { &*(data as *const Calls) };
    (
        calls.plugin,
        calls.fns[K],
        calls.data,
        calls.user,
        data as u64 ^ (K as u64) << 56,
    )
}

fn engine() -> &'static Engine {
    static ENGINE: std::sync::OnceLock<Engine> = std::sync::OnceLock::new();
    ENGINE.get_or_init(|| {
        let mut config = Config::new();
        // Rebased pointers stay where they are as the plugin's memory grows.
        config.memory_may_move(false);
        Engine::new(&config).expect("Wasmtime's configuration")
    })
}

fn load(runtime: *const Runtime, wasm: &[u8]) -> wasmtime::Result<Box<Plugin>> {
    zgx_script::native::bridge(imports::bridged);
    let module = Module::new(engine(), wasm)?;
    let mut linker = Linker::new(engine());
    imports::link(&mut linker)?;
    odin_env(&mut linker)?;
    wasmtime_wasi::p1::add_to_linker_sync(&mut linker, |g: &mut Guest| &mut g.wasi)?;
    libm(&mut linker)?;
    linker.define_unknown_imports_as_traps(&module)?;
    let guest = Guest {
        handles: Vec::new(),
        held: HashMap::new(),
        memory: None,
        instance: None,
        exports: HashMap::new(),
        alloc: None,
        free: None,
        plugin: ptr::null_mut(),
        index: 0,
        mirrors: HashMap::new(),
        lent: HashMap::new(),
        shared: HashMap::new(),
        map_word: 0,
        wasi: system()?,
    };
    let mut plugin = Box::new(Plugin {
        gate: Gate::default(),
        store: Store::new(engine(), guest),
        view: None,
        runtime: 0,
        index: 0,
    });
    let raw: *mut Plugin = &mut *plugin;
    let index = {
        let mut all = PLUGINS.write().unwrap_or_else(|e| e.into_inner());
        all.push(raw as usize);
        all.len() as u32 - 1
    };
    plugin.index = index;
    plugin.store.data_mut().plugin = raw;
    plugin.store.data_mut().index = index;
    let instance = linker.instantiate(&mut plugin.store, &module)?;
    let memory = instance
        .get_memory(&mut plugin.store, "memory")
        .ok_or_else(|| wasmtime::Error::msg("a plugin exports its memory"))?;
    let alloc = instance.get_typed_func::<(u32, u32), u32>(&mut plugin.store, "zgx_guest_alloc")?;
    let free = instance.get_typed_func::<u32, ()>(&mut plugin.store, "zgx_guest_free")?;
    let view = instance.get_typed_func::<u32, u32>(&mut plugin.store, "zgx_guest_view")?;
    let g = plugin.store.data_mut();
    g.memory = Some(memory);
    g.instance = Some(instance);
    g.alloc = Some(alloc);
    g.free = Some(free);
    plugin.view = Some(view);
    plugin.runtime = plugin.store.data_mut().hold(runtime as usize);
    let start = instance
        .get_func(&mut plugin.store, "_start")
        .ok_or_else(|| wasmtime::Error::msg("a plugin has a `main`"))?;
    let mut code = [Val::I32(0)];
    let returns = start.ty(&plugin.store).results().len().min(1);
    {
        // SAFETY: live, in its box.
        let _entered = unsafe { enter(raw, None) };
        // SAFETY: entered.
        match start.call(unsafe { &mut (*raw).store }, &[], &mut code[..returns]) {
            Ok(()) => {}
            // A `main` that exits with 0 ended as one that returns.
            Err(e)
                if e.downcast_ref::<wasmtime_wasi::I32Exit>()
                    .is_some_and(|exit| exit.0 == 0) => {}
            Err(e) => return Err(e),
        }
    }
    match code[0].i32() {
        Some(0) | None => Ok(plugin),
        Some(n) => Err(wasmtime::Error::msg(format!(
            "the plugin's `main` ended with {n}"
        ))),
    }
}

/// The system as an app has it: every folder, the environment and standard
/// streams. Odin's `wasi` paths are the root's (it reads `/a`
/// and `a` alike): absolute ones are an app's own.
fn system() -> wasmtime::Result<wasmtime_wasi::p1::WasiP1Ctx> {
    use wasmtime_wasi::{FsPerms, WasiCtxBuilder};
    let mut b = WasiCtxBuilder::new();
    // Its arguments are its own (none): the app's are the app's.
    b.inherit_stdio()
        .inherit_env()
        .arg("plugin")
        .inherit_network()
        .allow_ip_name_lookup(true);
    if cfg!(windows) {
        for drive in b'A'..=b'Z' {
            let root = format!("{}:\\", drive as char);
            if std::path::Path::new(&root).exists() {
                b.preopened_dir(&root, format!("{}:/", drive as char), FsPerms::ReadWrite)?;
            }
        }
    } else {
        b.preopened_dir("/", "/", FsPerms::ReadWrite)?;
    }
    Ok(b.build_p1())
}

/// The C math Odin's `wasi` builds call (module `env`), as a C library
/// gives it, in `f64` and `f32` (`sinf`).
fn libm(linker: &mut Linker<Guest>) -> wasmtime::Result<()> {
    macro_rules! one {
        ($($name:ident: $f:expr),* $(,)?) => {$(
            linker.func_wrap("env", stringify!($name), |x: f64| -> f64 { $f(x) })?;
            linker.func_wrap("env", concat!(stringify!($name), "f"), |x: f32| -> f32 { $f(x as f64) as f32 })?;
        )*};
    }
    macro_rules! two {
        ($($name:ident: $f:expr),* $(,)?) => {$(
            linker.func_wrap("env", stringify!($name), |x: f64, y: f64| -> f64 { $f(x, y) })?;
            linker.func_wrap("env", concat!(stringify!($name), "f"), |x: f32, y: f32| -> f32 { $f(x as f64, y as f64) as f32 })?;
        )*};
    }
    one!(
        sin: f64::sin, cos: f64::cos, tan: f64::tan, asin: f64::asin, acos: f64::acos, atan: f64::atan,
        sinh: f64::sinh, cosh: f64::cosh, tanh: f64::tanh, asinh: f64::asinh, acosh: f64::acosh, atanh: f64::atanh,
        exp: f64::exp, exp2: f64::exp2, expm1: f64::exp_m1, log: f64::ln, log2: f64::log2, log10: f64::log10,
        log1p: f64::ln_1p, sqrt: f64::sqrt, cbrt: f64::cbrt, floor: f64::floor, ceil: f64::ceil,
        trunc: f64::trunc, round: f64::round, fabs: f64::abs,
    );
    two!(pow: f64::powf, atan2: f64::atan2, fmod: |x: f64, y: f64| x % y, hypot: f64::hypot, fmin: f64::min, fmax: f64::max, copysign: f64::copysign);
    linker.func_wrap("env", "fma", |x: f64, y: f64, z: f64| x.mul_add(y, z))?;
    linker.func_wrap("env", "fmaf", |x: f32, y: f32, z: f32| x.mul_add(y, z))?;
    linker.func_wrap("env", "ldexp", |x: f64, e: i32| x * 2f64.powi(e))?;
    linker.func_wrap("env", "ldexpf", |x: f32, e: i32| x * 2f32.powi(e))?;
    Ok(())
}

/// What Odin's `js` runtime asks of its host (`odin.js`'s
/// `odin_env`): a place to write, random bytes, the time, sleep, the math
/// wasm has no instruction for, and ways to stop.
fn odin_env(linker: &mut Linker<Guest>) -> wasmtime::Result<()> {
    let m = "odin_env";
    linker.func_wrap(m, "sin", |x: f64| x.sin())?;
    linker.func_wrap(m, "cos", |x: f64| x.cos())?;
    linker.func_wrap(m, "pow", |x: f64, p: f64| x.powf(p))?;
    linker.func_wrap(m, "fmuladd", |a: f64, b: f64, c: f64| a.mul_add(b, c))?;
    linker.func_wrap(m, "ln", |x: f64| x.ln())?;
    linker.func_wrap(m, "exp", |x: f64| x.exp())?;
    linker.func_wrap(m, "time_now", || {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos() as i64)
    })?;
    linker.func_wrap(m, "tick_now", || {
        static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
        START
            .get_or_init(std::time::Instant::now)
            .elapsed()
            .as_secs_f64()
            * 1000.0
    })?;
    linker.func_wrap(m, "time_sleep", |ms: u32| {
        std::thread::sleep(std::time::Duration::from_millis(ms as u64))
    })?;
    linker.func_wrap(m, "abort", || -> wasmtime::Result<()> {
        Err(wasmtime::Error::msg("the plugin aborted"))
    })?;
    linker.func_wrap(m, "trap", || -> wasmtime::Result<()> {
        Err(wasmtime::Error::msg("the plugin trapped"))
    })?;
    linker.func_wrap(m, "exit", |code: u32| -> wasmtime::Result<()> {
        Err(wasmtime::Error::msg(format!(
            "the plugin exited ({})",
            code as i32
        )))
    })?;
    linker.func_wrap(
        "odin_env",
        "write",
        |mut caller: Caller<'_, Guest>, _fd: u32, at: u32, len: u64| {
            let e = Edge::new(caller.as_context_mut());
            if at != 0 {
                // SAFETY: `len` bytes of the plugin's memory, as it says.
                let bytes =
                    unsafe { std::slice::from_raw_parts(e.base.add(at as usize), len as usize) };
                eprint!("{}", String::from_utf8_lossy(bytes));
            }
        },
    )?;
    linker.func_wrap(
        "odin_env",
        "rand_bytes",
        |mut caller: Caller<'_, Guest>, at: u32, len: u64| {
            let e = Edge::new(caller.as_context_mut());
            let mut seed = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0x9E37_79B9_7F4A_7C15, |d| d.as_nanos() as u64);
            for i in 0..len as u32 {
                seed = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
                let mut z = seed;
                z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
                z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
                // SAFETY: `len` bytes of the plugin's memory, as it says.
                unsafe { e.wr(at + i, (z ^ (z >> 31)) as u8) };
            }
        },
    )?;
    Ok(())
}

/// Loads the plugin `wasm` (`len` bytes) into `runtime`, running its `main`;
/// null when it isn't a plugin or its `main` failed (said on stderr).
///
/// # Safety
/// `runtime` is live, `wasm` holds `len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_plugin_load(
    runtime: *const Runtime,
    wasm: *const u8,
    len: usize,
) -> *mut Plugin {
    // SAFETY: the caller's.
    let bytes = unsafe { std::slice::from_raw_parts(wasm, len) };
    match load(runtime, bytes) {
        Ok(plugin) => Box::into_raw(plugin),
        Err(e) => {
            eprintln!("zgx: the plugin didn't load: {e:?}");
            ptr::null_mut()
        }
    }
}

/// The view a plugin's `ui.plugin` build makes, as `zgx_view_build`'s;
/// null when it made none.
///
/// # Safety
/// `plugin` came from `zgx_plugin_load`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_plugin_view(plugin: *mut Plugin) -> *mut View {
    // SAFETY: the caller's.
    let Some(_entered) = (unsafe { enter(plugin, None) }) else {
        return ptr::null_mut();
    };
    // SAFETY: the caller's, and entered.
    let (view, runtime, store) = unsafe {
        (
            (*plugin).view.clone(),
            (*plugin).runtime,
            &mut (*plugin).store,
        )
    };
    let Some(view) = view else {
        return ptr::null_mut();
    };
    match view.call(&mut *store, runtime) {
        Ok(h) => store.data().host(h) as *mut View,
        Err(e) => {
            eprintln!("zgx: the plugin's view failed: {e:?}");
            ptr::null_mut()
        }
    }
}

/// Ends `plugin`, its memory and handles.
///
/// # Safety
/// `plugin` came from `zgx_plugin_load`, and nothing it gave zgx is still
/// to be called.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_plugin_free(plugin: *mut Plugin) {
    if plugin.is_null() {
        return;
    }
    // Once no other thread runs it; what it was told meanwhile goes unsaid.
    // SAFETY: the caller's.
    std::mem::forget(unsafe { enter(plugin, None) });
    // SAFETY: the caller's.
    let plugin = unsafe { Box::from_raw(plugin) };
    if let Ok(mut all) = PLUGINS.write()
        && let Some(p) = all.get_mut(plugin.index as usize)
    {
        *p = 0;
    }
    for calls in plugin.store.data().shared.values() {
        // SAFETY: made by `Calls::shared`, the plugin's alone.
        drop(unsafe { Box::from_raw(*calls as *mut Calls) });
    }
}
