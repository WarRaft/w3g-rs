//! The text form of a replay, for people to read and edit: BNI (`bni-rs`,
//! our text forms' reading). `[w3g]` the header and the game, `[settings]`
//! its settings and map, a `[player]` per player record (the host's
//! first), a `[slot]` per slot, then `[game]`: the records after the
//! start, a line each, in order.
//!
//! ```ini
//! [w3g]
//! product=W3XP
//! version=26
//! build=6059
//! ...
//!
//! [game]
//! start=0x1A,1
//! turn=100
//! player=1
//! select=1,1,0x000030E7,0x000030E7
//! order_target=0x0000,0x000D0003,0xFFFFFFFF,0xFFFFFFFF,-7616,2368,0x000019E6,0x000019E6
//! checksum=0x9C3B12F0
//! chat=1,0x20,0,"gg"
//! ```
//!
//! In `[game]`: `turn=<ms>` (`,old` for the older record, 0x1E) starts a
//! turn; in it `player=<id>` starts a player's actions, an action a line
//! after it (its kind's name, [`KINDS`](crate::actions::KINDS), then its
//! fields; a list its count, then its items' fields), and `raw=` the bytes
//! of actions not known. Then `checksum=`, `chat=<player>,<flags>,<mode>,
//! "<text>"` (no mode with the flags 0x10), `leave=<reason>,<player>,
//! <result>,<unknown>`, `start=<kind>,<value>`, `unknown=<10 bytes>`,
//! `countdown=<mode>,<seconds>`. Bytes are hex, two digits each; strings
//! quoted ([`bni_rs::string`]); reals the shortest decimal that reads back
//! as the same `f32` (a NaN its bits). Every field is there: the text
//! gives back the replay's exact data.

use bni_rs::Document;
use bni_rs::ast::{Field, Item, Section};
use bni_rs::string::{quote, unquote};
use parser_rs::bin::Rawcode;
use parser_rs::{ParseError, Span};

use crate::actions::{self, Action, Type, Value};
use crate::{Command, Player, Record, Replay, Settings, Slot};

/// The first section's name.
pub const HEADER: &str = "w3g";

// ---------------------------------------------------------------- writing

struct Out(String);

