use criterion::*;
use memchr::memmem;
use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};
use regex::bytes::Regex;
use std::fmt::Write;
use std::hint::black_box;
use std::time::Duration;

use super::{any_selected, GIB, KIB, MIB};

type Search<'a> = (&'a str, &'a dyn Fn(&[u8]) -> bool);

const SIZES: [usize; 5] = [64, KIB, 4 * KIB, 64 * KIB, GIB];

fn log_lines(bytes: usize) -> Vec<u8> {
    const WORDS: [&str; 16] = [
        "the", "of", "to", "request", "server", "query", "index", "cache", "page", "disk", "read",
        "write", "network", "storage", "region", "finished",
    ];
    let mut rng = StdRng::seed_from_u64(0x9e37);
    let mut text = String::with_capacity(bytes + KIB);
    while text.len() < bytes {
        let (minute, second) = (rng.random_range(0..60), rng.random_range(0..60));
        write!(text, "2026-12-27T10:{minute:02}:{second:02}Z INFO").unwrap();
        for _ in 0..rng.random_range(4..12) {
            text.push(' ');
            text.push_str(WORDS[rng.random_range(0..WORDS.len())]);
        }
        let (status, ms) = (rng.random_range(200..505), rng.random_range(1..2000));
        writeln!(text, " status={status} duration_ms={ms}").unwrap();
    }
    text.truncate(bytes);
    text.into_bytes()
}

// Searches for something that isn't in the text, so every call reads all of it.
fn cpu_search_benchmark(c: &mut Criterion) {
    // SIMD compares for two bytes of the needle, 16 or 32 positions at a time.
    let substring = memmem::Finder::new("connection reset");
    // The regex crate searches for "timeout after " the same way, and runs the regex on hits.
    let with_literal = Regex::new(r"timeout after \d+ ms").unwrap();
    // Nothing to search for, so a state machine reads every byte, each lookup waiting for the last.
    let without = Regex::new(r"[a-z]+\d{3}[a-z]").unwrap();
    let searches: [Search; 3] = [
        ("substring", &|text| substring.find(text).is_some()),
        ("regex with a literal", &|text| with_literal.is_match(text)),
        ("regex without a literal", &|text| without.is_match(text)),
    ];

    let ids = SIZES
        .iter()
        .flat_map(|s| searches.iter().map(move |(name, _)| format!("{name}/{s}")));
    if !any_selected("cpu_search", ids) {
        return;
    }
    let text = log_lines(16 * MIB).repeat(GIB / (16 * MIB));

    let mut group = c.benchmark_group("cpu_search");
    group.warm_up_time(Duration::from_millis(500));
    group.measurement_time(Duration::from_secs(1));
    for size in SIZES {
        group.sample_size(if size == GIB { 10 } else { 20 });
        group.throughput(Throughput::Bytes(size as u64));
        for (name, search) in searches {
            group.bench_with_input(BenchmarkId::new(name, size), &text[..size], |b, text| {
                b.iter(|| assert!(!search(black_box(text))))
            });
        }
    }
    group.finish();
}

criterion_group!(benches, cpu_search_benchmark);
