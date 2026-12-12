//! What scripts and native code add at the app: one registry per runtime
//! (`Runtime::extension`, made by the first owner that adds anything),
//! every addition held under its owner, not frozen into one load.
//!
//! A script is an owner by its host and its identity (`Entry::identity`:
//! a file script's path from the app's folder, a code script's name): a
//! whole load holds what each script it runs added (`ui.contribute`,
//! `ui.filter`), so what a script no longer loaded had added is gone; a
//! partial reload replaces the root script's alone. A script's additions
//! apply at its own host's app. Native code (Rust, C, Odin) makes owners of
//! its own (`Composition::owner`), which add and take back while the app
//! shows, which loads leave as they are, and which apply at every host
//! that reads the registry. The lowering reads a snapshot of it, indexed
//! as before (`lower::Index`, `node::Slots`), so an element pays what it
//! paid when contributions were collected per load: nothing registered,
//! one length compare.
//!
//! Order on a target never comes from when an owner registered (which is
//! load order): entries are ordered by their priority (0 unless
//! given), then by their owner (`OwnerKey`: scripts by host and identity,
//! then native owners by name), then as their owner added them. Where
//! several replace one element, the last in that order shows.
//!
//! What changes the registry while an interface builds (a contribution's
//! builder, a filter, a component adding through native code) waits: it
//! applies as the build ends, all of it as one change (`Hold`).

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap};
use std::rc::{Rc, Weak};

use crate::node::{HookContribution, Node, Slots};
use crate::script_only::ScriptOnly;

/// Who added an entry. Ordered as derived: a native owner named as a
/// script's file is still another owner.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum OwnerKey {
    /// A script of host `host` (`Inner::id`), by its identity.
    Script { host: u64, id: Rc<str> },
    /// An owner native code made, by its name.
    Native { id: Rc<str> },
}

/// What one owner added: to named slots (each with the script's name,
/// which `ui.slot { from }` reads), and at the app's elements. A script's
/// nodes drop by the script side (`ScriptOnly`): native owners' calls
/// reach this, and link none of the script engine for it.
#[derive(Default)]
struct Owned {
    slots: Vec<(String, Rc<str>, ScriptOnly<Rc<Node>>)>,
    hooks: Vec<Rc<HookContribution>>,
}

/// A change native code made while an interface built, applied as it
/// ends.
enum Change {
    Add(u64, Rc<HookContribution>),
    Retract(u64),
}

thread_local! {
    /// How many builds hold changes (`Hold`), and the registries holding
    /// some.
    static HELD: Cell<u32> = const { Cell::new(0) };
    static WAITING: RefCell<Vec<Weak<Registry>>> = const { RefCell::new(Vec::new()) };
    /// Whether `WAITING` holds any: it is touched only then, since the
    /// first touch of a thread-local that drops registers its destructor,
    /// which allocates (glibc), on every build that holds otherwise.
    static ANY_WAITING: Cell<bool> = const { Cell::new(false) };
    /// The last owner's number: never one given twice, so an owner taken
    /// back stays so, and one of another runtime is none of this one's.
    static NUMBER: Cell<u64> = const { Cell::new(0) };
    /// How many registries the thread has: a native tree built while none
    /// is reads none of what selectors match (`any`).
    static REGISTRIES: Cell<u32> = const { Cell::new(0) };
}
/// Whether the thread has a registry: native trees and named Rust views
/// built now are mount points (`native::build`, `points::targeted`).
pub(crate) fn any() -> bool {
    REGISTRIES.with(Cell::get) > 0
}
fn number() -> u64 {
    NUMBER.with(|n| {
        n.set(n.get() + 1);
        n.get()
    })
}