impl Out {
    fn line(&mut self, key: &str, value: impl std::fmt::Display) {
        self.0 += &format!("{key}={value}\n");
    }
    fn section(&mut self, name: &str) {
        if !self.0.is_empty() {
            self.0.push('\n');
        }
        self.0 += &format!("[{name}]\n");
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn real(v: f32) -> String {
    if v.is_nan() { format!("0x{:08X}", v.to_bits()) } else { v.to_string() }
}

fn values(types: &[(&str, Type)], vals: &[Value], out: &mut Vec<String>) {
    for ((_, t), v) in types.iter().zip(vals) {
        match (t, v) {
            (Type::U8 | Type::U16 | Type::U32, Value::Int(n)) => out.push(n.to_string()),
            (Type::I32, Value::Int(n)) => out.push((*n as i32).to_string()),
            (Type::X8, Value::Int(n)) => out.push(format!("0x{n:02X}")),
            (Type::X16, Value::Int(n)) => out.push(format!("0x{n:04X}")),
            (Type::X32, Value::Int(n)) => out.push(format!("0x{n:08X}")),
            (Type::Code, Value::Int(n)) => out.push(Rawcode::from_int(*n).to_string()),
            (Type::Real, Value::Real(x)) => out.push(real(*x)),
            (Type::Str, Value::Str(s)) => out.push(quote(s)),
            (Type::List(item) | Type::List16(item), Value::List(items)) => {
                out.push(items.len().to_string());
                for i in items {
                    values(item, i, out);
                }
            }
            _ => out.push("?".into()),
        }
    }
}

pub fn to_text(r: &Replay) -> String {
    let mut o = Out(String::new());
    o.section(HEADER);
    o.line("product", r.product);
    o.line("version", r.version);
    o.line("build", r.build);
    o.line("flags", format!("0x{:04X}", r.flags));
    o.line("length", r.length);
    o.line("unknown", format!("0x{:08X}", r.unknown));
    o.line("game", quote(&r.game));
    o.line("private", quote(&r.private));
    o.line("players", r.player_count);
    o.line("type", format!("0x{:08X}", r.game_type));
    o.line("language", format!("0x{:08X}", r.language));
    o.line("seed", format!("0x{:08X}", r.seed));
    o.line("select_mode", format!("0x{:02X}", r.select_mode));
    o.line("start_spots", r.start_spots);
    let s = &r.settings;
    o.section("settings");
    o.line("speed", s.speed);
    o.line("visibility", format!("0x{:02X}", s.visibility));
    o.line("teams", format!("0x{:02X}", s.teams));
    o.line("options", format!("0x{:02X}", s.options));
    o.line("unknown", format!("0x{:02X}", s.unknown));
    o.line("width", s.width);
    o.line("height", s.height);
    o.line("checksum", format!("0x{:08X}", s.checksum));
    o.line("map", quote(&s.map));
    o.line("creator", quote(&s.creator));
    o.line("hash", hex(&s.hash));
    for (i, p) in r.players.iter().enumerate() {
        o.section("player");
        o.line("id", p.id);
        o.line("name", quote(&p.name));
        o.line("extra", hex(&p.extra));
        if i > 0 {
            o.line("unknown", format!("0x{:08X}", p.unknown));
        }
    }
    for s in &r.slots {
        o.section("slot");
        o.line("player", s.player);
        o.line("download", s.download);
        o.line("status", s.status);
        o.line("computer", s.computer);
        o.line("team", s.team);
        o.line("color", s.color);
        o.line("race", format!("0x{:02X}", s.race));
        o.line("ai", s.ai);
        o.line("handicap", s.handicap);
    }
    o.section("game");
    for rec in &r.records {
        match rec {
            Record::Start { kind, value } => o.line("start", format!("0x{kind:02X},{value}")),
            Record::Turn { old, time, commands } => {
                o.line("turn", if *old { format!("{time},old") } else { time.to_string() });
                for c in commands {
                    o.line("player", c.player);
                    for a in &c.actions {
                        match a {
                            Action::Known { id, values: v } => {
                                let k = actions::kind(*id).expect("read by its kind");
                                let mut f = Vec::new();
                                values(k.fields, v, &mut f);
                                o.line(k.name, f.join(","));
                            }
                            Action::Raw(b) => o.line("raw", hex(b)),
                        }
                    }
                }
            }
            Record::Chat { player, flags, mode, text } => match mode {
                Some(m) => o.line("chat", format!("{player},0x{flags:02X},{m},{}", quote(text))),
                None => o.line("chat", format!("{player},0x{flags:02X},{}", quote(text))),
            },
            Record::Checksum(c) => o.line("checksum", format!("0x{c:08X}")),
            Record::Leave { reason, player, result, unknown } => o.line("leave", format!("0x{reason:08X},{player},0x{result:08X},0x{unknown:08X}")),
            Record::Unknown(b) => o.line("unknown", hex(b)),
            Record::Countdown { mode, seconds } => o.line("countdown", format!("{mode},{seconds}")),
        }
    }
    o.0
}

// ---------------------------------------------------------------- reading

/// Is `doc` a replay's text form: is its first section `[w3g]`?
pub fn is_replay_text(doc: &Document) -> bool {
    doc.sections.first().is_some_and(|s| s.name.text == HEADER)
}

/// What [`from_text`] read: the replay when the text has no errors, and
/// every error, in order.
#[derive(Debug, Clone, PartialEq)]
pub struct Parsed {
    pub replay: Option<Replay>,
    pub errors: Vec<ParseError>,
}

pub fn from_text(text: &str) -> Parsed {
    from_bni(&bni_rs::parse_text(text))
}

fn error(span: Span, message: impl Into<String>) -> ParseError {
    let end_col = if span.end_line == span.start_line { span.end_col.max(span.start_col + 1) } else { span.start_col + 1 };
    ParseError { message: message.into(), line: span.start_line, col: span.start_col, end_col }
}

fn item_span(item: &Item) -> Span {
    let start = item.key.as_ref().map_or(item.eq, |k| k.span);
    let end = item.fields.last().map_or(item.eq, |f| f.span);
    Span::new(start.start_line, start.start_col, end.end_line, end.end_col)
}

fn key(item: &Item) -> &str {
    item.key.as_ref().map_or("", |k| k.text.trim())
}

type Res<T> = Result<T, ParseError>;

/// A whole number: decimal, `-` decimal, or `0x` hex.
fn int(f: &Field, min: i64, max: i64) -> Res<i64> {
    let t = f.text();
    let t = t.trim();
    let n = match t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
        Some(h) => i64::from_str_radix(h, 16).ok(),
        None => t.parse::<i64>().ok(),
    };
    n.filter(|n| (min..=max).contains(n)).ok_or_else(|| error(f.span, format!("a whole number from {min} to {max}")))
}

fn real_of(f: &Field) -> Res<f32> {
    let t = f.text();
    let t = t.trim();
    match t.strip_prefix("0x") {
        Some(h) => u32::from_str_radix(h, 16).ok().map(f32::from_bits),
        None => t.parse::<f32>().ok(),
    }
    .ok_or_else(|| error(f.span, "a real number (or 0x and its bits)"))
}

fn code(f: &Field) -> Res<u32> {
    Rawcode::parse(f.text().trim()).map(Rawcode::to_int).ok_or_else(|| error(f.span, "an id of four characters (hpea), or 0x and 8 hex digits"))
}

fn bytes(item: &Item) -> Res<Vec<u8>> {
    let t = item.value_text();
    let t = t.trim();
    let bad = || error(item_span(item), "bytes: hex, two digits each");
    if !t.len().is_multiple_of(2) {
        return Err(bad());
    }
    (0..t.len()).step_by(2).map(|i| t.get(i..i + 2).and_then(|h| u8::from_str_radix(h, 16).ok()).ok_or_else(bad)).collect()
}

/// An item's only field.
fn one(item: &Item) -> Res<&Field> {
    match item.fields.as_slice() {
        [f] => Ok(f),
        _ => Err(error(item_span(item), format!("`{}` has one value", key(item)))),
    }
}

/// A section of `key=value` lines: each key once, each known.
struct Keyed<'a> {
    section: &'a Section,
    items: Vec<(&'a str, &'a Item)>,
}

