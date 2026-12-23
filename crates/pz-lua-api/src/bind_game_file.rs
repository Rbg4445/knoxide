//! `zombie.Lua.GameFile` (Build 42.23): the files under `<cache>/Lua` that
//! the base game's own Lua reads and writes, and the global `iter(list)`
//! its `lines()` results are walked with.
//!
//! The constants and file names are read at start-up from the installed
//! `projectzomboid.jar`; an install without the class leaves it unbound.

use crate::bind_java_util::{list_value, JavaList};
use crate::expose::{enum_value, expose_enum, global, with_this, JavaEnum};
use pz_classfile::{Jar, Value as ClassValue};
use pz_fs::GameFs;
use pz_kahlua::{LuaError, NativeFunction, Thread, Value};
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;

pub const GAME_FILE_CLASS: &str = "zombie.Lua.GameFile";
const GAME_FILE_PATH: &str = "zombie/Lua/GameFile";

/// Constant names and file names, in `values()` order.
pub fn read(jar: &Jar) -> Result<Vec<(String, String)>, String> {
    let names = pz_classfile::enum_constants(jar, GAME_FILE_PATH).map_err(|e| e.to_string())?;
    let ctors = pz_classfile::self_constructed_constants(jar, GAME_FILE_PATH).map_err(|e| e.to_string())?;
    names
        .into_iter()
        .map(|name| match ctors.iter().find(|(f, _)| *f == name).map(|(_, a)| a.as_slice()) {
            Some([ClassValue::Str(_), ClassValue::Int(_), ClassValue::Str(file), ..]) => Ok((name, file.clone())),
            args => Err(format!("{name}: unexpected constructor arguments {args:?}")),
        })
        .collect()
}

pub fn register(thread: &mut Thread, fs: Rc<RefCell<GameFs>>, files: &[(String, String)]) {
    let names: Vec<&'static str> = files.iter().map(|(n, _)| &*Box::leak(n.clone().into_boxed_str())).collect();
    let b = expose_enum(thread, GAME_FILE_CLASS, &names);
    let files: Rc<Vec<String>> = Rc::new(files.iter().map(|(_, f)| f.clone()).collect());
    let path = Rc::new(move |ordinal: i32| -> PathBuf {
        PathBuf::from(crate::bind_misc::lua_cache_dir(&fs.borrow())).join(&files[ordinal as usize])
    });
    let p = path.clone();
    b.method("exists", move |c| {
        let ordinal = with_this::<JavaEnum, _>(c, |e| e.ordinal)?;
        Ok(c.push(p(ordinal).exists()))
    });
    // A missing file reads as an empty list: callers iterate it unchecked.
    let p = path.clone();
    b.method("lines", move |c| {
        let ordinal = with_this::<JavaEnum, _>(c, |e| e.ordinal)?;
        let lines = match std::fs::read(p(ordinal)) {
            Ok(bytes) => crate::bind_misc::split_lines(&String::from_utf8_lossy(&bytes)),
            Err(_) => Vec::new(),
        };
        Ok(c.push(list_value(lines.into_iter().map(Value::from).collect())))
    });
    // Always starts an empty file.
    b.method("writer", move |c| {
        let ordinal = with_this::<JavaEnum, _>(c, |e| e.ordinal)?;
        let path = path(ordinal);
        let file = std::fs::File::create(&path).map_err(|e| {
            LuaError::runtime(format!("GameFile.writer: {}: {e}", path.display()))
        })?;
        Ok(c.push(crate::bind_misc::file_writer_value(file)))
    });
}

/// `iter(list)`: a generic-`for` iterator over `(index, value)` with
/// one-based indices (`ModSelectorModel` tests its first line with 1).
pub fn register_iter(thread: &mut Thread) {
    global(thread, "iter", |c| {
        let list = c.arg(0);
        let is_list = matches!(&list, Value::Object(o) if o.as_any().is::<JavaList>());
        if !is_list {
            return Err(crate::bind_java_util::class_cast(&list, "java.util.List"));
        }
        let at = Cell::new(0usize);
        let next = NativeFunction::new("iter", move |c| {
            let Value::Object(o) = &list else { return Ok(0) };
            let items = o.as_any().downcast_ref::<JavaList>().unwrap().snapshot();
            let i = at.get();
            match items.get(i) {
                Some(v) => {
                    at.set(i + 1);
                    c.push(Value::from((i + 1) as f64));
                    c.push(v.clone());
                    Ok(2)
                }
                None => Ok(c.push(Value::Nil)),
            }
        });
        Ok(c.push(Value::Native(next)))
    });
}

pub fn register_from_jar(thread: &mut Thread, fs: Rc<RefCell<GameFs>>, jar: Option<&Jar>) {
    register_iter(thread);
    let Some(jar) = jar.filter(|j| j.contains(&format!("{GAME_FILE_PATH}.class"))) else { return };
    match read(jar) {
        Ok(files) => register(thread, fs, &files),
        Err(e) => (thread.log)(&format!("bind_game_file: {e}")),
    }
}

/// The constant called `name`, for Rust callers and tests.
pub fn game_file(name: &str) -> Value {
    enum_value(GAME_FILE_CLASS, name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use pz_kahlua::TableRef;

    #[test]
    fn game_files_write_read_and_iterate_from_one() {
        let dir = std::env::temp_dir().join(format!("pz-game-file-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut fs = GameFs::new(&dir);
        fs.set_cache_dir(&dir);
        let fs = Rc::new(RefCell::new(fs));
        let mut t = Thread::new(TableRef::new());
        pz_kahlua::stdlib::install(&mut t, None).unwrap();
        crate::bind_java_util::register(&mut t);
        let events = crate::events::EventManager::register(&t.globals().clone(), "Events", &[]);
        crate::bind_misc::register(&mut t, fs.clone(), events);
        register_iter(&mut t);
        register(&mut t, fs, &[("KEYS".into(), "keys.ini".into()), ("HOST".into(), "host.ini".into())]);
        let src = r#"
            local function check(v, what) if not v then error(what) end end
            check(not GameFile.KEYS:exists(), "exists before writing")
            check(GameFile.KEYS:lines():isEmpty(), "missing file has no lines")
            for _ in iter(GameFile.HOST:lines()) do error("no iteration expected") end
            local w = GameFile.KEYS:writer()
            w:write("a=1\r\n"); w:write("b=2\r\n"); w:close()
            check(GameFile.KEYS:exists() and not GameFile.HOST:exists(), "exists after writing")
            local seen = ""
            for i, line in iter(GameFile.KEYS:lines()) do seen = seen .. i .. ":" .. line .. ";" end
            GameFile.KEYS:writer():close()
            check(GameFile.KEYS:lines():isEmpty(), "writer truncates")
            return seen
        "#;
        let p = pz_kahlua::compiler::compile(src, Some("t"), None, None).unwrap();
        let f = Value::Closure(pz_kahlua::vm::LuaClosure::new(Rc::new(p), t.globals().clone()));
        let r = t.call(&f, &[]).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        assert!(matches!(&r[..], [Value::Str(s)] if &**s == "1:a=1;2:b=2;"), "{r:?}");
    }
}