/// Every owner's additions, by owner and then by the number the owner was
/// made with (`BTreeMap`: the order keys give is the order entries apply
/// in; two native owners of one name stay two).
pub(crate) struct Registry {
    owners: RefCell<BTreeMap<(OwnerKey, u64), Owned>>,
    /// Each script's owner number, by host and identity.
    scripts: RefCell<HashMap<(u64, Rc<str>), u64>>,
    /// Native owners not taken back, by number, with their keys.
    native: RefCell<HashMap<u64, OwnerKey>>,
    /// Changes waiting for the builds holding them (`Hold`).
    pending: RefCell<Vec<Change>>,
    /// What native trees' mount points follow (`native::mount_point`): a
    /// signal per id (`#id`) and hook (`hook:name`) native owners' targets
    /// name, one for the rest (`""`), made as a mount point first reads it.
    native_signals: RefCell<HashMap<String, zgx::reactive::Signal<u32>>>,
}
/// Told as a runtime's registry is made: what native trees and points
/// built before it follow, made as one first reads it.
struct Made(zgx::reactive::Signal<u32>);
/// The signal telling a runtime's registry was made.
pub(crate) fn made_signal(runtime: &zgx::reactive::Runtime) -> zgx::reactive::Signal<u32> {
    runtime
        .extension(|runtime| Made(runtime.signal(0)))
        .0
        .clone()
}
impl Drop for Registry {
    fn drop(&mut self) {
        REGISTRIES.with(|n| n.set(n.get() - 1));
    }
}