impl<'a> Keyed<'a> {
    fn new(section: &'a Section, keys: &[&str], errors: &mut Vec<ParseError>) -> Keyed<'a> {
        let mut items: Vec<(&str, &Item)> = Vec::new();
        for item in &section.items {
            let k = key(item);
            if !keys.contains(&k) {
                errors.push(error(item_span(item), format!("[{}] has no `{k}`: it has {}", section.name.text, keys.join(", "))));
            } else if items.iter().any(|(s, _)| *s == k) {
                errors.push(error(item_span(item), format!("`{k}` is set twice")));
            } else {
                items.push((k, item));
            }
        }
        Keyed { section, items }
    }

    fn get(&self, k: &str) -> Res<&'a Item> {
        self.items.iter().find(|(s, _)| *s == k).map(|(_, i)| *i).ok_or_else(|| error(self.section.name.span, format!("[{}] has no `{k}`", self.section.name.text)))
    }

    fn int(&self, k: &str, min: i64, max: i64) -> Res<i64> {
        int(one(self.get(k)?)?, min, max)
    }
    fn u8(&self, k: &str) -> Res<u8> {
        self.int(k, 0, 0xFF).map(|n| n as u8)
    }
    fn u16(&self, k: &str) -> Res<u16> {
        self.int(k, 0, 0xFFFF).map(|n| n as u16)
    }
    fn u32(&self, k: &str) -> Res<u32> {
        self.int(k, 0, 0xFFFF_FFFF).map(|n| n as u32)
    }
    fn str(&self, k: &str) -> Res<String> {
        unquote(one(self.get(k)?)?)
    }
    /// A string of `max` bytes at most: longer, the game loads no replay
    /// (1.26a: "The replay file could not be loaded").
    fn short_str(&self, k: &str, max: usize) -> Res<String> {
        let s = self.str(k)?;
        if s.len() > max {
            let span = item_span(self.get(k)?);
            return Err(error(span, format!("{} bytes: the game loads no replay with `{k}` over {max} (a Cyrillic letter is 2)", s.len())));
        }
        Ok(s)
    }
    fn bytes(&self, k: &str) -> Res<Vec<u8>> {
        bytes(self.get(k)?)
    }
}

