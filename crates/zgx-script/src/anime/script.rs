//! What a script gives an animation (its functions, tables and other values,
//! and the script itself), reached through vtables. Only script code makes
//! these, so the engine's code names no VM: dropping, cloning, comparing or
//! running an animation's parameters calls into a script only through them,
//! and a host that animates without one (zgx-c) links none.
use super::{
    build::Ctx,
    draggable::Draggable,
    engine::Clip,
    param::{P, Tbl},
    target::Target,
};
use crate::{Vm, element::ElementUd, value::Value};
use std::{mem::ManuallyDrop, rc::Rc, sync::OnceLock};

/// A script's value (a function, a table, another value), held as it is,
/// with no allocation or size of its own: cloned, dropped, compared and
/// read only through `Ops`, which only script code installs (as it holds
/// its first value: `func`, `table`, `value`, `targets`).
pub(crate) struct Held<T: Hold>(ManuallyDrop<T>);
/// A script's function.
pub(crate) type ScriptFn = Held<mlua::Function>;
/// A script's table: parameters, or a target whose fields animate.
pub(crate) type ScriptTable = Held<mlua::Table>;
/// A script's value of another kind (a colour, a state's), or what it names
/// as an animation's targets (selectors, refs, elements, lists of them).
pub(crate) type ScriptValue = Held<mlua::Value>;

/// What a script's values can be asked, reached through a vtable so that
/// the engine's code names none of it.
pub(crate) trait Ops: Sync {
    fn clone_function(&self, f: &mlua::Function) -> mlua::Function;
    fn drop_function(&self, f: &mut ManuallyDrop<mlua::Function>);
    fn clone_table(&self, t: &mlua::Table) -> mlua::Table;
    fn drop_table(&self, t: &mut ManuallyDrop<mlua::Table>);
    fn clone_value(&self, v: &mlua::Value) -> mlua::Value;
    fn drop_value(&self, v: &mut ManuallyDrop<mlua::Value>);

    fn num(&self, f: &mlua::Function, n: f64, vm: &Vm) -> f64;
    fn clip(&self, f: &mlua::Function, clip: &Rc<Clip>);
    fn draggable(&self, f: &mlua::Function, d: &Rc<Draggable>);
    fn per_target(
        &self,
        f: &mlua::Function,
        ctx: &Ctx,
        target: &Target,
        i: usize,
        n: usize,
    ) -> Result<P, String>;
    fn same(&self, a: &mlua::Function, b: &mlua::Function) -> bool;

    fn get(&self, t: &mlua::Table, key: &str) -> P;
    fn len(&self, t: &mlua::Table) -> usize;
    fn list(&self, t: &mlua::Table) -> Result<Vec<P>, String>;
    fn named(&self, t: &mlua::Table, skip: &[&str]) -> Result<Vec<(Rc<str>, P)>, String>;
    fn table_value(&self, t: &mlua::Table, lua: &mlua::Lua) -> Result<Value, String>;
    fn read(&self, t: &mlua::Table, name: &str) -> Value;
    fn write(&self, t: &mlua::Table, name: &str, value: Value);
    fn addr(&self, t: &mlua::Table) -> usize;

    fn type_name(&self, v: &mlua::Value) -> &'static str;
    fn value(&self, v: &mlua::Value, lua: &mlua::Lua) -> Result<Value, String>;
    fn resolve(&self, v: &mlua::Value, ctx: &Ctx) -> Result<Vec<Target>, String>;
}
static OPS: OnceLock<&'static dyn Ops> = OnceLock::new();
/// The installed `Ops`: there are held values only once script code made
/// one, and installed them.
fn ops() -> &'static dyn Ops {
    *OPS.get()
        .expect("a script's value is held only by script code")
}
fn held<T: Hold>(value: T) -> Held<T> {
    OPS.get_or_init(|| &Lua);
    Held(ManuallyDrop::new(value))
}

/// How a kind of value is cloned and dropped through `Ops`.
pub(crate) trait Hold: Sized {
    fn clone_held(ops: &dyn Ops, v: &Self) -> Self;
    fn drop_held(ops: &dyn Ops, v: &mut ManuallyDrop<Self>);
}
impl Hold for mlua::Function {
    fn clone_held(ops: &dyn Ops, v: &Self) -> Self {
        ops.clone_function(v)
    }
    fn drop_held(ops: &dyn Ops, v: &mut ManuallyDrop<Self>) {
        ops.drop_function(v)
    }
}
impl Hold for mlua::Table {
    fn clone_held(ops: &dyn Ops, v: &Self) -> Self {
        ops.clone_table(v)
    }
    fn drop_held(ops: &dyn Ops, v: &mut ManuallyDrop<Self>) {
        ops.drop_table(v)
    }
}
impl Hold for mlua::Value {
    fn clone_held(ops: &dyn Ops, v: &Self) -> Self {
        ops.clone_value(v)
    }
    fn drop_held(ops: &dyn Ops, v: &mut ManuallyDrop<Self>) {
        ops.drop_value(v)
    }
}
impl<T: Hold> Drop for Held<T> {
    fn drop(&mut self) {
        T::drop_held(ops(), &mut self.0);
    }
}
impl<T: Hold> Clone for Held<T> {
    fn clone(&self) -> Self {
        Held(ManuallyDrop::new(T::clone_held(ops(), &self.0)))
    }
}
impl<T: Hold> Held<T> {
    /// The script's value it holds (script code only).
    pub fn lua(&self) -> &T {
        &self.0
    }
}