impl Registry {
    /// The runtime's registry, if any owner made it.
    pub(crate) fn existing(runtime: &zgx::reactive::Runtime) -> Option<Rc<Registry>> {
        runtime.existing_extension::<Registry>()
    }
    /// The runtime's registry, made now if it isn't.
    pub(crate) fn of(runtime: &zgx::reactive::Runtime) -> Rc<Registry> {
        if let Some(registry) = Self::existing(runtime) {
            return registry;
        }
        let registry = Self::made(runtime);
        #[cfg(feature = "native")]
        crate::native::compose_on();
        // Rust views named from now on are mount points (`View::id`…).
        zgx::compose::set_targeting(Some(crate::points::targeted));
        // Views named before don't become so: a debug build says so.
        zgx::compose::composes(runtime);
        // Native trees and points built before it follow this
        // (`made_signal`).
        if let Some(made) = runtime.existing_extension::<Made>() {
            made.0.update(|n| *n = n.wrapping_add(1));
        }
        registry
    }
    fn made(runtime: &zgx::reactive::Runtime) -> Rc<Registry> {
        runtime.extension(|_| {
            REGISTRIES.with(|n| n.set(n.get() + 1));
            Registry {
                owners: RefCell::default(),
                scripts: RefCell::default(),
                native: RefCell::default(),
                pending: RefCell::default(),
                native_signals: RefCell::default(),
            }
        })
    }
    /// What script `identity` of `host` adds now, in place of what it
    /// added before: its slots' contributions and its hooks, in the order
    /// it added them.
    pub(crate) fn register(
        &self,
        host: u64,
        identity: Rc<str>,
        slots: Vec<(String, Rc<str>, Rc<Node>)>,
        hooks: Vec<HookContribution>,
    ) {
        let key = OwnerKey::Script {
            host,
            id: identity.clone(),
        };
        let existing = self
            .scripts
            .borrow()
            .get(&(host, identity.clone()))
            .copied();
        if slots.is_empty() && hooks.is_empty() {
            if let Some(n) = existing {
                self.scripts.borrow_mut().remove(&(host, identity));
                let gone = self.owners.borrow_mut().remove(&(key, n));
                if let Some(gone) = &gone {
                    self.tell_native_of(&gone.hooks);
                }
                drop(gone);
            }
            return;
        }
        let n = existing.unwrap_or_else(number);
        self.scripts
            .borrow_mut()
            .insert((host, identity.clone()), n);
        let slots = slots
            .into_iter()
            .map(|(slot, name, node)| (slot, name, ScriptOnly::new(node)))
            .collect();
        let hooks: Vec<Rc<HookContribution>> = hooks
            .into_iter()
            .map(|mut hook| {
                hook.key = identity.clone();
                hook.by = Some(key.clone());
                Rc::new(hook)
            })
            .collect();
        // Told once in: a mount point told reads the owners at once.
        let told = (!self.native_signals.borrow().is_empty()).then(|| hooks.clone());
        let was = self
            .owners
            .borrow_mut()
            .insert((key, n), Owned { slots, hooks });
        if let Some(told) = told {
            self.tell_native_of(&told);
        }
        if let Some(was) = &was {
            self.tell_native_of(&was.hooks);
        }
        // Dropped outside the borrow: what it held (a script's functions)
        // may run code as it goes.
        drop(was);
    }
    /// Every script's additions of `host` gone, as a whole load begins
    /// again or the host goes; native owners stay.
    pub(crate) fn clear_scripts(&self, host: u64) {
        let gone: Vec<Owned> = {
            let mut scripts = self.scripts.borrow_mut();
            let mut owners = self.owners.borrow_mut();
            let mine: Vec<(u64, Rc<str>)> = scripts
                .keys()
                .filter(|(of, _)| *of == host)
                .cloned()
                .collect();
            mine.into_iter()
                .filter_map(|(of, id)| {
                    let n = scripts.remove(&(of, id.clone()))?;
                    owners.remove(&(OwnerKey::Script { host: of, id }, n))
                })
                .collect()
        };
        for owned in &gone {
            self.tell_native_of(&owned.hooks);
        }
        drop(gone);
    }
    /// `host` gone: its scripts' additions with it.
    pub(crate) fn forget_host(&self, host: u64) {
        self.clear_scripts(host);
    }
    /// A new owner for native code, named `name` (its place in the order
    /// among native owners).
    pub(crate) fn owner(&self, name: &str) -> u64 {
        let n = number();
        let key = OwnerKey::Native { id: name.into() };
        self.native.borrow_mut().insert(n, key.clone());
        self.owners.borrow_mut().insert((key, n), Owned::default());
        n
    }
    /// The name of native owner `owner`, if it is one of this registry's
    /// not taken back.
    pub(crate) fn name(&self, owner: u64) -> Option<Rc<str>> {
        match self.native.borrow().get(&owner)? {
            OwnerKey::Native { id } => Some(id.clone()),
            OwnerKey::Script { .. } => None,
        }
    }
    /// `hook` added by native owner `owner`, now or as the builds running
    /// end; whether it was now.
    pub(crate) fn add(self: &Rc<Self>, owner: u64, mut hook: HookContribution) -> bool {
        if let Some(name) = self.name(owner) {
            hook.key = name.clone();
            hook.by = Some(OwnerKey::Native { id: name });
        }
        self.change(Change::Add(owner, Rc::new(hook)))
    }
    /// `hook` added by script `identity` of `host` while its app shows (not
    /// as it loads): now, or as the builds running end. A whole load of the
    /// host, or a reload of the script, takes it back with the rest.
    pub(crate) fn add_script(
        self: &Rc<Self>,
        host: u64,
        identity: Rc<str>,
        mut hook: HookContribution,
    ) {
        let n = {
            let mut scripts = self.scripts.borrow_mut();
            match scripts.get(&(host, identity.clone())) {
                Some(n) => *n,
                None => {
                    let n = number();
                    scripts.insert((host, identity.clone()), n);
                    let key = OwnerKey::Script {
                        host,
                        id: identity.clone(),
                    };
                    self.owners.borrow_mut().insert((key, n), Owned::default());
                    n
                }
            }
        };
        hook.by = Some(OwnerKey::Script {
            host,
            id: identity.clone(),
        });
        hook.key = identity;
        if self.change(Change::Add(n, Rc::new(hook))) {
            self.changed();
        }
    }
    /// Native owner `owner`'s additions taken back and the owner ended (at
    /// once: later calls with it are refused), what it added gone now or
    /// as the builds running end; whether it went now.
    pub(crate) fn retract(self: &Rc<Self>, owner: u64) -> bool {
        self.native.borrow_mut().remove(&owner);
        self.change(Change::Retract(owner))
    }
    fn change(self: &Rc<Self>, change: Change) -> bool {
        if HELD.with(Cell::get) > 0 {
            self.pending.borrow_mut().push(change);
            ANY_WAITING.with(|any| any.set(true));
            WAITING.with(|waiting| {
                let mut waiting = waiting.borrow_mut();
                if !waiting
                    .iter()
                    .any(|w| std::ptr::eq(w.as_ptr(), Rc::as_ptr(self)))
                {
                    waiting.push(Rc::downgrade(self));
                }
            });
            return false;
        }
        self.apply(change);
        true
    }
    fn apply(&self, change: Change) {
        match change {
            Change::Add(owner, hook) => {
                let told = {
                    let mut owners = self.owners.borrow_mut();
                    match owners.iter_mut().find(|((_, n), _)| *n == owner) {
                        Some((_, owned)) => {
                            // Every owner's: mount points take script owners'
                            // entries too (`native_at`).
                            let told = Some(crate::lower::signal_key(&hook.target));
                            owned.hooks.push(hook);
                            told
                        }
                        None => None,
                    }
                };
                self.tell_native(told);
            }
            Change::Retract(owner) => {
                let gone = {
                    let mut owners = self.owners.borrow_mut();
                    let key = owners.keys().find(|(_, n)| *n == owner).cloned();
                    key.and_then(|key| owners.remove(&key).map(|owned| (key, owned)))
                };
                if let Some((_, owned)) = &gone {
                    for hook in &owned.hooks {
                        self.tell_native(Some(crate::lower::signal_key(&hook.target)));
                    }
                }
                // Outside the borrow: what it held may run code as it goes.
                drop(gone);
            }
        }
    }
    /// The native trees' mount points following `key` told: a native
    /// owner's entry there came or went (`""`: one whose target names
    /// neither an id nor a hook, which every mount point follows).
    fn tell_native(&self, key: Option<String>) {
        let told = key.and_then(|key| self.native_signals.borrow().get(&key).cloned());
        if let Some(signal) = told {
            signal.update(|n| *n = n.wrapping_add(1));
        }
    }
    /// The native trees' mount points following `hooks`' targets told, as a
    /// script's load or reload adds or takes them back: a native tree
    /// outside its host shows the change too. Nothing while no native tree
    /// follows a key.
    fn tell_native_of(&self, hooks: &[Rc<HookContribution>]) {
        if self.native_signals.borrow().is_empty() {
            return;
        }
        for hook in hooks {
            self.tell_native(Some(crate::lower::signal_key(&hook.target)));
        }
    }
    /// The signal native mount points of `key` follow, made the first time.
    pub(crate) fn native_signal(
        &self,
        runtime: &zgx::reactive::Runtime,
        key: &str,
    ) -> zgx::reactive::Signal<u32> {
        if let Some(signal) = self.native_signals.borrow().get(key) {
            return signal.clone();
        }
        let signal = runtime.signal(0);
        self.native_signals
            .borrow_mut()
            .insert(key.to_owned(), signal.clone());
        signal
    }
    /// What native owners add at `node` of a native tree or a Rust view's
    /// point (`points`), in the registry's order (one-part targets: a
    /// native tree marks no ancestors), as `applied` lets them: none of
    /// the element's own owner's, nor one that made what holds it.
    pub(crate) fn native_at(
        &self,
        node: &crate::points::Selectable,
        applied: Option<&Applied>,
    ) -> Vec<Rc<HookContribution>> {
        let owners = self.owners.borrow();
        // A script owner's node is built only where a host can (`script_piece`).
        let scripts = SCRIPT_PIECE.with(Cell::get).is_some();
        let mut at: Vec<(i32, Rc<HookContribution>)> = owners
            .iter()
            .filter(|((key, _), _)| scripts || matches!(key, OwnerKey::Native { .. }))
            .flat_map(|(_, owned)| owned.hooks.iter())
            .filter(|hook| {
                hook.target.ancestors.is_empty()
                    && node.matches(&hook.target)
                    && applied.is_none_or(|applied| applied.lets(hook))
            })
            .map(|hook| (hook.priority, hook.clone()))
            .collect();
        at.sort_by_key(|(priority, _)| *priority);
        at.into_iter().map(|(_, hook)| hook).collect()
    }
    /// Every host on its runtime that has loaded told that it changed:
    /// each shows it where it applies. Through the function the first
    /// host to load gave (`link`): with none, there is none to tell, and
    /// native code reaching this links none of the hosts' code.
    pub(crate) fn changed(&self) {
        if let Some(tell) = TELL_HOSTS.with(Cell::get) {
            tell(self);
        }
    }
    /// What applies at `host`'s app (its scripts' and every native owner's),
    /// indexed for the lowering, each in the registry's order.
    pub(crate) fn snapshot(&self, host: u64) -> (Slots, crate::lower::Index) {
        let mut slots = Slots::new();
        let mut hooks: Vec<(i32, Rc<HookContribution>)> = Vec::new();
        let owners = self.owners.borrow();
        let applying = owners.iter().filter(|((key, _), _)| match key {
            OwnerKey::Script { host: of, .. } => *of == host,
            OwnerKey::Native { .. } => true,
        });
        for (_, owned) in applying {
            for (slot, name, node) in &owned.slots {
                slots.entry(slot.clone()).or_default().push((
                    name.clone(),
                    Rc::clone(node),
                    Rc::default(),
                ));
            }
            hooks.extend(owned.hooks.iter().map(|hook| (hook.priority, hook.clone())));
        }
        drop(owners);
        // Stable: within one priority, by owner, then as added.
        hooks.sort_by_key(|(priority, _)| *priority);
        let mut indexed = crate::lower::Index::default();
        indexed.extend(hooks.into_iter().map(|(_, hook)| hook));
        (slots, indexed)
    }
}