fn header(s: &Section, errors: &mut Vec<ParseError>) -> Res<Replay> {
    let keys = ["product", "version", "build", "flags", "length", "unknown", "game", "private", "players", "type", "language", "seed", "select_mode", "start_spots"];
    let k = Keyed::new(s, &keys, errors);
    let product = {
        let f = one(k.get("product")?)?;
        Rawcode::parse(f.text().trim()).filter(|c| c.is_printable()).ok_or_else(|| error(f.span, "four characters: W3XP, WAR3"))?
    };
    Ok(Replay {
        product,
        version: k.u32("version")?,
        build: k.u16("build")?,
        flags: k.u16("flags")?,
        length: k.u32("length")?,
        unknown: k.u32("unknown")?,
        game: k.short_str("game", 31)?,
        private: k.str("private")?,
        player_count: k.u32("players")?,
        game_type: k.u32("type")?,
        language: k.u32("language")?,
        seed: k.u32("seed")?,
        select_mode: k.u8("select_mode")?,
        start_spots: k.u8("start_spots")?,
        ..empty()
    })
}

fn settings(s: &Section, errors: &mut Vec<ParseError>) -> Res<Settings> {
    let keys = ["speed", "visibility", "teams", "options", "unknown", "width", "height", "checksum", "map", "creator", "hash"];
    let k = Keyed::new(s, &keys, errors);
    Ok(Settings {
        speed: k.u8("speed")?,
        visibility: k.u8("visibility")?,
        teams: k.u8("teams")?,
        options: k.u8("options")?,
        unknown: k.u8("unknown")?,
        width: k.u16("width")?,
        height: k.u16("height")?,
        checksum: k.u32("checksum")?,
        map: k.str("map")?,
        creator: k.short_str("creator", 15)?,
        hash: k.bytes("hash")?,
    })
}

fn player(s: &Section, host: bool, errors: &mut Vec<ParseError>) -> Res<Player> {
    let keys: &[&str] = if host { &["id", "name", "extra"] } else { &["id", "name", "extra", "unknown"] };
    let k = Keyed::new(s, keys, errors);
    let extra = k.bytes("extra")?;
    if extra.len() > 255 {
        return Err(error(item_span(k.get("extra")?), "255 bytes at most"));
    }
    Ok(Player { id: k.u8("id")?, name: k.short_str("name", 15)?, extra, unknown: if host { 0 } else { k.u32("unknown")? } })
}

fn slot(s: &Section, errors: &mut Vec<ParseError>) -> Res<Slot> {
    let keys = ["player", "download", "status", "computer", "team", "color", "race", "ai", "handicap"];
    let k = Keyed::new(s, &keys, errors);
    Ok(Slot {
        player: k.u8("player")?,
        download: k.u8("download")?,
        status: k.u8("status")?,
        computer: k.u8("computer")?,
        team: k.u8("team")?,
        color: k.u8("color")?,
        race: k.u8("race")?,
        ai: k.u8("ai")?,
        handicap: k.u8("handicap")?,
    })
}

