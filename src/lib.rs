//! Reader and writer for Warcraft III replays (`.w3g`) of the classic
//! game (header version 1: The Frozen Throne and Reign of Chaos up to
//! 1.31): who played, the game's settings and map, and what happened turn
//! by turn: each player's actions, chat, leaving, and after each turn the
//! checksum of the game's state its recorder computed.
//!
//! ```no_run
//! let bytes = std::fs::read("LastReplay.w3g").unwrap();
//! let replay = w3g_rs::parse(&bytes).unwrap();
//! println!("{} on {}", replay.game, replay.settings.map);
//! let again = w3g_rs::parse(&replay.to_bytes().unwrap()).unwrap();
//! assert_eq!(again, replay);
//! ```
//!
//! Reading and writing are exact on the replay's data (what its blocks
//! hold once inflated): [`data`] of a file and of the file written back
//! are the same bytes. The blocks are compressed again (zlib, the game's
//! fastest level), so the file's own bytes may differ; its header's CRC
//! and each block's checksum are computed as the game's are. For people,
//! a replay has a text form ([`text`]).
//!
//! The format (the community's description, w3g_format.txt, checked on
//! replays recorded by 1.26a):
//!
//! - **The header**, 68 bytes: `Warcraft III recorded game\x1A\0`, its
//!   size (0x44), the file's size, the header's version (1), the data's
//!   size, the number of blocks; the product (`W3XP`, `WAR3`), the game's
//!   version (26 for 1.26) and build (6059), flags (0x8000 a game of
//!   several players), the length in ms, and a CRC32 of the header with
//!   it 0.
//! - **Blocks**: the data in pieces of 8192 bytes (the last one filled
//!   with zeros), each compressed with zlib (no end: a sync flush) after
//!   8 bytes: its compressed size, 8192, a checksum (the CRC32s of those
//!   8 bytes with it 0 and of the compressed bytes, each folded to 16
//!   bits: `crc ^ crc >> 16`).
//! - **The data**: a word (0x110), the host's record, the game's name, a
//!   string (empty), the settings encoded ([`Settings`]), the number of
//!   players, the game's type, a language; the other players' records
//!   (0x16); the game's start (0x19): the slots ([`Slot`]), the random
//!   seed, the selection mode, the start spots; then [`Record`]s to the
//!   end.

pub mod actions;
pub mod text;

use std::io::{Read, Write};

pub use actions::{Action, Value};
use parser_rs::bin::{Reader, Writer};
pub use parser_rs::{BinError, BinResult};

/// What a replay starts with.
pub const MAGIC: &[u8; 28] = b"Warcraft III recorded game\x1A\0";
/// The header's size (version 1).
const HEADER_SIZE: usize = 0x44;
/// A block's data, inflated.
const BLOCK: usize = 8192;

/// A player's record: the host's first (record 0x00), then the others'
/// (0x16).
#[derive(Debug, Clone, PartialEq)]
pub struct Player {
    pub id: u8,
    pub name: String,
    /// What follows the name: one byte (0) in a custom game, 8 in a
    /// ladder game (its runtime and race).
    pub extra: Vec<u8>,
    /// After an other player's record (0); none after the host's.
    pub unknown: u32,
}

/// The game's settings and map: a string in the data, encoded so it
/// holds no zero (each 7 bytes after a mask byte, whose bit `n` is set if
/// byte `n` is as it is, else it's one more).
#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    /// 0 slow, 1 normal, 2 fast.
    pub speed: u8,
    /// 0x01 terrain hidden, 0x02 explored, 0x04 always visible, 0x08
    /// default; 0x10 and 0x20 observers (0x30 full, 0x20 on defeat),
    /// 0x40 teams together.
    pub visibility: u8,
    /// 0x06 teams fixed.
    pub teams: u8,
    /// 0x01 units shared fully, 0x02 random heroes, 0x04 random races,
    /// 0x40 referees.
    pub options: u8,
    pub unknown: u8,
    pub width: u16,
    pub height: u16,
    /// The map's checksum.
    pub checksum: u32,
    /// The map's path, as the game's folder has it.
    pub map: String,
    /// Who made the game (the host).
    pub creator: String,
    /// After an empty string: the map's SHA-1 (20 bytes since 1.23).
    pub hash: Vec<u8>,
}