/// The hooks applied above an element, nearest first, on a path through
/// what owners add: the element's origin is the nearest's owner (none: the
/// app's own). Built only inside what an owner added; the app's elements
/// carry none, and pay nothing for it. A hook never applies at its own
/// owner's elements, nor inside what it made: so each applies once at
/// most on a path, and owners targeting each other's additions end.
/// Script nodes carry it in their lowering (`lower::Lowering::applied`),
/// views native code builds as a service (`provide`), which native mount
/// points read.
pub(crate) struct Applied {
    hook: Weak<HookContribution>,
    /// The owner of what is inside it: `hook`'s.
    by: Option<OwnerKey>,
    parent: Option<Rc<Applied>>,
}
impl Applied {
    /// `hook`'s path: `above`, and it.
    pub(crate) fn inside(above: Option<&Rc<Applied>>, hook: &Rc<HookContribution>) -> Rc<Applied> {
        Rc::new(Applied {
            hook: Rc::downgrade(hook),
            by: hook.by.clone(),
            parent: above.cloned(),
        })
    }
    /// Whether `hook` may apply at an element on this path: not its
    /// owner's own, and not inside what it made.
    pub(crate) fn lets(&self, hook: &HookContribution) -> bool {
        if hook.by.is_some() && hook.by == self.by {
            return false;
        }
        let mut at = Some(self);
        while let Some(here) = at {
            if std::ptr::eq(here.hook.as_ptr(), hook) {
                return false;
            }
            at = here.parent.as_deref();
        }
        true
    }
}
/// What a native owner's view is built with: its path, as a service the
/// mount points in it read (`points::mount_point`).
pub(crate) struct AppliedHere(pub Rc<Applied>);