impl ScriptFn {
    /// A number through it; `n` if it fails (reported).
    pub fn num(&self, n: f64, vm: &Vm) -> f64 {
        ops().num(&self.0, n, vm)
    }
    /// Tells it about `clip` (a callback), reporting its error.
    pub fn clip(&self, clip: &Rc<Clip>) {
        ops().clip(&self.0, clip)
    }
    /// Tells it about `d` (a draggable's callback), reporting its error.
    pub fn draggable(&self, d: &Rc<Draggable>) {
        ops().draggable(&self.0, d)
    }
    /// Its value for target `i` of `n`.
    pub fn per_target(&self, ctx: &Ctx, target: &Target, i: usize, n: usize) -> Result<P, String> {
        ops().per_target(&self.0, ctx, target, i, n)
    }
    pub fn same(&self, other: &Self) -> bool {
        ops().same(&self.0, &other.0)
    }
}
impl ScriptTable {
    /// The entry named `key`: nil when there is none.
    pub fn get(&self, key: &str) -> P {
        ops().get(&self.0, key)
    }
    pub fn len(&self) -> usize {
        ops().len(&self.0)
    }
    pub fn list(&self) -> Result<Vec<P>, String> {
        ops().list(&self.0)
    }
    /// Its named entries, in its order, but those in `skip` (made into
    /// nothing).
    pub fn named(&self, skip: &[&str]) -> Result<Vec<(Rc<str>, P)>, String> {
        ops().named(&self.0, skip)
    }
    /// The value it is, as state holds values.
    pub fn value(&self, lua: &mlua::Lua) -> Result<Value, String> {
        ops().table_value(&self.0, lua)
    }
    /// A field, as a target's.
    pub fn read(&self, name: &str) -> Value {
        ops().read(&self.0, name)
    }
    pub fn write(&self, name: &str, value: Value) {
        ops().write(&self.0, name, value)
    }
    /// Identifies it while it lives.
    pub fn addr(&self) -> usize {
        ops().addr(&self.0)
    }
}
impl ScriptValue {
    pub fn type_name(&self) -> &'static str {
        ops().type_name(&self.0)
    }
    pub fn is_userdata(&self) -> bool {
        matches!(*self.0, mlua::Value::UserData(_))
    }
    /// What it converts to.
    pub fn value(&self, lua: &mlua::Lua) -> Result<Value, String> {
        ops().value(&self.0, lua)
    }
    /// The targets it names now.
    pub fn resolve(&self, ctx: &Ctx) -> Result<Vec<Target>, String> {
        ops().resolve(&self.0, ctx)
    }
}

/// A script's function, held.
pub(crate) fn func(f: mlua::Function) -> ScriptFn {
    held(f)
}
/// A script's table, held.
pub(crate) fn held_table(t: mlua::Table) -> ScriptTable {
    held(t)
}
/// A script's table as a parameter table.
pub(crate) fn table(t: mlua::Table) -> Tbl {
    Tbl::Lua(held(t))
}
/// A script's other value, or what it names as targets, held.
pub(crate) fn value(v: mlua::Value) -> ScriptValue {
    held(v)
}

/// A script's string, made once (no `String` on the way).
pub(crate) fn text(s: &mlua::LuaString) -> Rc<str> {
    match s.to_str() {
        Ok(s) => Rc::from(&*s),
        Err(_) => Rc::from(s.to_string_lossy()),
    }
}

/// The one implementation: Luau's.
struct Lua;
impl Ops for Lua {
    fn clone_function(&self, f: &mlua::Function) -> mlua::Function {
        f.clone()
    }
    fn drop_function(&self, f: &mut ManuallyDrop<mlua::Function>) {
        // SAFETY: only `Held::drop` calls these, once, never reading it after.
        unsafe { ManuallyDrop::drop(f) }
    }
    fn clone_table(&self, t: &mlua::Table) -> mlua::Table {
        t.clone()
    }
    fn drop_table(&self, t: &mut ManuallyDrop<mlua::Table>) {
        unsafe { ManuallyDrop::drop(t) }
    }
    fn clone_value(&self, v: &mlua::Value) -> mlua::Value {
        v.clone()
    }
    fn drop_value(&self, v: &mut ManuallyDrop<mlua::Value>) {
        unsafe { ManuallyDrop::drop(v) }
    }