/// A slot of the game, as the lobby had it at the start.
#[derive(Debug, Clone, PartialEq)]
pub struct Slot {
    /// 0 none.
    pub player: u8,
    /// The map's download, 100; 255 a computer.
    pub download: u8,
    /// 0 open, 1 closed, 2 used.
    pub status: u8,
    /// 1 a computer.
    pub computer: u8,
    /// From 0; 12 the observers.
    pub team: u8,
    pub color: u8,
    /// 0x01 human, 0x02 orc, 0x04 night elf, 0x08 undead, 0x20 random;
    /// 0x40 selectable.
    pub race: u8,
    /// A computer's: 0 easy, 1 normal, 2 insane.
    pub ai: u8,
    /// 50 to 100.
    pub handicap: u8,
}

/// What a player did in a turn: their actions.
#[derive(Debug, Clone, PartialEq)]
pub struct Command {
    pub player: u8,
    pub actions: Vec<Action>,
}

/// A record of the game, after its start.
#[derive(Debug, Clone, PartialEq)]
pub enum Record {
    /// 0x1A, 0x1B, 0x1C: the game's start, three in a row.
    Start { kind: u8, value: u32 },
    /// 0x1F (0x1E an older form): a turn, the time it took (ms) and
    /// each player's actions in it.
    Turn { old: bool, time: u16, commands: Vec<Command> },
    /// 0x20: a player's message (`flags` 0x20; 0x10 one shown at the
    /// start, without `mode`). `mode`: 0 all, 1 allies, 2 observers, 3
    /// and up a player's (3 the first).
    Chat { player: u8, flags: u8, mode: Option<u32>, text: String },
    /// 0x22: the checksum of the game's state after the turn before.
    Checksum(u32),
    /// 0x17: a player left.
    Leave { reason: u32, player: u8, result: u32, unknown: u32 },
    /// 0x23: 10 bytes not known.
    Unknown([u8; 10]),
    /// 0x2F: the game's forced end counting down.
    Countdown { mode: u32, seconds: u32 },
}

/// A whole replay.
#[derive(Debug, Clone, PartialEq)]
pub struct Replay {
    /// `W3XP` The Frozen Throne, `WAR3` Reign of Chaos.
    pub product: parser_rs::bin::Rawcode,
    /// The game's version: 26 for 1.26.
    pub version: u32,
    pub build: u16,
    /// 0x8000 a game of several players.
    pub flags: u16,
    /// The game's length, in ms.
    pub length: u32,
    /// The data's first word (0x110).
    pub unknown: u32,
    /// The host first.
    pub players: Vec<Player>,
    /// The game's name.
    pub game: String,
    /// A string after it (empty).
    pub private: String,
    pub settings: Settings,
    /// The number of players the lobby had room for.
    pub player_count: u32,
    /// The game's type (0x09 a custom game; 0x01 a ladder game).
    pub game_type: u32,
    pub language: u32,
    pub slots: Vec<Slot>,
    pub seed: u32,
    /// The lobby's: 0 teams and races selectable, 1 teams fixed, 3 races
    /// fixed, 4 both fixed, 0xCC a ladder game.
    pub select_mode: u8,
    pub start_spots: u8,
    pub records: Vec<Record>,
}

fn u16_at(b: &[u8], at: usize) -> BinResult<u16> {
    b.get(at..at + 2).map(|s| u16::from_le_bytes([s[0], s[1]])).ok_or_else(|| BinError::new(at, "the file ends inside its header"))
}

