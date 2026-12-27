use criterion::*;
use std::ptr;
use std::time::{Duration, Instant};

use super::memory_random::advise_huge_pages;
use super::{GIB, MIB};

const HUGE_PAGE: usize = 2 * MIB;

// Writes one byte to each page of fresh anonymous memory. Every write faults: the kernel finds a
// free page, zeroes it and maps it. Mapping and unmapping the memory isn't timed.
fn first_touch(page: usize, faults: u64) -> Duration {
    let mut elapsed = Duration::ZERO;
    let mut left = faults as usize;
    while left > 0 {
        let pages = left.min(GIB / page);
        // One huge page more than needed, to start on a 2 MiB boundary.
        let bytes = pages * page + HUGE_PAGE;
        unsafe {
            let map = libc::mmap(
                ptr::null_mut(),
                bytes,
                libc::PROT_READ | libc::PROT_WRITE,
                libc::MAP_PRIVATE | libc::MAP_ANON,
                -1,
                0,
            );
            assert!(map != libc::MAP_FAILED, "mmap failed");
            advise_huge_pages(map, bytes, page == HUGE_PAGE);
            let first = map.cast::<u8>();
            let first = first.add(first.align_offset(HUGE_PAGE));
            let start = Instant::now();
            for i in 0..pages {
                first.add(i * page).write_volatile(1);
            }
            elapsed += start.elapsed();
            libc::munmap(map, bytes);
        }
        left -= pages;
    }
    elapsed
}

fn cpu_page_fault_benchmark(c: &mut Criterion) {
    let mut group = c.benchmark_group("cpu_page_fault");
    group.warm_up_time(Duration::from_millis(500));
    group.measurement_time(Duration::from_secs(2));
    group.sample_size(20);
    let mut pages = vec![unsafe { libc::sysconf(libc::_SC_PAGESIZE) } as usize];
    if cfg!(target_os = "linux") {
        pages.push(HUGE_PAGE);
    }
    for page in pages {
        group.throughput(Throughput::Bytes(page as u64));
        group.bench_function(BenchmarkId::new("first touch", page), |b| {
            b.iter_custom(|faults| first_touch(page, faults))
        });
    }
    group.finish();
}

criterion_group!(benches, cpu_page_fault_benchmark);