    fn num(&self, f: &mlua::Function, n: f64, vm: &Vm) -> f64 {
        vm.call::<f64>(f, n).unwrap_or_else(|e| {
            vm.report(e);
            n
        })
    }
    fn clip(&self, f: &mlua::Function, clip: &Rc<Clip>) {
        if let Some(vm) = clip.owner.vm() {
            let vm = vm.vm();
            let _ = vm
                .call::<()>(f, super::api::ClipUd(clip.clone()))
                .map_err(|e| vm.report(e));
        }
    }
    fn draggable(&self, f: &mlua::Function, d: &Rc<Draggable>) {
        if let Some(vm) = d.owner().vm() {
            let vm = vm.vm();
            let _ = vm
                .call::<()>(f, super::draggable::DraggableUd(d.clone()))
                .map_err(|e| vm.report(e));
        }
    }
    fn per_target(
        &self,
        f: &mlua::Function,
        ctx: &Ctx,
        target: &Target,
        i: usize,
        n: usize,
    ) -> Result<P, String> {
        let (Some(vm), Some(lua)) = (ctx.vm(), ctx.lua()) else {
            return Err("a script's function outside its script".into());
        };
        let target = match target {
            Target::Element(e) => lua
                .create_userdata(ElementUd(e.clone()))
                .map(mlua::Value::UserData)
                .unwrap_or(mlua::Value::Nil),
            Target::State(s) => lua
                .create_userdata(crate::value::State::new(s.clone()))
                .map(mlua::Value::UserData)
                .unwrap_or(mlua::Value::Nil),
            Target::Table(t) => mlua::Value::Table(t.lua().clone()),
            Target::Nums(_) => mlua::Value::Nil,
        };
        vm.call::<mlua::Value>(f, (target, i + 1, n))
            .map(P::from_lua)
            .map_err(|e| e.to_string())
    }
    fn same(&self, a: &mlua::Function, b: &mlua::Function) -> bool {
        a == b
    }

    fn get(&self, t: &mlua::Table, key: &str) -> P {
        t.raw_get::<mlua::Value>(key)
            .map(P::from_lua)
            .unwrap_or(P::Nil)
    }
    fn len(&self, t: &mlua::Table) -> usize {
        t.raw_len()
    }
    fn list(&self, t: &mlua::Table) -> Result<Vec<P>, String> {
        t.sequence_values::<mlua::Value>()
            .map(|v| v.map(P::from_lua).map_err(|e| e.to_string()))
            .collect()
    }
    fn named(&self, t: &mlua::Table, skip: &[&str]) -> Result<Vec<(Rc<str>, P)>, String> {
        Ok(t.pairs::<mlua::Value, mlua::Value>()
            .filter_map(|pair| match pair {
                Ok((mlua::Value::String(k), v)) => {
                    let k = text(&k);
                    (!skip.contains(&&*k)).then(|| (k, P::from_lua(v)))
                }
                _ => None,
            })
            .collect())
    }
    fn table_value(&self, t: &mlua::Table, lua: &mlua::Lua) -> Result<Value, String> {
        lua.unpack(mlua::Value::Table(t.clone()))
            .map_err(|e| e.to_string())
    }
    fn read(&self, t: &mlua::Table, name: &str) -> Value {
        t.raw_get::<Value>(name).unwrap_or_default()
    }
    fn write(&self, t: &mlua::Table, name: &str, value: Value) {
        let _ = match value {
            Value::Num(n) => t.raw_set(name, n),
            Value::Str(s) => t.raw_set(name, &*s),
            Value::Bool(b) => t.raw_set(name, b),
            _ => Ok(()),
        };
    }
    fn addr(&self, t: &mlua::Table) -> usize {
        t.to_pointer() as usize
    }

    fn type_name(&self, v: &mlua::Value) -> &'static str {
        v.type_name()
    }
    fn value(&self, v: &mlua::Value, lua: &mlua::Lua) -> Result<Value, String> {
        lua.unpack(v.clone()).map_err(|e| e.to_string())
    }
    fn resolve(&self, v: &mlua::Value, ctx: &Ctx) -> Result<Vec<Target>, String> {
        super::api::targets(ctx, v.clone())
    }
}

/// The script an animation belongs to.
pub(crate) trait ScriptVm {
    fn vm(&self) -> &Vm;
    /// Reports `error` where the script shows errors.
    fn report(&self, error: String);
}
impl ScriptVm for Vm {
    fn vm(&self) -> &Vm {
        self
    }
    fn report(&self, error: String) {
        Vm::report(self, mlua::Error::runtime(error));
    }
}