fn u32_at(b: &[u8], at: usize) -> BinResult<u32> {
    b.get(at..at + 4).map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]])).ok_or_else(|| BinError::new(at, "the file ends inside its header"))
}

/// The CRC32 (zlib's).
fn crc32(bytes: &[u8]) -> u32 {
    let mut c = flate2::Crc::new();
    c.update(bytes);
    c.sum()
}

fn fold(crc: u32) -> u32 {
    (crc ^ crc >> 16) & 0xFFFF
}

/// A block's checksum, from its 8 bytes before (the checksum's 0) and
/// its compressed bytes.
fn block_checksum(head: &[u8; 8], compressed: &[u8]) -> u32 {
    fold(crc32(head)) | fold(crc32(compressed)) << 16
}

/// The header's fields this crate keeps, and the data inflated (its size
/// as the header says: without the last block's zeros).
struct File {
    product: parser_rs::bin::Rawcode,
    version: u32,
    build: u16,
    flags: u16,
    length: u32,
    data: Vec<u8>,
}

fn read_file(file: &[u8]) -> BinResult<File> {
    if !file.starts_with(MAGIC) {
        return Err(BinError::new(0, "not a replay: it doesn't start with \"Warcraft III recorded game\""));
    }
    let header = u32_at(file, 28)? as usize;
    let header_version = u32_at(file, 36)?;
    if header_version != 1 || header != HEADER_SIZE {
        return Err(BinError::new(36, format!("header version {header_version}, {header} bytes: only the classic game's (1, 68 bytes) is read")));
    }
    let size = u32_at(file, 40)? as usize;
    let blocks = u32_at(file, 44)?;
    let mut data = Vec::new();
    let mut at = header;
    for i in 0..blocks {
        let compressed = u16_at(file, at)? as usize;
        let block = file.get(at + 8..at + 8 + compressed).ok_or_else(|| BinError::new(at, format!("block {i} runs past the file's end")))?;
        // The game's blocks don't end their stream (a sync flush): take
        // what it gives.
        let mut z = flate2::read::ZlibDecoder::new(block);
        let mut d = Vec::new();
        if let Err(e) = z.read_to_end(&mut d)
            && d.is_empty()
        {
            return Err(BinError::new(at, format!("block {i}: {e}")));
        }
        data.extend(d);
        at += 8 + compressed;
    }
    if data.len() < size {
        return Err(BinError::new(40, format!("the blocks hold {} bytes, the header says {size}", data.len())));
    }
    data.truncate(size);
    Ok(File {
        product: parser_rs::bin::Rawcode::from_int(u32_at(file, 48)?),
        version: u32_at(file, 52)?,
        build: u16_at(file, 56)?,
        flags: u16_at(file, 58)?,
        length: u32_at(file, 60)?,
        data,
    })
}

/// The data of a replay file: what its blocks hold, inflated, without the
/// last block's zeros.
pub fn data(file: &[u8]) -> BinResult<Vec<u8>> {
    read_file(file).map(|f| f.data)
}

fn write_file(f: &File) -> Vec<u8> {
    let mut padded = f.data.clone();
    padded.resize(f.data.len().div_ceil(BLOCK).max(1) * BLOCK, 0);
    let mut blocks = Vec::new();
    for chunk in padded.chunks(BLOCK) {
        let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::new(1));
        z.write_all(chunk).expect("writing to memory");
        z.flush().expect("writing to memory");
        let compressed = z.get_ref().clone();
        let mut head = [0u8; 8];
        head[0..2].copy_from_slice(&(compressed.len() as u16).to_le_bytes());
        head[2..4].copy_from_slice(&(BLOCK as u16).to_le_bytes());
        let sum = block_checksum(&head, &compressed);
        head[4..8].copy_from_slice(&sum.to_le_bytes());
        blocks.push((head, compressed));
    }
    let total = HEADER_SIZE + blocks.iter().map(|(_, c)| 8 + c.len()).sum::<usize>();
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(MAGIC);
    for v in [HEADER_SIZE as u32, total as u32, 1, f.data.len() as u32, blocks.len() as u32, f.product.to_int(), f.version] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out.extend_from_slice(&f.build.to_le_bytes());
    out.extend_from_slice(&f.flags.to_le_bytes());
    out.extend_from_slice(&f.length.to_le_bytes());
    out.extend_from_slice(&[0; 4]);
    let crc = crc32(&out);
    out[HEADER_SIZE - 4..].copy_from_slice(&crc.to_le_bytes());
    for (head, compressed) in blocks {
        out.extend_from_slice(&head);
        out.extend(compressed);
    }
    out
}

