//! What a script gives an animation (its functions, tables and other values,
//! and the script itself), reached through vtables. Only script code makes
//! these, so the engine's code names no VM: dropping, comparing or running
//! an animation's parameters calls into a script only through them, and a
//! host that animates without one (zgx-c) links none.
use super::{
    build::Ctx,
    engine::Clip,
    param::{P, Tbl},
    target::Target,
};
use crate::{Vm, element::ElementUd, value::Value};
use std::{any::Any, rc::Rc};

/// A script's function.
pub(crate) trait ScriptFn {
    /// A number through it; `n` if it fails (reported).
    fn num(&self, n: f64, vm: &Vm) -> f64;
    /// Tells it about `clip` (a callback), reporting its error.
    fn clip(&self, clip: &Rc<Clip>);
    /// Its value for target `i` of `n`.
    fn per_target(&self, ctx: &Ctx, target: &Target, i: usize, n: usize) -> Result<P, String>;
    fn same(&self, other: &dyn ScriptFn) -> bool;
    fn as_any(&self) -> &dyn Any;
}
impl ScriptFn for mlua::Function {
    fn num(&self, n: f64, vm: &Vm) -> f64 {
        vm.call::<f64>(self, n).unwrap_or_else(|e| {
            vm.report(e);
            n
        })
    }
    fn clip(&self, clip: &Rc<Clip>) {
        if let Some(vm) = clip.owner.vm() {
            let vm = vm.vm();
            let _ = vm
                .call::<()>(self, super::api::ClipUd(clip.clone()))
                .map_err(|e| vm.report(e));
        }
    }
    fn per_target(&self, ctx: &Ctx, target: &Target, i: usize, n: usize) -> Result<P, String> {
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
            Target::Table(t) => t
                .as_any()
                .downcast_ref::<mlua::Table>()
                .map_or(mlua::Value::Nil, |t| mlua::Value::Table(t.clone())),
        };
        vm.call::<mlua::Value>(self, (target, i + 1, n))
            .map(P::from_lua)
            .map_err(|e| e.to_string())
    }
    fn same(&self, other: &dyn ScriptFn) -> bool {
        other
            .as_any()
            .downcast_ref::<mlua::Function>()
            .is_some_and(|f| f == self)
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// A script's table: parameters, or a target whose fields animate.
pub(crate) trait ScriptTable {
    /// The entry named `key`: nil when there is none.
    fn get(&self, key: &str) -> P;
    fn len(&self) -> usize;
    fn list(&self) -> Result<Vec<P>, String>;
    /// Its named entries, in its order, but those in `skip` (made into
    /// nothing).
    fn named(&self, skip: &[&str]) -> Result<Vec<(Rc<str>, P)>, String>;
    /// The value it is, as state holds values.
    fn value(&self, lua: &mlua::Lua) -> Result<Value, String>;
    /// A field, as a target's.
    fn read(&self, name: &str) -> Value;
    fn write(&self, name: &str, value: Value);
    /// Identifies it while it lives.
    fn addr(&self) -> usize;
    fn as_any(&self) -> &dyn Any;
}
impl ScriptTable for mlua::Table {
    fn get(&self, key: &str) -> P {
        self.raw_get::<mlua::Value>(key)
            .map(P::from_lua)
            .unwrap_or(P::Nil)
    }
    fn len(&self) -> usize {
        self.raw_len()
    }
    fn list(&self) -> Result<Vec<P>, String> {
        self.sequence_values::<mlua::Value>()
            .map(|v| v.map(P::from_lua).map_err(|e| e.to_string()))
            .collect()
    }
    fn named(&self, skip: &[&str]) -> Result<Vec<(Rc<str>, P)>, String> {
        Ok(self
            .pairs::<mlua::Value, mlua::Value>()
            .filter_map(|pair| match pair {
                Ok((mlua::Value::String(k), v)) => {
                    let k = text(&k);
                    (!skip.contains(&&*k)).then(|| (k, P::from_lua(v)))
                }
                _ => None,
            })
            .collect())
    }
    fn value(&self, lua: &mlua::Lua) -> Result<Value, String> {
        lua.unpack(mlua::Value::Table(self.clone()))
            .map_err(|e| e.to_string())
    }
    fn read(&self, name: &str) -> Value {
        self.raw_get::<Value>(name).unwrap_or_default()
    }
    fn write(&self, name: &str, value: Value) {
        let _ = match value {
            Value::Num(n) => self.raw_set(name, n),
            Value::Str(s) => self.raw_set(name, &*s),
            Value::Bool(b) => self.raw_set(name, b),
            _ => Ok(()),
        };
    }
    fn addr(&self) -> usize {
        self.to_pointer() as usize
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}
/// A script's string, made once (no `String` on the way).
pub(crate) fn text(s: &mlua::LuaString) -> Rc<str> {
    match s.to_str() {
        Ok(s) => Rc::from(&*s),
        Err(_) => Rc::from(s.to_string_lossy()),
    }
}
/// A script's table as a parameter table.
pub(crate) fn table(t: mlua::Table) -> Tbl {
    Tbl::Lua(Rc::new(t))
}

/// A script's value of another kind (a colour, a state's).
pub(crate) trait ScriptValue {
    fn type_name(&self) -> &'static str;
    fn is_userdata(&self) -> bool;
    /// What it converts to.
    fn value(&self, lua: &mlua::Lua) -> Result<Value, String>;
}
impl ScriptValue for mlua::Value {
    fn type_name(&self) -> &'static str {
        mlua::Value::type_name(self)
    }
    fn is_userdata(&self) -> bool {
        matches!(self, mlua::Value::UserData(_))
    }
    fn value(&self, lua: &mlua::Lua) -> Result<Value, String> {
        lua.unpack(self.clone()).map_err(|e| e.to_string())
    }
}

/// What a script names as an animation's targets: selectors, refs,
/// elements, states, tables, lists of them.
pub(crate) trait ScriptTargets {
    /// The targets it names now.
    fn resolve(&self, ctx: &Ctx) -> Result<Vec<Target>, String>;
}
impl ScriptTargets for mlua::Value {
    fn resolve(&self, ctx: &Ctx) -> Result<Vec<Target>, String> {
        super::api::targets(ctx, self.clone())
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
