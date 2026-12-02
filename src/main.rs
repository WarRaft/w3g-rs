//! `w3g-rs`: checks replays, and gives their text form.

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    if let ["--from-text", from, to] = args.as_slice() {
        return from_text(from, to);
    }
    let (text, path) = match args.as_slice() {
        ["--text", p] => (true, *p),
        [p] if !p.starts_with('-') => (false, *p),
        _ => {
            eprintln!("usage: w3g-rs <replay.w3g>          check: read, write back, read its text back");
            eprintln!("       w3g-rs --text <replay.w3g>   its text form");
            eprintln!("       w3g-rs --from-text <text> <replay.w3g>   a replay of a text form");
            return ExitCode::FAILURE;
        }
    };
    let result = std::fs::read(path).map_err(|e| e.to_string()).and_then(|b| w3g_rs::parse(&b).map(|r| (b, r)).map_err(|e| e.to_string()));
    let (bytes, replay) = match result {
        Ok(x) => x,
        Err(e) => {
            eprintln!("{path}: {e}");
            return ExitCode::FAILURE;
        }
    };
    if text {
        print!("{}", w3g_rs::text::to_text(&replay));
        return ExitCode::SUCCESS;
    }
    let written = replay.to_bytes().and_then(|b| w3g_rs::data(&b));
    if written.ok() != w3g_rs::data(&bytes).ok() {
        eprintln!("{path}: its data differs after writing");
        return ExitCode::FAILURE;
    }
    if w3g_rs::text::from_text(&w3g_rs::text::to_text(&replay)).replay.as_ref() != Some(&replay) {
        eprintln!("{path}: differs after its text");
        return ExitCode::FAILURE;
    }
    let turns = replay.records.iter().filter(|r| matches!(r, w3g_rs::Record::Turn { .. })).count();
    println!("{path}: {} {} on {}, {turns} turns", replay.game, replay.length, replay.settings.map);
    ExitCode::SUCCESS
}

fn from_text(from: &str, to: &str) -> ExitCode {
    let text = match std::fs::read_to_string(from) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("{from}: {e}");
            return ExitCode::FAILURE;
        }
    };
    let parsed = w3g_rs::text::from_text(&text);
    let Some(replay) = parsed.replay else {
        for e in parsed.errors {
            eprintln!("{from}:{}:{}: {}", e.line, e.col, e.message);
        }
        return ExitCode::FAILURE;
    };
    match replay.to_bytes().map_err(|e| e.to_string()).and_then(|b| std::fs::write(to, b).map_err(|e| e.to_string())) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{to}: {e}");
            ExitCode::FAILURE
        }
    }
}