/// The settings' string decoded: each 8 bytes a mask, then 7 bytes, each
/// as it is if the mask's bit for it is set, else one less.
fn decode(encoded: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    for group in encoded.chunks(8) {
        let mask = group[0];
        for (i, &b) in group.iter().enumerate().skip(1) {
            out.push(if mask & 1 << i != 0 { b } else { b.wrapping_sub(1) });
        }
    }
    out
}

/// [`decode`]'s other way: an even byte is written one more, so none is
/// zero.
fn encode(decoded: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    for group in decoded.chunks(7) {
        let mut mask = 1u8;
        let at = out.len();
        out.push(0);
        for (i, &b) in group.iter().enumerate() {
            if b % 2 == 1 {
                mask |= 1 << (i + 1);
                out.push(b);
            } else {
                out.push(b.wrapping_add(1));
            }
        }
        out[at] = mask;
    }
    out
}

impl Settings {
    fn read(decoded: &[u8], at: usize) -> BinResult<Settings> {
        let mut r = Reader::new(decoded);
        let mut s = Settings {
            speed: r.u8()?,
            visibility: r.u8()?,
            teams: r.u8()?,
            options: r.u8()?,
            unknown: r.u8()?,
            width: r.u16()?,
            height: r.u16()?,
            checksum: r.u32()?,
            map: r.cstr()?,
            creator: r.cstr()?,
            hash: Vec::new(),
        };
        if !r.cstr()?.is_empty() {
            return Err(BinError::new(at, "the settings' string after the creator isn't empty"));
        }
        s.hash = r.rest().to_vec();
        Ok(s)
    }

    fn write(&self) -> BinResult<Vec<u8>> {
        let mut w = Writer::new();
        for b in [self.speed, self.visibility, self.teams, self.options, self.unknown] {
            w.u8(b);
        }
        w.u16(self.width);
        w.u16(self.height);
        w.u32(self.checksum);
        w.cstr(&self.map)?;
        w.cstr(&self.creator)?;
        w.u8(0);
        w.bytes(&self.hash);
        Ok(encode(&w.into_bytes()))
    }
}

fn read_player(r: &mut Reader) -> BinResult<Player> {
    let id = r.u8()?;
    let name = r.cstr()?;
    let n = r.u8()? as usize;
    let extra = r.bytes(n)?.to_vec();
    Ok(Player { id, name, extra, unknown: 0 })
}

fn write_player(w: &mut Writer, p: &Player) -> BinResult<()> {
    w.u8(p.id);
    w.cstr(&p.name)?;
    let n = u8::try_from(p.extra.len()).map_err(|_| BinError::new(w.len(), format!("player {}: {} bytes after the name (255 at most)", p.id, p.extra.len())))?;
    w.u8(n);
    w.bytes(&p.extra);
    Ok(())
}

