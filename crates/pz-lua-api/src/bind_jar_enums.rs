//! Enums the game's Lua reads whose constants carry a string id, read at
//! start-up from the installed `projectzomboid.jar`:
//! `zombie.core.properties.IsoObjectChange` and
//! `zombie.scripting.objects.WeaponReloadType` (Build 42.23).

use crate::bind_character_sim::chr_from_value;
use crate::events::EventManager;
use crate::expose::{enum_value, expose_class, expose_labeled_enum, JavaEnum};
use pz_classfile::{Jar, Value as ClassValue};
use pz_kahlua::{Thread, Value};
use std::cell::RefCell;

pub const OBJECT_CHANGE_CLASS: &str = "zombie.core.properties.IsoObjectChange";
pub const RELOAD_TYPE_CLASS: &str = "zombie.scripting.objects.WeaponReloadType";

thread_local! {
    /// `(id, constant name)` of [`RELOAD_TYPE_CLASS`].
    static RELOAD_TYPES: RefCell<Vec<(&'static str, &'static str)>> = const { RefCell::new(Vec::new()) };
}

/// Constant names and their first string argument, in `values()` order.
fn read(jar: &Jar, class: &str) -> Result<Vec<(String, String)>, String> {
    let path = class.replace('.', "/");
    let names = pz_classfile::enum_constants(jar, &path).map_err(|e| e.to_string())?;
    let ctors = pz_classfile::self_constructed_constants(jar, &path).map_err(|e| e.to_string())?;
    names
        .into_iter()
        .map(|name| match ctors.iter().find(|(f, _)| *f == name).map(|(_, a)| a.as_slice()) {
            Some([ClassValue::Str(_), ClassValue::Int(_), ClassValue::Str(id), ..]) => Ok((name, id.clone())),
            args => Err(format!("{class}.{name}: unexpected constructor arguments {args:?}")),
        })
        .collect()
}

fn leak(s: &str) -> &'static str {
    Box::leak(s.to_string().into_boxed_str())
}

fn register(thread: &mut Thread, class: &'static str, constants: &[(String, String)]) {
    let names: Vec<_> = constants.iter().map(|(n, _)| leak(n)).collect();
    let ids: Vec<_> = constants.iter().map(|(_, id)| leak(id)).collect();
    expose_labeled_enum(thread, class, &names, &ids);
    if class == RELOAD_TYPE_CLASS {
        RELOAD_TYPES.with(|t| *t.borrow_mut() = ids.into_iter().zip(names).collect());
    }
}

/// `HandWeapon.getWeaponReloadType()`: the constant with the script's id,
/// `NONE` (the empty id) without one.
pub fn reload_type_value(id: Option<&str>) -> Value {
    let id = id.unwrap_or("");
    let name = RELOAD_TYPES.with(|t| t.borrow().iter().find(|(i, _)| i.eq_ignore_ascii_case(id)).map(|(_, n)| *n));
    name.map_or(Value::Nil, |n| enum_value(RELOAD_TYPE_CLASS, n))
}

/// `sendObjectChange(change[, args])`: tells clients about a change the
/// caller has already made to the object, so a single-player game has
/// nothing to apply. `MECHANIC_ACTION_DONE` carries no object state; its
/// receiver raises `OnMechanicActionDone(character, success)`.
fn register_send_object_change(thread: &mut Thread, events: EventManager) {
    for class in [crate::bind_world_object::ISO_OBJECT, crate::bind_character_sim::ISO_GAME_CHARACTER_CLASS] {
        let events = events.clone();
        expose_class(thread, class, None).method("sendObjectChange", move |c| {
            let done = match c.arg(1) {
                Value::Object(o) => o
                    .as_any()
                    .downcast_ref::<JavaEnum>()
                    .is_some_and(|e| e.class == OBJECT_CHANGE_CLASS && e.name == "MECHANIC_ACTION_DONE"),
                Value::Str(s) => &*s == "mechanicActionDone",
                _ => false,
            };
            if done && chr_from_value(&c.arg(0)).is_some() {
                let success = c.arg(2).as_table().is_some_and(|t| t.get_str("success").truthy());
                let args = [c.arg(0), Value::Bool(success)];
                events.trigger(c.thread, "OnMechanicActionDone", &args);
            }
            Ok(0)
        });
    }
}

pub fn register_from_jar(thread: &mut Thread, events: EventManager, jar: Option<&Jar>) {
    register_send_object_change(thread, events);
    let Some(jar) = jar else { return };
    for class in [OBJECT_CHANGE_CLASS, RELOAD_TYPE_CLASS] {
        if !jar.contains(&format!("{}.class", class.replace('.', "/"))) {
            continue;
        }
        match read(jar, class) {
            Ok(constants) => register(thread, class, &constants),
            Err(e) => (thread.log)(&format!("bind_jar_enums: {e}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pz_kahlua::TableRef;

    fn pairs(list: &[(&str, &str)]) -> Vec<(String, String)> {
        list.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()
    }

    #[test]
    fn reload_types_compare_by_identity_and_print_their_id() {
        let mut t = Thread::new(TableRef::new());
        pz_kahlua::stdlib::install(&mut t, None).unwrap();
        register(&mut t, RELOAD_TYPE_CLASS, &pairs(&[("NONE", ""), ("BOLT_ACTION_NO_MAG", "boltactionnomag")]));
        t.globals().set_str("gun", reload_type_value(Some("boltactionnomag")));
        t.globals().set_str("bat", reload_type_value(None));
        let src = r#"
            local function assert(v) if not v then error("failed") end end
            assert(gun == WeaponReloadType.BOLT_ACTION_NO_MAG and tostring(gun) == "boltactionnomag")
            assert(gun:toString() == "boltactionnomag" and gun:name() == "BOLT_ACTION_NO_MAG")
            assert(bat == WeaponReloadType.NONE)
        "#;
        let f = pz_kahlua::stdlib::load_string(src, Some("t"), t.globals().clone()).unwrap();
        t.call(&f, &[]).unwrap();
    }

    #[test]
    fn game_jar_constants() {
        let Ok(dir) = std::env::var("PZ_GAME_DIR") else {
            eprintln!("PZ_GAME_DIR not set; skipping");
            return;
        };
        let jar = Jar::open(std::path::Path::new(&dir).join("projectzomboid.jar")).unwrap();
        let changes = read(&jar, OBJECT_CHANGE_CLASS).unwrap();
        assert!(changes.contains(&("MECHANIC_ACTION_DONE".into(), "mechanicActionDone".into())));
        let reload = read(&jar, RELOAD_TYPE_CLASS).unwrap();
        assert!(reload.contains(&("SHOTGUN".into(), "shotgun".into())));
    }
}
