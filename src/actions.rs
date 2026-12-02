//! A player's actions in a turn: each a byte, its kind ([`KINDS`]), then
//! its fields. The kinds and their fields are the community's
//! description's (w3g_actions.txt; w3gjs), for the classic game since
//! 1.13. An action of a kind not known, or whose fields don't fit, is kept
//! as its bytes with everything after it in the turn ([`Action::Raw`]):
//! where the next one starts can't be known.

use parser_rs::bin::{Reader, Writer};
use parser_rs::{BinError, BinResult};

/// A field's type, and how the text form writes it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Type {
    U8,
    U16,
    U32,
    I32,
    /// Hexadecimal: flags, ids.
    X8,
    X16,
    X32,
    /// A `u32` that's an id of the game's (`hpea`) or an order's number
    /// (`0x000D0003`): as [`parser_rs::bin::Rawcode`] writes it.
    Code,
    Real,
    /// A string ending with a zero.
    Str,
    /// A `u32` count, then that many of the fields.
    List(&'static [(&'static str, Type)]),
    /// A `u16` count, then that many of the fields.
    List16(&'static [(&'static str, Type)]),
}

/// A field's value.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Int(u32),
    Real(f32),
    Str(String),
    List(Vec<Vec<Value>>),
}

/// An action.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    /// Of a kind of [`KINDS`]: its fields' values, in order.
    Known { id: u8, values: Vec<Value> },
    /// Bytes from an action not read to the end of the player's actions.
    Raw(Vec<u8>),
}

/// A kind of action: its byte, its name in the text form, its fields.
pub struct Kind {
    pub id: u8,
    pub name: &'static str,
    pub fields: &'static [(&'static str, Type)],
}

use Type::*;

const ORDER: [(&str, Type); 4] = [("flags", X16), ("order", Code), ("unknown_a", X32), ("unknown_b", X32)];
const OBJECT: [(&str, Type); 2] = [("object", X32), ("object_b", X32)];
const CACHE: [(&str, Type); 3] = [("file", Str), ("mission", Str), ("key", Str)];

macro_rules! fields {
    ($($part:expr),* $(,)?) => {{
        const N: usize = 0 $(+ $part.len())*;
        const F: [(&str, Type); N] = {
            let mut out = [("", U8); N];
            let mut n = 0;
            $(
                let part: &[(&str, Type)] = &$part;
                let mut i = 0;
                while i < part.len() {
                    out[n] = part[i];
                    n += 1;
                    i += 1;
                }
            )*
            let _ = n;
            out
        };
        &F
    }};
}

const UNITS: [(&str, Type); 1] = [("units", List16(&OBJECT))];
const POINT: [(&str, Type); 2] = [("x", Real), ("y", Real)];
const SECOND: [(&str, Type); 6] = [("order_b", Code), ("flags_b", X32), ("category", X32), ("owner", U8), ("x_b", Real), ("y_b", Real)];