fn read_record(r: &mut Reader) -> BinResult<Record> {
    let at = r.pos();
    let kind = r.u8()?;
    Ok(match kind {
        0x1A..=0x1C => Record::Start { kind, value: r.u32()? },
        0x1E | 0x1F => {
            let n = r.u16()? as usize;
            if n < 2 {
                return Err(BinError::new(at, format!("a turn of {n} bytes (2 at least: its time)")));
            }
            let body = r.bytes(n)?;
            let mut t = Reader::new(body);
            let time = t.u16()?;
            let mut commands = Vec::new();
            while !t.is_empty() {
                let player = t.u8()?;
                let n = t.u16()? as usize;
                let actions = actions::read(t.bytes(n)?);
                commands.push(Command { player, actions });
            }
            Record::Turn { old: kind == 0x1E, time, commands }
        }
        0x20 => {
            let player = r.u8()?;
            let n = r.u16()? as usize;
            let body = r.bytes(n)?;
            let mut c = Reader::new(body);
            let flags = c.u8()?;
            let mode = if flags == 0x10 { None } else { Some(c.u32()?) };
            let text = c.cstr()?;
            c.finish().map_err(|e| BinError::new(at, format!("a message: {}", e.message)))?;
            Record::Chat { player, flags, mode, text }
        }
        0x22 => {
            let n = r.u8()?;
            if n != 4 {
                return Err(BinError::new(at, format!("a checksum of {n} bytes (4 in the classic game)")));
            }
            Record::Checksum(r.u32()?)
        }
        0x17 => Record::Leave { reason: r.u32()?, player: r.u8()?, result: r.u32()?, unknown: r.u32()? },
        0x23 => Record::Unknown(r.array()?),
        0x2F => Record::Countdown { mode: r.u32()?, seconds: r.u32()? },
        _ => return Err(BinError::new(at, format!("a record of kind {kind:#04x}, not known"))),
    })
}

fn write_record(w: &mut Writer, rec: &Record) -> BinResult<()> {
    let too_long = |w: &Writer, what: &str, n: usize| BinError::new(w.len(), format!("{what} of {n} bytes (65535 at most)"));
    match rec {
        Record::Start { kind, value } => {
            w.u8(*kind);
            w.u32(*value);
        }
        Record::Turn { old, time, commands } => {
            let mut t = Writer::new();
            t.u16(*time);
            for c in commands {
                let a = actions::write(&c.actions)?;
                t.u8(c.player);
                t.u16(u16::try_from(a.len()).map_err(|_| too_long(w, "a player's actions", a.len()))?);
                t.bytes(&a);
            }
            let t = t.into_bytes();
            w.u8(if *old { 0x1E } else { 0x1F });
            w.u16(u16::try_from(t.len()).map_err(|_| too_long(w, "a turn", t.len()))?);
            w.bytes(&t);
        }
        Record::Chat { player, flags, mode, text } => {
            let mut c = Writer::new();
            c.u8(*flags);
            match (flags, mode) {
                (0x10, None) => {}
                (0x10, Some(_)) => return Err(BinError::new(w.len(), "a message of flags 0x10 has no mode")),
                (_, Some(m)) => c.u32(*m),
                (_, None) => return Err(BinError::new(w.len(), format!("a message of flags {flags:#04x} has a mode"))),
            }
            c.cstr(text)?;
            let c = c.into_bytes();
            w.u8(0x20);
            w.u8(*player);
            w.u16(u16::try_from(c.len()).map_err(|_| too_long(w, "a message", c.len()))?);
            w.bytes(&c);
        }
        Record::Checksum(sum) => {
            w.u8(0x22);
            w.u8(4);
            w.u32(*sum);
        }
        Record::Leave { reason, player, result, unknown } => {
            w.u8(0x17);
            w.u32(*reason);
            w.u8(*player);
            w.u32(*result);
            w.u32(*unknown);
        }
        Record::Unknown(b) => {
            w.u8(0x23);
            w.bytes(b);
        }
        Record::Countdown { mode, seconds } => {
            w.u8(0x2F);
            w.u32(*mode);
            w.u32(*seconds);
        }
    }
    Ok(())
}

