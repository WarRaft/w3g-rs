use super::*;

/// A replay of every record and some actions of each kind of field.
pub(crate) fn replay() -> Replay {
    Replay {
        product: parser_rs::bin::Rawcode(*b"W3XP"),
        version: 26,
        build: 6059,
        flags: 0,
        length: 1200,
        unknown: 0x110,
        players: vec![
            Player { id: 1, name: "Host".into(), extra: vec![0], unknown: 0 },
            Player { id: 2, name: "Гость".into(), extra: vec![0], unknown: 0 },
        ],
        game: "Local Game".into(),
        private: String::new(),
        settings: Settings {
            speed: 2,
            visibility: 0x38,
            teams: 0,
            options: 0,
            unknown: 0,
            width: 62,
            height: 62,
            checksum: 0xB1D34113,
            map: "Maps\\Melee\\(2)Harrow.w3m".into(),
            creator: "Host".into(),
            hash: (0..20).collect(),
        },
        player_count: 12,
        game_type: 9,
        language: 0x6F959390,
        slots: vec![
            Slot { player: 1, download: 100, status: 2, computer: 0, team: 0, color: 0, race: 0x41, ai: 1, handicap: 100 },
            Slot { player: 2, download: 100, status: 2, computer: 0, team: 1, color: 1, race: 0x48, ai: 1, handicap: 100 },
        ],
        seed: 0x7EF1DD,
        select_mode: 0,
        start_spots: 2,
        records: vec![
            Record::Start { kind: 0x1A, value: 1 },
            Record::Turn {
                old: false,
                time: 100,
                commands: vec![Command {
                    player: 1,
                    actions: vec![
                        Action::Known { id: 0x16, values: vec![Value::Int(1), Value::List(vec![vec![Value::Int(0x30E7), Value::Int(0x30E7)]])] },
                        Action::Known { id: 0x11, values: vec![Value::Int(4), Value::Int(u32::from_be_bytes(*b"hhou")), Value::Int(!0), Value::Int(!0), Value::Real(-7616.0), Value::Real(f32::from_bits(0x7FC0_0001))] },
                        Action::Known { id: 0x60, values: vec![Value::Int(0), Value::Int(0), Value::Str("-ar".into())] },
                        Action::Raw(vec![0xEE, 1, 2]),
                    ],
                }],
            },
            Record::Checksum(0x9C3B12F0),
            Record::Turn { old: true, time: 97, commands: Vec::new() },
            Record::Chat { player: 2, flags: 0x20, mode: Some(0), text: "gg \"wp\"".into() },
            Record::Chat { player: 1, flags: 0x10, mode: None, text: "start".into() },
            Record::Leave { reason: 0xC, player: 2, result: 9, unknown: 0 },
            Record::Unknown([1, 2, 3, 4, 5, 6, 7, 8, 9, 10]),
            Record::Countdown { mode: 1, seconds: 30 },
        ],
    }
}

#[test]
fn reads_and_writes_back() {
    let r = replay();
    let bytes = r.to_bytes().unwrap();
    assert!(bytes.starts_with(MAGIC));
    assert_eq!(u32::from_le_bytes(bytes[32..36].try_into().unwrap()) as usize, bytes.len());
    let again = parse(&bytes).unwrap();
    // A NaN isn't equal to itself: its bits are kept.
    assert_eq!(format!("{again:?}"), format!("{r:?}"));
    assert_eq!(again.to_bytes().unwrap(), bytes);
}

#[test]
fn header_crc_and_block_checksums() {
    let bytes = replay().to_bytes().unwrap();
    let mut head = bytes[..HEADER_SIZE].to_vec();
    let crc = u32::from_le_bytes(head[HEADER_SIZE - 4..].try_into().unwrap());
    head[HEADER_SIZE - 4..].fill(0);
    assert_eq!(crc32(&head), crc);
    let size = u16::from_le_bytes([bytes[HEADER_SIZE], bytes[HEADER_SIZE + 1]]) as usize;
    let mut block = [0u8; 8];
    block.copy_from_slice(&bytes[HEADER_SIZE..HEADER_SIZE + 8]);
    let sum = u32::from_le_bytes(block[4..].try_into().unwrap());
    block[4..].fill(0);
    assert_eq!(block_checksum(&block, &bytes[HEADER_SIZE + 8..HEADER_SIZE + 8 + size]), sum);
}

#[test]
fn settings_encoded_without_zeros() {
    let d: Vec<u8> = (0..=255).collect();
    let e = encode(&d);
    assert!(!e.contains(&0));
    assert_eq!(decode(&e), d);
    // The game's: a mask, then 7 bytes, the even ones one more.
    assert_eq!(encode(&[2, 0x38, 0, 0, 0, 0xA0, 0, 0x48]), [0x01, 3, 0x39, 1, 1, 1, 0xA1, 1, 0x01, 0x49]);
}

#[test]
fn actions_not_known_kept_as_bytes() {
    // 0x1A (no fields), then 0x99 (not known) and what follows.
    let a = actions::read(&[0x1A, 0x99, 1, 2]);
    assert_eq!(a, [Action::Known { id: 0x1A, values: vec![] }, Action::Raw(vec![0x99, 1, 2])]);
    // Fields that don't fit: the action's bytes kept.
    assert_eq!(actions::read(&[0x03]), [Action::Raw(vec![0x03])]);
    assert_eq!(actions::write(&a).unwrap(), [0x1A, 0x99, 1, 2]);
    assert!(actions::write(&[Action::Raw(vec![1]), Action::Known { id: 0x1A, values: vec![] }]).is_err());
}

#[test]
fn bad_files() {
    let err = |b: &[u8]| parse(b).unwrap_err().to_string();
    assert!(err(b"PK").contains("not a replay"));
    let mut b = replay().to_bytes().unwrap();
    b[36] = 0;
    assert!(err(&b).contains("header version 0"));
}