/// Every kind known.
pub const KINDS: &[Kind] = &[
    Kind { id: 0x01, name: "pause", fields: &[] },
    Kind { id: 0x02, name: "resume", fields: &[] },
    Kind { id: 0x03, name: "set_speed", fields: &[("speed", U8)] },
    Kind { id: 0x04, name: "speed_up", fields: &[] },
    Kind { id: 0x05, name: "speed_down", fields: &[] },
    Kind { id: 0x06, name: "save", fields: &[("file", Str)] },
    Kind { id: 0x07, name: "saved", fields: &[("unknown", X32)] },
    Kind { id: 0x10, name: "order", fields: &ORDER },
    Kind { id: 0x11, name: "order_point", fields: fields!(ORDER, POINT) },
    Kind { id: 0x12, name: "order_target", fields: fields!(ORDER, POINT, OBJECT) },
    Kind { id: 0x13, name: "give_item", fields: fields!(ORDER, POINT, OBJECT, [("item", X32), ("item_b", X32)]) },
    Kind { id: 0x14, name: "order_two_points", fields: fields!(ORDER, POINT, SECOND) },
    Kind { id: 0x15, name: "order_two_points_target", fields: fields!(ORDER, POINT, SECOND, OBJECT) },
    Kind { id: 0x16, name: "select", fields: fields!([("mode", U8)], UNITS) },
    Kind { id: 0x17, name: "assign_group", fields: fields!([("group", U8)], UNITS) },
    Kind { id: 0x18, name: "select_group", fields: &[("group", U8), ("unknown", X8)] },
    Kind { id: 0x19, name: "select_subgroup", fields: fields!([("unit", Code)], OBJECT) },
    Kind { id: 0x1A, name: "pre_subselect", fields: &[] },
    Kind { id: 0x1B, name: "select_unit", fields: fields!([("unknown", X8)], OBJECT) },
    Kind { id: 0x1C, name: "select_item", fields: fields!([("unknown", X8)], OBJECT) },
    Kind { id: 0x1D, name: "cancel_revival", fields: &OBJECT },
    Kind { id: 0x1E, name: "dequeue", fields: &[("slot", U8), ("unit", Code)] },
    Kind { id: 0x1F, name: "action_1f", fields: &[("slot", U8), ("unit", Code)] },
    Kind { id: 0x20, name: "cheat_thedudeabides", fields: &[] },
    Kind { id: 0x21, name: "action_21", fields: &[("unknown_a", X32), ("unknown_b", X32)] },
    Kind { id: 0x22, name: "cheat_somebodysetupusthebomb", fields: &[] },
    Kind { id: 0x23, name: "cheat_warpten", fields: &[] },
    Kind { id: 0x24, name: "cheat_iocainepowder", fields: &[] },
    Kind { id: 0x25, name: "cheat_pointbreak", fields: &[] },
    Kind { id: 0x26, name: "cheat_whosyourdaddy", fields: &[] },
    Kind { id: 0x27, name: "cheat_keysersoze", fields: &[("unknown", X8), ("gold", I32)] },
    Kind { id: 0x28, name: "cheat_leafittome", fields: &[("unknown", X8), ("lumber", I32)] },
    Kind { id: 0x29, name: "cheat_thereisnospoon", fields: &[] },
    Kind { id: 0x2A, name: "cheat_strengthandhonor", fields: &[] },
    Kind { id: 0x2B, name: "cheat_itvexesme", fields: &[] },
    Kind { id: 0x2C, name: "cheat_whoisjohngalt", fields: &[] },
    Kind { id: 0x2D, name: "cheat_greedisgood", fields: &[("unknown", X8), ("amount", I32)] },
    Kind { id: 0x2E, name: "cheat_daylightsavings", fields: &[("time", Real)] },
    Kind { id: 0x2F, name: "cheat_iseedeadpeople", fields: &[] },
    Kind { id: 0x50, name: "alliance", fields: &[("slot", U8), ("flags", X32)] },
    Kind { id: 0x51, name: "transfer", fields: &[("slot", U8), ("gold", U32), ("lumber", U32)] },
    Kind { id: 0x60, name: "trigger_chat", fields: &[("unknown_a", X32), ("unknown_b", X32), ("text", Str)] },
    Kind { id: 0x61, name: "escape", fields: &[] },
    Kind { id: 0x62, name: "trigger_sleep", fields: &[("unknown_a", X32), ("unknown_b", X32), ("unknown_c", X32)] },
    Kind { id: 0x63, name: "action_63", fields: &[("unknown_a", X32), ("unknown_b", X32)] },
    Kind { id: 0x64, name: "trackable_hit", fields: &OBJECT },
    Kind { id: 0x65, name: "trackable_track", fields: &OBJECT },
    Kind { id: 0x66, name: "hero_skills", fields: &[] },
    Kind { id: 0x67, name: "build_menu", fields: &[] },
    Kind { id: 0x68, name: "ping", fields: fields!(POINT, [("unknown", X32)]) },
    Kind { id: 0x69, name: "continue_b", fields: &[("unknown_a", X32), ("unknown_b", X32), ("unknown_c", X32), ("unknown_d", X32)] },
    Kind { id: 0x6A, name: "continue_a", fields: &[("unknown_a", X32), ("unknown_b", X32), ("unknown_c", X32), ("unknown_d", X32)] },
    Kind { id: 0x6B, name: "sync_integer", fields: fields!(CACHE, [("value", I32)]) },
    Kind { id: 0x6C, name: "sync_real", fields: fields!(CACHE, [("value", Real)]) },
    Kind { id: 0x6D, name: "sync_boolean", fields: fields!(CACHE, [("value", U8)]) },
    Kind {
        id: 0x6E,
        name: "sync_unit",
        fields: fields!(
            CACHE,
            [
                ("unit", Code),
                ("items", List(&[("item", Code), ("charges", U32), ("flags", X32)])),
                ("xp", U32),
                ("level", U32),
                ("skill_points", U32),
                ("proper_name", X32),
                ("strength", U32),
                ("strength_bonus", Real),
                ("agility", U32),
                ("speed", Real),
                ("cooldown", Real),
                ("agility_bonus", Real),
                ("intelligence", U32),
                ("intelligence_bonus", Real),
                ("abilities", List(&[("ability", Code), ("level", U32)])),
                ("life", Real),
                ("mana", Real),
                ("sight", Real),
                ("damage", List(&[("value", U32)])),
                ("defense", Real),
                ("groups", X16),
            ]
        ),
    },
    Kind { id: 0x70, name: "clear_integer", fields: &CACHE },
    Kind { id: 0x71, name: "clear_real", fields: &CACHE },
    Kind { id: 0x72, name: "clear_boolean", fields: &CACHE },
    Kind { id: 0x73, name: "clear_unit", fields: &CACHE },
    Kind { id: 0x75, name: "arrow_key", fields: &[("key", U8)] },
];