/// Reads a replay.
pub fn parse(file: &[u8]) -> BinResult<Replay> {
    let f = read_file(file)?;
    let d = &f.data;
    let mut r = Reader::new(d);
    let unknown = r.u32()?;
    if r.u8()? != 0 {
        return Err(BinError::new(4, "the host's record (0x00) isn't first"));
    }
    let mut players = vec![read_player(&mut r)?];
    let game = r.cstr()?;
    let private = r.cstr()?;
    let at = r.pos();
    let encoded = {
        let rest = &d[at..];
        let n = rest.iter().position(|&b| b == 0).ok_or_else(|| BinError::new(at, "the settings' string runs to the end"))?;
        r.bytes(n + 1)?;
        &rest[..n]
    };
    let settings = Settings::read(&decode(encoded), at)?;
    let player_count = r.u32()?;
    let game_type = r.u32()?;
    let language = r.u32()?;
    while d.get(r.pos()) == Some(&0x16) {
        r.u8()?;
        let mut p = read_player(&mut r)?;
        p.unknown = r.u32()?;
        players.push(p);
    }
    let at = r.pos();
    if r.u8()? != 0x19 {
        return Err(BinError::new(at, "the game's start (0x19) isn't after the players"));
    }
    let n = r.u16()? as usize;
    let count = r.u8()? as usize;
    if n != 1 + count * 9 + 6 {
        return Err(BinError::new(at, format!("the game's start of {n} bytes for {count} slots ({} expected)", 1 + count * 9 + 6)));
    }
    let mut slots = Vec::new();
    for _ in 0..count {
        let [player, download, status, computer, team, color, race, ai, handicap] = r.array()?;
        slots.push(Slot { player, download, status, computer, team, color, race, ai, handicap });
    }
    let seed = r.u32()?;
    let select_mode = r.u8()?;
    let start_spots = r.u8()?;
    let mut records = Vec::new();
    while !r.is_empty() {
        records.push(read_record(&mut r)?);
    }
    Ok(Replay {
        product: f.product,
        version: f.version,
        build: f.build,
        flags: f.flags,
        length: f.length,
        unknown,
        players,
        game,
        private,
        settings,
        player_count,
        game_type,
        language,
        slots,
        seed,
        select_mode,
        start_spots,
        records,
    })
}

impl Replay {
    /// The replay's data (what [`data`] reads back).
    pub fn data(&self) -> BinResult<Vec<u8>> {
        let Some((host, others)) = self.players.split_first() else {
            return Err(BinError::new(0, "a replay has its host's record"));
        };
        let mut w = Writer::new();
        w.u32(self.unknown);
        w.u8(0);
        write_player(&mut w, host)?;
        w.cstr(&self.game)?;
        w.cstr(&self.private)?;
        w.bytes(&self.settings.write()?);
        w.u8(0);
        w.u32(self.player_count);
        w.u32(self.game_type);
        w.u32(self.language);
        for p in others {
            w.u8(0x16);
            write_player(&mut w, p)?;
            w.u32(p.unknown);
        }
        w.u8(0x19);
        let count = u8::try_from(self.slots.len()).map_err(|_| BinError::new(w.len(), format!("{} slots (255 at most)", self.slots.len())))?;
        w.u16(1 + count as u16 * 9 + 6);
        w.u8(count);
        for s in &self.slots {
            w.bytes(&[s.player, s.download, s.status, s.computer, s.team, s.color, s.race, s.ai, s.handicap]);
        }
        w.u32(self.seed);
        w.u8(self.select_mode);
        w.u8(self.start_spots);
        for rec in &self.records {
            write_record(&mut w, rec)?;
        }
        Ok(w.into_bytes())
    }

    /// The file's bytes.
    pub fn to_bytes(&self) -> BinResult<Vec<u8>> {
        let data = self.data()?;
        Ok(write_file(&File { product: self.product, version: self.version, build: self.build, flags: self.flags, length: self.length, data }))
    }

}

#[cfg(test)]
#[path = "lib.test.rs"]
mod tests;