/// An action's fields from `fields`, from `at` on.
fn action_values(item: &Item, types: &[(&str, Type)], fields: &[Field], at: &mut usize) -> Res<Vec<Value>> {
    let mut out = Vec::new();
    for (name, t) in types {
        let Some(f) = fields.get(*at) else {
            return Err(error(item_span(item), format!("`{}` has no `{name}`", key(item))));
        };
        *at += 1;
        out.push(match t {
            Type::U8 | Type::X8 => Value::Int(int(f, 0, 0xFF)? as u32),
            Type::U16 | Type::X16 => Value::Int(int(f, 0, 0xFFFF)? as u32),
            Type::U32 | Type::X32 => Value::Int(int(f, 0, 0xFFFF_FFFF)? as u32),
            Type::I32 => Value::Int(int(f, i32::MIN as i64, 0xFFFF_FFFF)? as u32),
            Type::Code => Value::Int(code(f)?),
            Type::Real => Value::Real(real_of(f)?),
            Type::Str => Value::Str(unquote(f)?),
            Type::List(item_types) | Type::List16(item_types) => {
                let max = if matches!(t, Type::List(_)) { 0xFFFF_FFFF } else { 0xFFFF };
                let n = int(f, 0, max)?;
                let mut items = Vec::new();
                for _ in 0..n {
                    items.push(action_values(item, item_types, fields, at)?);
                }
                Value::List(items)
            }
        });
    }
    Ok(out)
}

fn action(item: &Item, kind: &actions::Kind) -> Res<Action> {
    let mut at = 0;
    let values = action_values(item, kind.fields, &item.fields, &mut at)?;
    if at < item.fields.len() {
        return Err(error(item.fields[at].span, format!("`{}` has {} values", kind.name, at)));
    }
    Ok(Action::Known { id: kind.id, values })
}

fn game(s: &Section, errors: &mut Vec<ParseError>) -> Vec<Record> {
    let mut records = Vec::new();
    for item in &s.items {
        let k = key(item);
        let f = &item.fields;
        let span = item_span(item);
        let count = |n: usize| if f.len() == n { Ok(()) } else { Err(error(span, format!("`{k}` has {n} values"))) };
        let record = match k {
            "turn" => (|| {
                let old = match f.as_slice() {
                    [_] => false,
                    [_, o] if o.text().trim() == "old" => true,
                    _ => return Err(error(span, "`turn` is its time (ms), then `old` for the older record")),
                };
                Ok(Some(Record::Turn { old, time: int(&f[0], 0, 0xFFFF)? as u16, commands: Vec::new() }))
            })(),
            "player" => (|| {
                let Some(Record::Turn { commands, .. }) = records.last_mut() else {
                    return Err(error(span, "`player` is in a turn: after `turn`"));
                };
                commands.push(Command { player: int(one(item)?, 0, 0xFF)? as u8, actions: Vec::new() });
                Ok(None)
            })(),
            "start" => (|| {
                count(2)?;
                Ok(Some(Record::Start { kind: int(&f[0], 0x1A, 0x1C)? as u8, value: int(&f[1], 0, 0xFFFF_FFFF)? as u32 }))
            })(),
            "checksum" => one(item).and_then(|f| int(f, 0, 0xFFFF_FFFF)).map(|n| Some(Record::Checksum(n as u32))),
            "chat" => (|| {
                let (player, flags, text) = (int(f.first().ok_or_else(|| error(span, "`chat` is the player, flags, mode, text"))?, 0, 0xFF)? as u8, f.get(1), f.last());
                let flags = int(flags.ok_or_else(|| error(span, "`chat` has flags"))?, 0, 0xFF)? as u8;
                let mode = if flags == 0x10 {
                    count(3)?;
                    None
                } else {
                    count(4)?;
                    Some(int(&f[2], 0, 0xFFFF_FFFF)? as u32)
                };
                Ok(Some(Record::Chat { player, flags, mode, text: unquote(text.expect("counted"))? }))
            })(),
            "leave" => (|| {
                count(4)?;
                Ok(Some(Record::Leave {
                    reason: int(&f[0], 0, 0xFFFF_FFFF)? as u32,
                    player: int(&f[1], 0, 0xFF)? as u8,
                    result: int(&f[2], 0, 0xFFFF_FFFF)? as u32,
                    unknown: int(&f[3], 0, 0xFFFF_FFFF)? as u32,
                }))
            })(),
            "unknown" => bytes(item).and_then(|b| b.try_into().map_err(|_| error(span, "`unknown` is 10 bytes"))).map(|b| Some(Record::Unknown(b))),
            "countdown" => (|| {
                count(2)?;
                Ok(Some(Record::Countdown { mode: int(&f[0], 0, 0xFFFF_FFFF)? as u32, seconds: int(&f[1], 0, 0xFFFF_FFFF)? as u32 }))
            })(),
            _ => (|| {
                let a = if k == "raw" {
                    Action::Raw(bytes(item)?)
                } else if let Some(kind) = actions::kind_named(k) {
                    action(item, kind)?
                } else {
                    return Err(error(span, format!("no record or action `{k}`")));
                };
                let Some(Record::Turn { commands, .. }) = records.last_mut() else {
                    return Err(error(span, format!("`{k}` is a player's action: after `player`")));
                };
                let Some(c) = commands.last_mut() else {
                    return Err(error(span, format!("`{k}` is a player's action: after `player`")));
                };
                if matches!(c.actions.last(), Some(Action::Raw(_))) {
                    return Err(error(span, "nothing after `raw`: it runs to the end of the player's actions"));
                }
                c.actions.push(a);
                Ok(None)
            })(),
        };
        match record {
            Ok(Some(r)) => records.push(r),
            Ok(None) => {}
            Err(e) => errors.push(e),
        }
    }
    records
}