/// The kind of byte `id`.
pub fn kind(id: u8) -> Option<&'static Kind> {
    KINDS.iter().find(|k| k.id == id)
}

/// The kind named `name` in the text form.
pub fn kind_named(name: &str) -> Option<&'static Kind> {
    KINDS.iter().find(|k| k.name == name)
}

fn read_fields(r: &mut Reader, fields: &[(&str, Type)]) -> BinResult<Vec<Value>> {
    let mut out = Vec::new();
    for (_, t) in fields {
        out.push(match t {
            U8 | X8 => Value::Int(r.u8()? as u32),
            U16 | X16 => Value::Int(r.u16()? as u32),
            U32 | I32 | X32 | Code => Value::Int(r.u32()?),
            Real => Value::Real(r.f32()?),
            Str => Value::Str(r.cstr()?),
            List(item) | List16(item) => {
                let n = if matches!(t, List(_)) { r.u32()? as usize } else { r.u16()? as usize };
                if n > r.remaining() {
                    return Err(r.error(format!("{n} items in {} bytes", r.remaining())));
                }
                Value::List((0..n).map(|_| read_fields(r, item)).collect::<BinResult<_>>()?)
            }
        });
    }
    Ok(out)
}

/// A player's actions in a turn.
pub fn read(bytes: &[u8]) -> Vec<Action> {
    let mut r = Reader::new(bytes);
    let mut out = Vec::new();
    while !r.is_empty() {
        let at = r.pos();
        let id = bytes[at];
        r.u8().expect("not at the end");
        let read = kind(id).map(|k| read_fields(&mut r, k.fields));
        match read {
            Some(Ok(values)) => out.push(Action::Known { id, values }),
            _ => {
                out.push(Action::Raw(bytes[at..].to_vec()));
                break;
            }
        }
    }
    out
}

fn write_fields(w: &mut Writer, fields: &[(&str, Type)], values: &[Value]) -> BinResult<()> {
    if fields.len() != values.len() {
        return Err(BinError::new(w.len(), format!("{} values for {} fields", values.len(), fields.len())));
    }
    for ((name, t), v) in fields.iter().zip(values) {
        let wrong = || BinError::new(w.len(), format!("`{name}`: a value of another type"));
        match (t, v) {
            (U8 | X8, Value::Int(n)) => w.u8(u8::try_from(*n).map_err(|_| wrong())?),
            (U16 | X16, Value::Int(n)) => w.u16(u16::try_from(*n).map_err(|_| wrong())?),
            (U32 | I32 | X32 | Code, Value::Int(n)) => w.u32(*n),
            (Real, Value::Real(x)) => w.f32(*x),
            (Str, Value::Str(s)) => w.cstr(s)?,
            (List(item) | List16(item), Value::List(items)) => {
                if matches!(t, List(_)) {
                    w.count(items.len())?;
                } else {
                    w.u16(u16::try_from(items.len()).map_err(|_| BinError::new(w.len(), format!("`{name}`: {} items (65535 at most)", items.len())))?);
                }
                for i in items {
                    write_fields(w, item, i)?;
                }
            }
            _ => return Err(wrong()),
        }
    }
    Ok(())
}

/// A player's actions' bytes.
pub fn write(actions: &[Action]) -> BinResult<Vec<u8>> {
    let mut w = Writer::new();
    for (i, a) in actions.iter().enumerate() {
        match a {
            Action::Known { id, values } => {
                let k = kind(*id).ok_or_else(|| BinError::new(w.len(), format!("an action of kind {id:#04x}, not known")))?;
                w.u8(*id);
                write_fields(&mut w, k.fields, values)?;
            }
            Action::Raw(bytes) if i + 1 == actions.len() => w.bytes(bytes),
            Action::Raw(_) => return Err(BinError::new(w.len(), "bytes not read are the player's last action")),
        }
    }
    Ok(w.into_bytes())
}

/// The names of a kind's fields, as its text has them: a list's count,
/// then its items' fields (`units, then object, object_b each`).
pub fn field_names(fields: &[(&str, Type)]) -> String {
    let names: Vec<String> = fields
        .iter()
        .map(|(name, t)| match t {
            List(item) | List16(item) => format!("{name}, then {} each", field_names(item)),
            _ => name.to_string(),
        })
        .collect();
    names.join(", ")
}