/// While one lives, changes native code makes to a registry wait (an
/// interface is building from it); as the last ends, each registry's apply
/// as one change and its hosts show it.
pub(crate) struct Hold(());
impl Hold {
    pub(crate) fn new() -> Hold {
        HELD.with(|held| held.set(held.get() + 1));
        Hold(())
    }
}
impl Drop for Hold {
    fn drop(&mut self) {
        let held = HELD.with(|held| {
            held.set(held.get() - 1);
            held.get()
        });
        if held > 0 || !ANY_WAITING.with(|any| any.replace(false)) {
            return;
        }
        let waiting = WAITING.with(|waiting| std::mem::take(&mut *waiting.borrow_mut()));
        for registry in waiting.iter().filter_map(Weak::upgrade) {
            let pending = std::mem::take(&mut *registry.pending.borrow_mut());
            if pending.is_empty() {
                continue;
            }
            // Held again while it applies: what a host builds as it is
            // told waits for the next.
            let again = Hold::new();
            for change in pending {
                registry.apply(change);
            }
            registry.changed();
            drop(again);
        }
    }
}

/// A host among the thread's that have loaded, linked in place (`Inner`
/// holds it): a registry made after they loaded, or changed while they
/// show, finds them with nothing allocated as they load. Two words: linked
/// is the first host, or one with a host before it.
#[derive(Default)]
pub(crate) struct HostLink {
    prev: Cell<*const crate::Inner>,
    next: Cell<*const crate::Inner>,
}
/// Whether `host` (at `me`) is linked.
fn linked(link: &HostLink, me: *const crate::Inner) -> bool {
    !link.prev.get().is_null() || FIRST_HOST.with(Cell::get) == me
}
thread_local! {
    /// The first of the thread's hosts that have loaded (`HostLink`).
    static FIRST_HOST: Cell<*const crate::Inner> = const { Cell::new(std::ptr::null()) };
    /// What tells a registry's hosts it changed (`Registry::changed`), set
    /// as a host first loads.
    static TELL_HOSTS: Cell<Option<fn(&Registry)>> = const { Cell::new(None) };
    /// What builds a script owner's node at a mount point outside the
    /// scripts' trees (a native tree's element, a Rust `point`), in its own
    /// host, set as a host first loads: native code alone has none, and its
    /// points take native owners' entries only.
    static SCRIPT_PIECE: Cell<Option<ScriptPiece>> = const { Cell::new(None) };
    /// What passes a value through a script owner's filter at a mount
    /// point outside the scripts' trees, in its own VM: set as a host
    /// first loads, as `SCRIPT_PIECE` is.
    static SCRIPT_FILTER: Cell<Option<ScriptFilter>> = const { Cell::new(None) };
    static SCRIPT_HANDLER: Cell<Option<ScriptHandler>> = const { Cell::new(None) };
}
/// What calls a handler: given what it is called with, what it returns.
pub(crate) type Call = Rc<dyn Fn(Vec<crate::Value>) -> crate::Value>;
/// `SCRIPT_HANDLER`'s function: script owner `hook`'s handler filter `f`
/// called with the element's handler (`original`) and `args`.
pub(crate) type ScriptHandler =
    fn(&HookContribution, &crate::node::FilterFn, Call, Vec<crate::Value>) -> crate::Value;
