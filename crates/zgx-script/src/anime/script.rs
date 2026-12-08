//! What a script gives an animation (its functions, tables and other values,
//! and the script itself), reached through vtables. Only script code makes
//! these, so the engine's code names no VM: dropping, cloning, comparing or
//! running an animation's parameters calls into a script only through them,
//! and a host that animates without one (zgx-c) links none.
use super::{
    build::Ctx,
    engine::Clip,
    param::{P, Tbl},
    target::Target,
};
use crate::{Vm, element::ElementUd, value::Value};
use std::{mem::ManuallyDrop, rc::Rc};

/// A script's value, held where it is used (no allocation of its own):
/// cloned, dropped and read only through `ops`, which only script code
/// gives (`func`, `table`, `value`, `targets`).
pub(crate) struct Held<O: ?Sized + Keep + 'static> {
    value: ManuallyDrop<mlua::Value>,
    ops: &'static O,
}
/// How a held value is cloned and dropped.
pub(crate) trait Keep {
    fn clone_value(&self, v: &mlua::Value) -> mlua::Value;
    fn drop_value(&self, v: &mut ManuallyDrop<mlua::Value>);
}
impl<O: ?Sized + Keep> Drop for Held<O> {
    fn drop(&mut self) {
        self.ops.drop_value(&mut self.value);
    }
}
impl<O: ?Sized + Keep> Clone for Held<O> {
    fn clone(&self) -> Self {
        Held {
            value: ManuallyDrop::new(self.ops.clone_value(&self.value)),
            ops: self.ops,
        }
    }
}
impl<O: ?Sized + Keep> Held<O> {
    /// The script's value it holds (script code only).
    pub fn lua(&self) -> &mlua::Value {
        &self.value
    }
}

/// The one implementation: a Luau value's.
struct Lua;
impl Keep for Lua {
    fn clone_value(&self, v: &mlua::Value) -> mlua::Value {
        v.clone()
    }
    fn drop_value(&self, v: &mut ManuallyDrop<mlua::Value>) {
        // SAFETY: only `Held::drop` calls this, once, and never reads it
        // after.
        unsafe { ManuallyDrop::drop(v) }
    }
}
fn held<O: ?Sized + Keep>(value: mlua::Value, ops: &'static O) -> Held<O> {
    Held {
        value: ManuallyDrop::new(value),
        ops,
    }
}

/// A script's function.
pub(crate) trait ScriptFn: Keep {
    fn num(&self, f: &mlua::Value, n: f64, vm: &Vm) -> f64;
    fn clip(&self, f: &mlua::Value, clip: &Rc<Clip>);
    fn per_target(
        &self,
        f: &mlua::Value,
        ctx: &Ctx,
        target: &Target,
        i: usize,
        n: usize,
    ) -> Result<P, String>;
    fn same(&self, a: &mlua::Value, b: &mlua::Value) -> bool;
}
impl Held<dyn ScriptFn> {
    /// A number through it; `n` if it fails (reported).
    pub fn num(&self, n: f64, vm: &Vm) -> f64 {
        self.ops.num(&self.value, n, vm)
    }
    /// Tells it about `clip` (a callback), reporting its error.
    pub fn clip(&self, clip: &Rc<Clip>) {
        self.ops.clip(&self.value, clip)
    }
    /// Its value for target `i` of `n`.
    pub fn per_target(&self, ctx: &Ctx, target: &Target, i: usize, n: usize) -> Result<P, String> {
        self.ops.per_target(&self.value, ctx, target, i, n)
    }
    pub fn same(&self, other: &Self) -> bool {
        self.ops.same(&self.value, &other.value)
    }
}
/// A script's function, held.
pub(crate) fn func(f: mlua::Function) -> Held<dyn ScriptFn> {
    held(mlua::Value::Function(f), &Lua)
}
impl ScriptFn for Lua {
    fn num(&self, f: &mlua::Value, n: f64, vm: &Vm) -> f64 {
        let mlua::Value::Function(f) = f else {
            return n;
        };
        vm.call::<f64>(f, n).unwrap_or_else(|e| {
            vm.report(e);
            n
        })
    }
    fn clip(&self, f: &mlua::Value, clip: &Rc<Clip>) {
        if let mlua::Value::Function(f) = f
            && let Some(vm) = clip.owner.vm()
        {
            let vm = vm.vm();
            let _ = vm
                .call::<()>(f, super::api::ClipUd(clip.clone()))
                .map_err(|e| vm.report(e));
        }
    }
    fn per_target(
        &self,
        f: &mlua::Value,
        ctx: &Ctx,
        target: &Target,
        i: usize,
        n: usize,
    ) -> Result<P, String> {
        let (mlua::Value::Function(f), Some(vm), Some(lua)) = (f, ctx.vm(), ctx.lua()) else {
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
            Target::Table(t) => t.lua().clone(),
        };
        vm.call::<mlua::Value>(f, (target, i + 1, n))
            .map(P::from_lua)
            .map_err(|e| e.to_string())
    }
    fn same(&self, a: &mlua::Value, b: &mlua::Value) -> bool {
        a == b
    }
}

