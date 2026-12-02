# w3g-rs

Reader and writer for Warcraft III replays (`.w3g`) of the classic game
(header version 1: Reign of Chaos and The Frozen Throne up to 1.31): who
played, the game's settings and map, and what happened turn by turn, each
player's actions, chat, leaving, and after each turn the checksum of the
game's state its recorder computed. A library, a small CLI and a text form;
the [wc3-rs](../wc3-rs) editor opens `.w3g` files as that text, and
[wc3-run](../wc3-run) reads replays with it (its desync check).

Reading and writing are exact on a replay's data (what its blocks hold once
inflated), and so is the text form: on every replay at hand (1.26a, eight
recorded on Windows, one by the game under Wine; 16,000 turns). The blocks
are compressed again, so the file's own bytes may differ; the header's CRC
and each block's checksum are computed as the game's are (both checked on
those replays). Written back, from the text form, and edited there (the
game's name, a message added), they play in the game turn by turn as the
originals did (wc3-run's desync check: every turn's checksum the same), the
message shown.

## Format

The community's description (w3g_format.txt; the actions w3g_actions.txt,
w3gjs), checked on the replays.

**The header**, 68 bytes:

| type | field |
|---|---|
| char × 28 | `Warcraft III recorded game\x1A\0` |
| u32 | the header's size: 0x44 |
| u32 | the file's size |
| u32 | the header's version: 1 |
| u32 | the data's size (without the last block's zeros) |
| u32 | the number of blocks |
| char × 4 | the product, reversed: `PX3W` The Frozen Throne, `3RAW` Reign of Chaos |
| u32 | the game's version: 26 for 1.26 |
| u16 | its build: 6059 for 1.26a |
| u16 | flags: 0x8000 a game of several players |
| u32 | the game's length, in ms |
| u32 | CRC32 of the header with this 0 |

**Blocks**: the data in pieces of 8192 bytes, the last filled with zeros,
each compressed with zlib (the game: its fastest level, no end, a sync
flush), after 8 bytes: u16 its compressed size, u16 8192, u32 a checksum:
the CRC32 of these 8 bytes with it 0 and the CRC32 of the compressed bytes,
each folded to 16 bits (`crc ^ crc >> 16`), the first the low half.

**The data**: u32 0x110; the host's record (0x00, its id, name, a byte
count and that many bytes: 1 in a custom game, 8 in a ladder game); the
game's name; an empty string; the settings encoded (below); u32 the players
the lobby had room for, the game's type (9 a custom game), a language; the
other players' records (0x16, as the host's, then u32 0); the game's start
(0x19, u16 its size, u8 the slots, 9 bytes each: player, download, status,
computer, team, color, race, AI, handicap; u32 the random seed, u8 the
selection mode, u8 the start spots); then records to the end:

| record | after it |
|---|---|
| 0x1A, 0x1B, 0x1C | u32 1: the start |
| 0x1F (0x1E older) | u16 size, u16 the turn's time (ms), then each player's actions: u8 player, u16 size, the actions |
| 0x20 | u8 player, u16 size, u8 flags (0x20; 0x10 a message at the start), u32 mode (not with 0x10: 0 all, 1 allies, 2 observers, 3 + n player n), the text |
| 0x22 | u8 4, u32 the checksum of the game's state after the turn before |
| 0x17 | u32 reason, u8 player, u32 result, u32 unknown: a player left |
| 0x23 | 10 bytes not known |
| 0x2F | u32 mode, u32 seconds: the game's forced end counting down |

**The settings** are a string holding no zero: each 7 bytes after a mask
byte whose bit `n` is set when byte `n` is as it is, else it's one more (an
even byte is written one more). Decoded: u8 speed, visibility (0x01 terrain
hidden, 0x02 explored, 0x04 always visible, 0x08 default, 0x30 observers,
0x40 teams together), teams (0x06 fixed), options (0x01 units shared, 0x02
random heroes, 0x04 random races, 0x40 referees), a byte; u16 the map's
width and height, u32 its checksum, its path, the creator, an empty string,
the map's SHA-1.

**Actions** (`actions::KINDS`, since 1.13): a byte for the kind, then its
fields. Orders (0x10 to 0x15) are flags, the order (an id, `hpea`, or a
number, `0x000D0003`), two unknown words, then points and objects (two
words each); selections (0x16, 0x17) a mode or group, then a u16 count of
objects; the game cache's syncs (0x6B to 0x73) a file, a mission and a key,
then the value (0x6E a unit: items, hero's stats, abilities). The pause
(0x01) has no fields. An action of a kind not known, or whose fields don't
fit, is kept as its bytes with everything after it in the player's actions:
where the next starts can't be known.

## Text

```ini
[w3g]
product=W3XP
version=26
build=6059
flags=0x0000
length=91500
unknown=0x00000110
game="Local Game"
...

[settings]
speed=2
...
map="Maps\Melee\(2)BootyBay.w3m"
creator="WorldEdit"
hash=76e33a25fc805c437638539341d072accb3f7720

[player]
id=1
name="WorldEdit"
extra=00

[slot]
player=1
...

[game]
start=0x1A,1
turn=100
checksum=0x7AD79547
turn=0
player=1
select=1,1,0x000030E7,0x000030E7
pre_subselect=
select_subgroup=hpea,0x000030E7,0x000030E7
order_target=0x0000,0x000D0003,0xFFFFFFFF,0xFFFFFFFF,-7837.715,2121.9385,0xFFFFFFFF,0xFFFFFFFF
chat=1,0x20,0,"gg"
```

`[w3g]` the header and the game, `[settings]` its settings and map, a
`[player]` per record (the host's first; the others have `unknown`), a
`[slot]` per slot, then `[game]`: the records, a line each, in order.
`turn=<ms>` (`,old` for 0x1E) starts a turn; in it `player=<id>` starts a
player's actions, then an action a line: its kind's name, then its fields
(a list its count, then its items' fields), `raw=` the bytes of actions not
known. Then `checksum=`, `chat=<player>,<flags>,<mode>,"<text>"` (no mode
with the flags 0x10), `leave=<reason>,<player>,<result>,<unknown>`,
`start=<kind>,<value>`, `unknown=<10 bytes>`, `countdown=<mode>,<seconds>`.
Bytes are hex, two digits each; strings quoted (`bni_rs::string`); reals the
shortest decimal that reads back as the same `f32` (a NaN its bits). Every
field is there, none left to a default: the text gives back the exact data.
Sizes and counts of bytes aren't in it: they're computed when written.

Strings are UTF-8, as the game keeps them: a Cyrillic name, game name or
message shows in the game as written (1.26a, checked in wc3-run). What the
game loads no replay with is an error of the text: a player's `name` or the
`creator` over 15 bytes, the `game` over 31 ("The replay file could not be
loaded"; a Cyrillic letter is 2 bytes, so a name holds 7). A creator other
than the host's name loads.

A replay's checksums are the game's state as recorded: an edit that changes
what happens (an action) makes the game played back differ from them, which
the game doesn't check while viewing a replay (wc3-run's desync check does).

## CLI

```
w3g-rs <replay.w3g>                     check: read, write back, read its text back
w3g-rs --text <replay.w3g>              its text form
w3g-rs --from-text <text> <replay.w3g>  a replay of a text form
```