/// [`from_text`] of a document already parsed. Its BNI errors come first.
pub fn from_bni(doc: &Document) -> Parsed {
    let mut errors = doc.errors.clone();
    for item in &doc.preamble {
        errors.push(error(item_span(item), format!("a field outside a section: the file starts with [{HEADER}]")));
    }
    let names: Vec<&str> = doc.sections.iter().map(|s| s.name.text.as_str()).collect();
    // [w3g] [settings] [player]+ [slot]* [game]
    let order_ok = {
        let mut i = 0;
        let mut take = |n: &str| names.get(i) == Some(&n) && {
            i += 1;
            true
        };
        let mut ok = take(HEADER) && take("settings") && take("player");
        while ok && take("player") {}
        while ok && take("slot") {}
        ok = ok && take("game");
        ok && i == names.len()
    };
    if !order_ok {
        let span = doc.sections.first().map_or(Span::new(1, 1, 1, 2), |s| s.name.span);
        errors.push(error(span, format!("the sections are [{HEADER}], [settings], a [player] each (the host first), a [slot] each, [game]")));
        return Parsed { replay: None, errors };
    }
    let s = &doc.sections;
    let mut keyed = Vec::new();
    let mut replay = match header(&s[0], &mut keyed) {
        Ok(r) => r,
        Err(e) => {
            errors.push(e);
            empty()
        }
    };
    replay.settings = match settings(&s[1], &mut keyed) {
        Ok(v) => v,
        Err(e) => {
            errors.push(e);
            replay.settings.clone()
        }
    };
    for (i, sec) in s.iter().enumerate().skip(2) {
        match sec.name.text.as_str() {
            "player" => match player(sec, i == 2, &mut keyed) {
                Ok(p) => replay.players.push(p),
                Err(e) => errors.push(e),
            },
            "slot" => match slot(sec, &mut keyed) {
                Ok(v) => replay.slots.push(v),
                Err(e) => errors.push(e),
            },
            _ => replay.records = game(sec, &mut errors),
        }
    }
    errors.extend(keyed);
    if replay.slots.len() > 255 {
        errors.push(error(s[2].name.span, "255 slots at most"));
    }
    errors.sort_by_key(|e| (e.line, e.col));
    errors.dedup();
    let replay = errors.is_empty().then_some(replay);
    Parsed { replay, errors }
}

/// A time in ms as minutes, seconds and ms (`4:00.575`).
fn clock(ms: u64) -> String {
    format!("{}:{:02}.{:03}", ms / 60000, ms / 1000 % 60, ms % 1000)
}