/// A script's table: parameters, or a target whose fields animate.
pub(crate) trait ScriptTable: Keep {
    fn get(&self, t: &mlua::Value, key: &str) -> P;
    fn len(&self, t: &mlua::Value) -> usize;
    fn list(&self, t: &mlua::Value) -> Result<Vec<P>, String>;
    fn named(&self, t: &mlua::Value, skip: &[&str]) -> Result<Vec<(Rc<str>, P)>, String>;
    fn value(&self, t: &mlua::Value, lua: &mlua::Lua) -> Result<Value, String>;
    fn read(&self, t: &mlua::Value, name: &str) -> Value;
    fn write(&self, t: &mlua::Value, name: &str, value: Value);
    fn addr(&self, t: &mlua::Value) -> usize;
}
impl Held<dyn ScriptTable> {
    /// The entry named `key`: nil when there is none.
    pub fn get(&self, key: &str) -> P {
        self.ops.get(&self.value, key)
    }
    pub fn len(&self) -> usize {
        self.ops.len(&self.value)
    }
    pub fn list(&self) -> Result<Vec<P>, String> {
        self.ops.list(&self.value)
    }
    /// Its named entries, in its order, but those in `skip` (made into
    /// nothing).
    pub fn named(&self, skip: &[&str]) -> Result<Vec<(Rc<str>, P)>, String> {
        self.ops.named(&self.value, skip)
    }
    /// The value it is, as state holds values.
    pub fn value(&self, lua: &mlua::Lua) -> Result<Value, String> {
        self.ops.value(&self.value, lua)
    }
    /// A field, as a target's.
    pub fn read(&self, name: &str) -> Value {
        self.ops.read(&self.value, name)
    }
    pub fn write(&self, name: &str, value: Value) {
        self.ops.write(&self.value, name, value)
    }
    /// Identifies it while it lives.
    pub fn addr(&self) -> usize {
        self.ops.addr(&self.value)
    }
}
/// A script's table, held.
pub(crate) fn held_table(t: mlua::Table) -> Held<dyn ScriptTable> {
    held(mlua::Value::Table(t), &Lua)
}
/// A script's table as a parameter table.
pub(crate) fn table(t: mlua::Table) -> Tbl {
    Tbl::Lua(held_table(t))
}
impl ScriptTable for Lua {
    fn get(&self, t: &mlua::Value, key: &str) -> P {
        let mlua::Value::Table(t) = t else {
            return P::Nil;
        };
        t.raw_get::<mlua::Value>(key)
            .map(P::from_lua)
            .unwrap_or(P::Nil)
    }
    fn len(&self, t: &mlua::Value) -> usize {
        match t {
            mlua::Value::Table(t) => t.raw_len(),
            _ => 0,
        }
    }
    fn list(&self, t: &mlua::Value) -> Result<Vec<P>, String> {
        let mlua::Value::Table(t) = t else {
            return Ok(Vec::new());
        };
        t.sequence_values::<mlua::Value>()
            .map(|v| v.map(P::from_lua).map_err(|e| e.to_string()))
            .collect()
    }
    fn named(&self, t: &mlua::Value, skip: &[&str]) -> Result<Vec<(Rc<str>, P)>, String> {
        let mlua::Value::Table(t) = t else {
            return Ok(Vec::new());
        };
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
    fn value(&self, t: &mlua::Value, lua: &mlua::Lua) -> Result<Value, String> {
        lua.unpack(t.clone()).map_err(|e| e.to_string())
    }
    fn read(&self, t: &mlua::Value, name: &str) -> Value {
        match t {
            mlua::Value::Table(t) => t.raw_get::<Value>(name).unwrap_or_default(),
            _ => Value::Nil,
        }
    }
    fn write(&self, t: &mlua::Value, name: &str, value: Value) {
        let mlua::Value::Table(t) = t else { return };
        let _ = match value {
            Value::Num(n) => t.raw_set(name, n),
            Value::Str(s) => t.raw_set(name, &*s),
            Value::Bool(b) => t.raw_set(name, b),
            _ => Ok(()),
        };
    }
    fn addr(&self, t: &mlua::Value) -> usize {
        t.to_pointer() as usize
    }
}

/// A script's string, made once (no `String` on the way).
pub(crate) fn text(s: &mlua::LuaString) -> Rc<str> {
    match s.to_str() {
        Ok(s) => Rc::from(&*s),
        Err(_) => Rc::from(s.to_string_lossy()),
    }
}

/// A script's value of another kind (a colour, a state's).
pub(crate) trait ScriptValue: Keep {
    fn type_name(&self, v: &mlua::Value) -> &'static str;
    fn value(&self, v: &mlua::Value, lua: &mlua::Lua) -> Result<Value, String>;
}
impl Held<dyn ScriptValue> {
    pub fn type_name(&self) -> &'static str {
        self.ops.type_name(&self.value)
    }
    pub fn is_userdata(&self) -> bool {
        matches!(*self.value, mlua::Value::UserData(_))
    }
    /// What it converts to.
    pub fn value(&self, lua: &mlua::Lua) -> Result<Value, String> {
        self.ops.value(&self.value, lua)
    }
}
/// A script's value of another kind, held.
pub(crate) fn value(v: mlua::Value) -> Held<dyn ScriptValue> {
    held(v, &Lua)
}
impl ScriptValue for Lua {
    fn type_name(&self, v: &mlua::Value) -> &'static str {
        v.type_name()
    }
    fn value(&self, v: &mlua::Value, lua: &mlua::Lua) -> Result<Value, String> {
        lua.unpack(v.clone()).map_err(|e| e.to_string())
    }
}

/// What a script names as an animation's targets: selectors, refs,
/// elements, states, tables, lists of them.
pub(crate) trait ScriptTargets: Keep {
    fn resolve(&self, v: &mlua::Value, ctx: &Ctx) -> Result<Vec<Target>, String>;
}
impl Held<dyn ScriptTargets> {
    /// The targets it names now.
    pub fn resolve(&self, ctx: &Ctx) -> Result<Vec<Target>, String> {
        self.ops.resolve(&self.value, ctx)
    }
}
/// What a script names as targets, held.
pub(crate) fn targets(v: mlua::Value) -> Held<dyn ScriptTargets> {
    held(v, &Lua)
}
impl ScriptTargets for Lua {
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
