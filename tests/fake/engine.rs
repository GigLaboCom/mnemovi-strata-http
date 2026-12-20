//! A stand-in for `strata --serve`: the line protocol and nothing else. It
//! answers with the last user message, one byte a token. Every line it is
//! sent goes to the file `FAKE_LOG` names.

use std::io::{BufRead, Write};

fn main() {
    let mut log = std::fs::File::create(std::env::var_os("FAKE_LOG").expect("FAKE_LOG")).expect("the log opens");
    println!("INFO engine=fake");
    println!("READY 400 stop hold");
    for line in std::io::stdin().lock().lines() {
        let line = line.expect("a line");
        writeln!(log, "{line}").unwrap();
        let words: Vec<&str> = line.split(' ').collect();
        match words.as_slice() {
            ["QUIT"] => return,
            ["GEN", .., ids] => {
                let ids: Vec<u32> = ids.split(',').map(|id| id.parse().expect("an id")).collect();
                let answer = last_message(&ids);
                println!("PP {} {} 1 1.0", ids.len(), ids.len());
                for byte in answer {
                    println!("T {byte}");
                }
                println!("DONE {} {} 1.0 1.0 stop 0 0 0", answer.len(), ids.len());
            }
            _ => println!("ERR expected: GEN <max_new> <id,id,...> or GENI <max_new> <file> <id,id,...>"),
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
