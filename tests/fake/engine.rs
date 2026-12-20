//! A stand-in for `strata --serve`: the line protocol and nothing else. It
//! answers with the last user message, one byte a token, and an answer about
//! pictures ends with the rows' file. Started with `--mmproj` it is the
//! picture reader instead, `strata-vision`: a picture is as many rows as it
//! has bytes after its first eight. Every line it is sent goes to the file
//! `FAKE_LOG` names.

use std::io::{BufRead, Write};

fn main() {
    let mut log = std::fs::File::create(std::env::var_os("FAKE_LOG").expect("FAKE_LOG")).expect("the log opens");
    if std::env::args().any(|arg| arg == "--mmproj") {
        return reader(&mut log);
    }
    println!("INFO engine=fake");
    println!("READY 400 stop hold");
    for line in std::io::stdin().lock().lines() {
        let line = line.expect("a line");
        writeln!(log, "{line}").unwrap();
        let words: Vec<&str> = line.split(' ').collect();
        let (ids, rows) = match words.as_slice() {
            ["QUIT"] => return,
            ["GEN", .., ids] => (*ids, Vec::new()),
            ["GENI", .., file, ids] => (*ids, std::fs::read(file).expect("the rows")),
            _ => {
                println!("ERR expected: GEN <max_new> <id,id,...> or GENI <max_new> <file> <id,id,...>");
                continue;
            }
        };
        let ids: Vec<u32> = ids.split(',').map(|id| id.parse().expect("an id")).collect();
        let answer: Vec<u32> = last_message(&ids).iter().copied().chain(rows.into_iter().map(u32::from)).collect();
        println!("PP {} {} 1 1.0", ids.len(), ids.len());
        for id in &answer {
            println!("T {id}");
        }
        println!("DONE {} {} 1.0 1.0 stop 0 0 0", answer.len(), ids.len());
    }
}

/// `strata-vision`: names in its own folder, a line split at its spaces.
fn reader(log: &mut std::fs::File) {
    writeln!(log, "{}", std::env::args().skip(1).collect::<Vec<_>>().join(" ")).unwrap();
    println!("READY 8 own");
    for line in std::io::stdin().lock().lines() {
        let line = line.expect("a line");
        writeln!(log, "{line}").unwrap();
        match line.split(' ').collect::<Vec<_>>().as_slice() {
            ["QUIT"] => return,
            ["ENC", picture, part] => {
                let picture = std::fs::read(picture).expect("the picture, in the reader's folder");
                if picture.ends_with(b"broken") {
                    println!("ERR cannot read the image picture");
                } else {
                    let rows = picture.len() - 8;
                    std::fs::write(part, format!("{rows},")).expect("the rows");
                    println!("OK {rows} 1 {rows} 1");
                }
            }
            _ => println!("ERR expected: ENC <image> <output>"),
        }
    }
}

/// The ids between the last user's `<|im_start|>user\n` and its `<|im_end|>`.
fn last_message(ids: &[u32]) -> &[u32] {
    const START: u32 = 256;
    const END: u32 = 257;
    let opening: Vec<u32> = [START].into_iter().chain("user\n".bytes().map(u32::from)).collect();
    let Some(at) = ids.windows(opening.len()).rposition(|window| window == opening) else {
        return &[];
    };
    ids[at + opening.len()..].split(|id| *id == END).next().unwrap_or_default()
}