/// The names of the bits of `n` set, from `table`, and what's left in hex.
fn bits(table: &[(u8, &str)], n: u8) -> String {
    let mut out: Vec<String> = table.iter().filter(|(b, _)| n & b != 0).map(|(_, name)| name.to_string()).collect();
    let rest = table.iter().fold(n, |n, (b, _)| n & !b);
    if rest != 0 {
        out.push(format!("0x{rest:X}"));
    }
    out.join(", ")
}

/// What lines of a replay's text form mean, for an editor to show after
/// them: the game's time at the end of each turn, who a `player=` is, an
/// action's fields' names, a slot's race and status, a message's mode.
pub fn hints(doc: &Document) -> Vec<(&Item, String)> {
    if !is_replay_text(doc) {
        return Vec::new();
    }
    let num = |item: &Item| item.fields.first().and_then(|f| int(f, 0, 0xFFFF_FFFF).ok());
    let names: Vec<(i64, String)> = doc
        .sections
        .iter()
        .filter(|s| s.name.text == "player")
        .filter_map(|s| {
            let get = |k: &str| s.items.iter().find(|i| key(i) == k);
            Some((num(get("id")?)?, unquote(get("name")?.fields.first()?).ok()?))
        })
        .collect();
    let mut out = Vec::new();
    let mut time = 0u64;
    for section in &doc.sections {
        for item in &section.items {
            let k = key(item);
            let n = num(item);
            let label = match (section.name.text.as_str(), k) {
                (HEADER, "length") => n.map(|n| clock(n as u64)),
                ("settings", "speed") => n.and_then(|n| ["slow", "normal", "fast"].get(n as usize)).map(|s| s.to_string()),
                ("settings", "visibility") => n.map(|n| bits(&[(0x01, "terrain hidden"), (0x02, "explored"), (0x04, "always visible"), (0x08, "default"), (0x10, "observers on defeat"), (0x20, "observers"), (0x40, "teams together")], n as u8)),
                ("slot", "status") => n.and_then(|n| ["open", "closed", "used"].get(n as usize)).map(|s| s.to_string()),
                ("slot", "race") => n.map(|n| bits(&[(0x01, "human"), (0x02, "orc"), (0x04, "night elf"), (0x08, "undead"), (0x20, "random"), (0x40, "selectable")], n as u8)),
                ("slot", "computer") => n.map(|n| if n == 1 { "computer" } else { "not a computer" }.to_string()),
                ("slot", "team") => n.filter(|n| *n == 12).map(|_| "observers".to_string()),
                ("game", "turn") => n.map(|n| {
                    time += n as u64;
                    clock(time)
                }),
                ("game", "player") => n.and_then(|n| names.iter().find(|(id, _)| *id == n)).map(|(_, name)| name.clone()),
                ("game", "chat") => match item.fields.as_slice() {
                    [_, _, mode, _] => int(mode, 0, 0xFFFF_FFFF).ok().map(|m| match m {
                        0 => "to all".to_string(),
                        1 => "to allies".to_string(),
                        2 => "to observers".to_string(),
                        m => format!("to player {}", m - 2),
                    }),
                    _ => None,
                },
                ("game", k) => actions::kind_named(k).filter(|kind| !kind.fields.is_empty()).map(|kind| actions::field_names(kind.fields)),
                _ => None,
            };
            if let Some(label) = label.filter(|l| !l.is_empty()) {
                out.push((item, label));
            }
        }
    }
    out
}

fn empty() -> Replay {
    Replay {
        product: Rawcode(*b"W3XP"),
        version: 0,
        build: 0,
        flags: 0,
        length: 0,
        unknown: 0,
        players: Vec::new(),
        game: String::new(),
        private: String::new(),
        settings: Settings { speed: 0, visibility: 0, teams: 0, options: 0, unknown: 0, width: 0, height: 0, checksum: 0, map: String::new(), creator: String::new(), hash: Vec::new() },
        player_count: 0,
        game_type: 0,
        language: 0,
        slots: Vec::new(),
        seed: 0,
        select_mode: 0,
        start_spots: 0,
        records: Vec::new(),
    }
}

#[cfg(test)]
#[path = "text.test.rs"]
mod tests;
