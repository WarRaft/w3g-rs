use super::*;

#[test]
fn text_reads_back() {
    let r = crate::tests::replay();
    let text = to_text(&r);
    assert!(text.starts_with("[w3g]\nproduct=W3XP\n"));
    assert!(text.contains("\n[game]\nstart=0x1A,1\nturn=100\nplayer=1\nselect=1,1,0x000030E7,0x000030E7\norder_point=0x0004,hhou,0xFFFFFFFF,0xFFFFFFFF,-7616,0x7FC00001\n"));
    assert!(text.contains("\nraw=ee0102\nchecksum=0x9C3B12F0\nturn=97,old\nchat=2,0x20,0,\"gg \"\\u{22}\"wp\"\\u{22}\nchat=1,0x10,\"start\"\n"));
    let parsed = from_text(&text);
    assert_eq!(parsed.errors, []);
    assert_eq!(format!("{:?}", parsed.replay.unwrap()), format!("{r:?}"));
}

#[test]
fn errors_point_at_the_line() {
    let text = to_text(&crate::tests::replay());
    let errors = |t: &str| from_text(t).errors.into_iter().map(|e| (e.line, e.message)).collect::<Vec<_>>();
    let line = |needle: &str| text.lines().position(|l| l.starts_with(needle)).unwrap() + 1;
    let e = errors(&text.replace("select=1,1,", "select=1,2,"));
    assert_eq!(e, [(line("select="), "`select` has no `object`".to_string())]);
    let e = errors(&text.replace("speed=2\n", "speed=2\nsped=1\n"));
    assert_eq!(e.len(), 1);
    assert!(e[0].1.starts_with("[settings] has no `sped`"));
    let e = errors(&text.replace("raw=ee0102\n", "raw=ee0102\npause=\n"));
    assert_eq!(e[0].1, "nothing after `raw`: it runs to the end of the player's actions");
    let e = errors(&text.replace("[game]\n", "[game]\nescape=\n"));
    assert_eq!(e[0].1, "`escape` is a player's action: after `player`");
    // What the game loads no replay with: names over 15 bytes, the game's
    // over 31 (UTF-8: a Cyrillic letter is 2).
    let e = errors(&text.replace("name=\"Host\"", "name=\"Игрок Один\""));
    assert_eq!(e, [(line("name=\"Host\""), "19 bytes: the game loads no replay with `name` over 15 (a Cyrillic letter is 2)".to_string())]);
    assert_eq!(errors(&text.replace("name=\"Host\"", "name=\"Игрок\"")), []);
    assert_eq!(errors(&text.replace("game=\"Local Game\"", &format!("game=\"{}\"", "x".repeat(32)))).len(), 1);
    let e = errors(&text.replace("[settings]", "[setting]"));
    assert!(e[0].1.starts_with("the sections are [w3g]"));
}

#[test]
fn hints_say_what_lines_mean() {
    let text = to_text(&crate::tests::replay());
    let doc = bni_rs::parse_text(&text);
    let hints: Vec<(String, String)> = hints(&doc).into_iter().map(|(i, l)| (key(i).to_string(), l)).collect();
    let find = |k: &str| hints.iter().filter(|(key, _)| key == k).map(|(_, l)| l.as_str()).collect::<Vec<_>>();
    assert_eq!(find("length"), ["0:01.200"]);
    assert_eq!(find("turn"), ["0:00.100", "0:00.197"]);
    assert_eq!(find("player"), ["Host"]);
    assert_eq!(find("race"), ["human, selectable", "undead, selectable"]);
    assert_eq!(find("select"), ["mode, units, then object, object_b each"]);
    assert_eq!(find("chat"), ["to all"]);
}
