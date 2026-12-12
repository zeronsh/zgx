//! `ui.background(path, arg)`: a module run off the interface's thread, in
//! a VM of its own, its result a promise settled back on it. A VM can't
//! share a function, a table or a state with another thread, so the work is
//! a module (`path`, from the script's directory, as an image's `src` is)
//! that returns a function, and what goes in and comes out is plain data,
//! copied as JSON carries it. On the desktop it runs on a thread of its own
//! (not the shared work threads, which a long run would keep from decoding
//! pictures); in the browser (wasm32), which has one thread, at the next
//! turn. As Odin's `background`, nothing stops a run: one no longer awaited
//! finishes on its own, its answer unheard.
use crate::{Files, Value, calls, errors::Kind, lazy::Lazy};
use mlua::{FromLua, Lua};

pub(crate) fn install(lazy: &Lazy, files: Files) {
    lazy.ui(&["background"], move |lua, ui| {
        let files = files.clone();
        let entry = lua.create_function(move |lua, (path, arg): (String, Value)| {
            start(lua, &files, &path, &arg)
        })?;
        ui.raw_set("background", entry)
    });
}

/// Reads the module at `path`, sends it and `arg` off to run, and gives the
/// promise of its result.
fn start(lua: &Lua, files: &Files, path: &str, arg: &Value) -> mlua::Result<calls::PromiseUd> {
    let env = crate::node::env(lua)?;
    let base = env
        .vm
        .upgrade()
        .and_then(|vm| vm.base.clone())
        .unwrap_or_default();
    drop(env);
    let base = base.canonicalize().unwrap_or(base);
    let file = crate::normalize(&base.join(path));
    if !crate::within(&base, &file) {
        return Err(mlua::Error::runtime(format!(
            "ui.background(\"{path}\"): the module isn't inside the script's directory"
        )));
    }
    let source = files
        .read(&file)
        .map_err(|e| mlua::Error::runtime(format!("ui.background(\"{path}\"): {e}")))?;
    // Bytecode only from a bundle the app's build compiled.
    let text_only = files.text_only();
    let (name, arg) = (path.to_owned(), arg.to_json());
    let promise = calls::pending(lua, format!("background {path}"))?;
    let (tell, mut heard) = zgx::task::latest::<Result<String, String>>();
    #[cfg(not(target_arch = "wasm32"))]
    {
        let told = tell.clone();
        let started = std::thread::Builder::new()
            .name("zgx-script background".into())
            .spawn(move || {
                told.send(run(&name, &source, text_only, &arg));
            });
        if let Err(e) = started {
            tell.send(Err(format!(
                "ui.background(\"{path}\"): no thread to run it: {e}"
            )));
        }
    }
    calls::settle_with(lua, &promise, Kind::Raised, async move {
        // One thread in the browser: the next turn's, so what called it
        // goes on first.
        #[cfg(target_arch = "wasm32")]
        {
            zgx::task::yield_now().await;
            tell.send(run(&name, &source, text_only, &arg));
        }
        let json = heard.recv().await.ok_or("its thread stopped")??;
        crate::json::parse(&json).map_err(|e| e.to_string())
    })?;
    Ok(calls::PromiseUd(promise))
}

/// The module `source` (`name` in its messages) in a VM of its own, its
/// function called with `arg` (JSON): what it returns, as JSON.
fn run(name: &str, source: &[u8], text_only: bool, arg: &str) -> Result<String, String> {
    let failed = |e: mlua::Error| format!("ui.background(\"{name}\"): {e}");
    let lua = Lua::new();
    lua.sandbox(true).map_err(failed)?;
    let mut chunk = lua.load(source).set_name(format!("@{name}"));
    if text_only {
        chunk = chunk.set_mode(mlua::chunk::ChunkMode::Text);
    }
    let work = match chunk.eval::<mlua::Value>().map_err(failed)? {
        mlua::Value::Function(work) => work,
        other => {
            // Luau's names: an integer is a number to a script.
            let kind = match other {
                mlua::Value::Integer(_) => "number",
                other => other.type_name(),
            };
            return Err(format!(
                "ui.background(\"{name}\"): the module returns a function, not {kind}"
            ));
        }
    };
    let arg = crate::json::decode_to_lua(&lua, arg.as_bytes())
        .map_err(|_| format!("ui.background(\"{name}\"): its argument isn't plain data"))?;
    let out: mlua::Value = work.call(arg).map_err(failed)?;
    Ok(Value::from_lua(out, &lua).map_err(failed)?.to_json())
}