/// Script owner `hook`'s handler filter `f` called with the element's
/// handler (`original`) and `args`, if a host has loaded (else the
/// element's called).
pub(crate) fn script_handler(
    hook: &HookContribution,
    f: &crate::node::FilterFn,
    original: Call,
    args: Vec<crate::Value>,
) -> crate::Value {
    match SCRIPT_HANDLER.with(Cell::get) {
        Some(call) => call(hook, f, original, args),
        None => original(args),
    }
}
/// `SCRIPT_FILTER`'s function: `value` through script owner `hook`'s
/// filter `f`, what it returns (or `value`, if it fails: reported).
pub(crate) type ScriptFilter =
    fn(&HookContribution, &crate::node::FilterFn, crate::Value) -> crate::Value;
/// `value` through script owner `hook`'s filter `f`, if a host has loaded
/// (else as it is).
pub(crate) fn script_filter(
    hook: &HookContribution,
    f: &crate::node::FilterFn,
    value: crate::Value,
) -> crate::Value {
    match SCRIPT_FILTER.with(Cell::get) {
        Some(pass) => pass(hook, f, value),
        None => value,
    }
}
/// `SCRIPT_PIECE`'s function: the view of script owner `hook`'s node on the
/// path `applied`, or, given what makes the element (`inner`), what its
/// wrap makes of it, built in its owner's host, if that host is loaded.
pub(crate) type ScriptPiece = fn(
    &zgx::reactive::Runtime,
    &Rc<HookContribution>,
    Rc<Applied>,
    Option<crate::lower::Make>,
) -> Option<zgx::compose::View>;
/// Script owner `hook`'s node at a mount point, on the path `applied`.
pub(crate) fn script_piece(
    runtime: &zgx::reactive::Runtime,
    hook: &Rc<HookContribution>,
    applied: Rc<Applied>,
) -> Option<zgx::compose::View> {
    SCRIPT_PIECE
        .with(Cell::get)
        .and_then(|build| build(runtime, hook, applied, None))
}
/// What script owner `hook`'s wrap makes of the element `inner` makes at a
/// mount point, on the path `applied`.
pub(crate) fn script_wrap(
    runtime: &zgx::reactive::Runtime,
    hook: &Rc<HookContribution>,
    applied: Rc<Applied>,
    inner: crate::lower::Make,
) -> Option<zgx::compose::View> {
    SCRIPT_PIECE
        .with(Cell::get)
        .and_then(|build| build(runtime, hook, applied, Some(inner)))
}
/// `registry`'s hosts told it changed.
fn tell_hosts(registry: &Registry) {
    for host in hosts_of(registry) {
        crate::ScriptHost(host).composition_changed();
    }
}
/// `host` among the thread's hosts, if it isn't.
pub(crate) fn link(host: &Rc<crate::Inner>) {
    let link = &host.link;
    let me = Rc::as_ptr(host);
    if linked(link, me) {
        return;
    }
    TELL_HOSTS.with(|tell| tell.set(Some(tell_hosts)));
    SCRIPT_PIECE.with(|piece| piece.set(Some(crate::script_piece_at_point)));
    SCRIPT_FILTER.with(|filter| filter.set(Some(crate::lower::passed_by)));
    SCRIPT_HANDLER.with(|handler| handler.set(Some(crate::lower::handled_by)));
    let first = FIRST_HOST.with(Cell::get);
    link.prev.set(std::ptr::null());
    link.next.set(first);
    if !first.is_null() {
        // SAFETY: a linked host is live: it unlinks as it drops.
        unsafe { &*first }.link.prev.set(me);
    }
    FIRST_HOST.with(|f| f.set(me));
}
/// `host` no longer among them: as it drops, or moves (`configure`).
pub(crate) fn unlink(host: &crate::Inner) {
    let link = &host.link;
    if !linked(link, host) {
        return;
    }
    let (prev, next) = (
        link.prev.replace(std::ptr::null()),
        link.next.replace(std::ptr::null()),
    );
    if prev.is_null() {
        FIRST_HOST.with(|f| f.set(next));
    } else {
        // SAFETY: as in `link`.
        unsafe { &*prev }.link.next.set(next);
    }
    if !next.is_null() {
        // SAFETY: as in `link`.
        unsafe { &*next }.link.prev.set(prev);
    }
}
/// The thread's hosts that have loaded on `registry`'s runtime.
pub(crate) fn hosts_of(registry: &Registry) -> Vec<Rc<crate::Inner>> {
    let mut hosts = Vec::new();
    let mut at = FIRST_HOST.with(Cell::get);
    while !at.is_null() {
        // SAFETY: a linked host is live (it unlinks first as it drops),
        // its pointer one `Rc::as_ptr` gave: a count more for the handle.
        let host = unsafe {
            Rc::increment_strong_count(at);
            Rc::from_raw(at)
        };
        at = host.link.next.get();
        if Registry::existing(&host.runtime).is_some_and(|r| std::ptr::eq(&*r, registry)) {
            hosts.push(host);
        }
    }
    hosts
}
