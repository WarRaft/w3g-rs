# w3g-rs

Reader, writer and text form of classic replays (`.w3g`, header version 1:
RoC and TFT up to 1.31): players, settings, map, and turn by turn each
player's actions, chat, leaving, and the recorder's state checksum after
each turn. The [wc3-rs](../wc3-rs) editor opens `.w3g` as the text;
[wc3-run](../wc3-run) reads replays with it (its desync check).

## At a glance

- **Code:** `src/lib.rs` (header, blocks, data), `src/actions.rs`
  (`KINDS`), `src/text.rs`, `src/main.rs` (CLI: `w3g-rs file` check;
  `--text`; `--from-text <text> <replay>`).
- **Build / test:** `cargo test`. Exact (data and text) on every replay at
  hand (1.26a: eight from Windows, one from Wine; 16,000 turns).
- **Source:** the community's w3g_format.txt, w3g_actions.txt, w3gjs,
  checked on the replays.

## Rules

- **Exact on the data** (blocks once inflated); blocks are compressed
  again, so file bytes may differ. Header CRC and block checksums are
  computed as the game's (checked). Replays written back, from text, and
  edited there (game name, an added message) play in the game turn by turn
  as the originals (wc3-run's desync check), the message shown.
- **The text has every field**, none defaulted: it gives back the exact
  data. Sizes and byte counts aren't in it; they're computed on write.
- **Strings are UTF-8** as the game keeps them (Cyrillic shows as written,
  1.26a in wc3-run). What the game won't load is an error of the text: a
  player's `name` or `creator` over 15 bytes, `game` over 31 ("The replay
  file could not be loaded"; Cyrillic letters are 2 bytes). A creator other
  than the host's name loads.
- An unknown action, or one whose fields don't fit, is kept as bytes with
  everything after it in that player's actions (where the next starts
  can't be known).
- Editing an action makes playback differ from the recorded checksums; the
  game doesn't check while viewing (wc3-run's desync check does).

## Reference: format

**Header** (68 bytes):

| type | field |
|---|---|
| char × 28 | `Warcraft III recorded game\x1A\0` |
| u32 | header size: 0x44 |
| u32 | file size |
| u32 | header version: 1 |
| u32 | data size (without the last block's zeros) |
| u32 | block count |
| char × 4 | product reversed: `PX3W` TFT, `3RAW` RoC |
| u32 | game version: 26 for 1.26 |
| u16 | build: 6059 for 1.26a |
| u16 | flags: 0x8000 multiplayer |
| u32 | length, ms |
| u32 | CRC32 of the header with this 0 |

**Blocks:** data in 8192-byte pieces, the last zero-filled, each zlib
(the game: fastest level, no end, sync flush), after 8 bytes: u16
compressed size, u16 8192, u32 checksum = CRC32 of these 8 bytes (with it
0) and CRC32 of the compressed bytes, each folded to 16 bits (`crc ^ crc
>> 16`), the first the low half.

**Data:** u32 0x110; host record (0x00, id, name, a byte count and bytes:
1 custom, 8 ladder); game name; empty string; settings encoded; u32 lobby
slots, game type (9 custom), language; other players (0x16 as the host's,
then u32 0); game start (0x19, u16 size, u8 slots, 9 bytes each: player,
download, status, computer, team, color, race, AI, handicap; u32 random
seed, u8 selection mode, u8 start spots); then records:

| record | after it |
|---|---|
| 0x1A, 0x1B, 0x1C | u32 1: the start |
| 0x1F (0x1E older) | u16 size, u16 turn time (ms), per player: u8 player, u16 size, actions |
| 0x20 | u8 player, u16 size, u8 flags (0x20; 0x10 a message at the start), u32 mode (not with 0x10: 0 all, 1 allies, 2 observers, 3 + n player n), text |
| 0x22 | u8 4, u32 state checksum after the turn before |
| 0x17 | u32 reason, u8 player, u32 result, u32 unknown: a player left |
| 0x23 | 10 unknown bytes |
| 0x2F | u32 mode, u32 seconds: forced end countdown |

**Settings:** a string with no zero: each 7 bytes after a mask byte whose
bit `n` is set when byte `n` is as is, else it's one more (an even byte is
written one more). Decoded: u8 speed, visibility (0x01 hidden, 0x02
explored, 0x04 always visible, 0x08 default, 0x30 observers, 0x40 teams
together), teams (0x06 fixed), options (0x01 shared units, 0x02 random
heroes, 0x04 random races, 0x40 referees), a byte; u16 map width, height;
u32 map checksum; path; creator; empty string; map SHA-1.

**Actions** (since 1.13): a kind byte then fields. Orders (0x10–0x15):
flags, order (id `hpea` or number `0x000D0003`), two unknown words, then
points and objects (two words each). Selections (0x16, 0x17): mode or
group, u16 count of objects. Game cache syncs (0x6B–0x73): file, mission,
key, value (0x6E a unit: items, hero stats, abilities). Pause (0x01): no
fields.

## Reference: text

```ini
[w3g]
product=W3XP
version=26
build=6059
length=91500
game="Local Game"

[settings]
map="Maps\Melee\(2)BootyBay.w3m"
hash=76e33a25fc805c437638539341d072accb3f7720

[player]
id=1
name="WorldEdit"
extra=00

[game]
start=0x1A,1
turn=100
checksum=0x7AD79547
turn=0
player=1
select=1,1,0x000030E7,0x000030E7
order_target=0x0000,0x000D0003,0xFFFFFFFF,0xFFFFFFFF,-7837.715,2121.9385,0xFFFFFFFF,0xFFFFFFFF
chat=1,0x20,0,"gg"
```

`[w3g]` header and game; `[settings]`; a `[player]` per record (host
first, the others with `unknown`); a `[slot]` per slot; `[game]` the
records a line each. `turn=<ms>` (`,old` for 0x1E) starts a turn,
`player=<id>` a player's actions, then an action a line (kind name, fields;
a list: its count then items), `raw=` unknown bytes. `checksum=`,
`chat=<player>,<flags>,<mode>,"<text>"` (no mode with 0x10),
`leave=<reason>,<player>,<result>,<unknown>`, `start=<kind>,<value>`,
`unknown=<10 bytes>`, `countdown=<mode>,<seconds>`. Bytes hex; strings
quoted (`bni_rs::string`); reals shortest `f32` decimal (NaN its bits).
