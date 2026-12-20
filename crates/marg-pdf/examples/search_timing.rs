//! Time searching a PDF the way typing does: one search per added letter
//! of a word, twice (the second time the pages' text is kept). Read-only.
//! `cargo run --release -p marg-pdf --example search_timing -- file.pdf word`

use std::time::{Duration, Instant};

use marg_pdf::{DocThread, Request, Response};

fn main() {
    let mut args = std::env::args_os().skip(1);
    let path = args.next().expect("usage: search_timing <file.pdf> <word>");
    let word = args
        .next()
        .and_then(|w| w.into_string().ok())
        .expect("usage: search_timing <file.pdf> <word>");
    let t = DocThread::spawn(|| ());
    t.send(Request::Open {
        path: path.into(),
        password: None,
    });
    match t.recv_timeout(Duration::from_secs(60)) {
        Some(Response::Opened { result, .. }) => {
            result.expect("open");
        }
        _ => panic!("no open response"),
    }
    let mut id = 0;
    for round in ["first", "again"] {
        let start = Instant::now();
        let mut hits = 0;
        for n in 1..=word.chars().count() {
            id += 1;
            let query: String = word.chars().take(n).collect();
            t.send(Request::Search { id, query, from: 0 });
            hits = 0;
            loop {
                match t.recv_timeout(Duration::from_secs(120)) {
                    Some(Response::Searched { id: i, hits: h, .. }) if i == id => hits += h.len(),
                    Some(Response::SearchDone { id: i, .. }) if i == id => break,
                    Some(_) => {}
                    None => panic!("search timed out"),
                }
            }
        }
        println!(
            "{round}: {} searches (\"{word}\" letter by letter) in {:?}, {hits} hits for the word",
            word.chars().count(),
            start.elapsed()
        );
    }
}
