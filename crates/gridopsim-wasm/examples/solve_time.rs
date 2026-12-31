//! The measurement of `npm run bench`, natively:
//! `cargo run --release -p gridopsim-wasm --features bench --example solve_time`.

use std::time::Instant;

use gridopsim_wasm::Bench;

fn main() {
    for side in [3, 7, 14] {
        let mut bench = Bench::new(side);
        assert!(bench.solve(200));
        let start = Instant::now();
        assert!(bench.solve(2000));
        let each = start.elapsed().as_secs_f64() * 1e6 / 2000.0;
        println!("{:>4} buses: {each:.0} µs per solve", side * side);
    }
}
