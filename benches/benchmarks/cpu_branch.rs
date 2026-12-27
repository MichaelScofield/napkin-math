use criterion::*;
use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};
use std::hint::black_box;
use std::time::{Duration, Instant};

use super::MIB;

// One `if` per element of `data`. The two arms update different counters through black_box, or the
// compiler would replace the branch with a conditional move.
#[inline(never)]
fn branches(data: &[bool], iters: u64) -> Duration {
    let (mut taken, mut skipped) = (0u64, 0u64);
    let start = Instant::now();
    for &bit in data.iter().cycle().take(iters as usize) {
        if black_box(bit) {
            taken = black_box(taken + 1);
        } else {
            skipped = black_box(skipped + 3);
        }
    }
    let elapsed = start.elapsed();
    black_box((taken, skipped));
    elapsed
}

fn cpu_branch_benchmark(c: &mut Criterion) {
    let mut rng = StdRng::seed_from_u64(0xb7a9);
    // Too long for a predictor to memorize.
    let random: Vec<bool> = (0..MIB).map(|_| rng.random()).collect();
    let same = vec![true; MIB];

    let mut group = c.benchmark_group("cpu_branch");
    group.warm_up_time(Duration::from_millis(500));
    group.measurement_time(Duration::from_secs(2));
    group.sample_size(20);
    group.bench_function("predictable", |b| {
        b.iter_custom(|iters| branches(&same, iters))
    });
    group.bench_function("random", |b| {
        b.iter_custom(|iters| branches(&random, iters))
    });
    // The CPU guesses half of the random ones wrong, so one miss costs twice the difference.
    group.bench_function("mispredict", |b| {
        b.iter_custom(|iters| 2 * branches(&random, iters).saturating_sub(branches(&same, iters)))
    });
    group.finish();
}

criterion_group!(benches, cpu_branch_benchmark);
