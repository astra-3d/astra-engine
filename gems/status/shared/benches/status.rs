//! What the status page costs in each tick.
//!
//! ```sh
//! cargo bench -p ae-gem-status --bench status
//! ```

use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::Instant;

use ae_gem_status::{StatusGem, StatusPage};
use astra_engine::prelude::*;

const TICKS: u32 = 1_000_000;

fn nanos(app: &mut App) -> f64 {
    let start = Instant::now();
    app.run_ticks(TICKS.into()).unwrap();
    start.elapsed().as_nanos() as f64 / f64::from(TICKS)
}

fn main() {
    let page = StatusPage::listen(([127, 0, 0, 1], 0).into()).unwrap();
    let (mut plain, mut shown) = (App::new(), App::new());
    let address = page.address();
    shown.add_gem(StatusGem { page, kind: "town" });
    // In turns, so that both get the same share of what else the computer does.
    for _ in 0..5 {
        let (without, with) = (nanos(&mut plain), nanos(&mut shown));
        println!("an empty tick takes {without:.0} ns, and {with:.0} ns with the page");
    }
    let mut stream = TcpStream::connect(address).unwrap();
    stream.write_all(b"GET /metrics HTTP/1.1\r\n\r\n").unwrap();
    let mut metrics = String::new();
    stream.read_to_string(&mut metrics).unwrap();
    let counted = format!(
        "ae_tick_seconds_count{{world=\"town\"}} {}\n",
        5 * TICKS - 1
    );
    assert!(metrics.contains(&counted), "{metrics}");
}
