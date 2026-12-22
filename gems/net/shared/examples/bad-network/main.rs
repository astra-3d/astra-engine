//! A bad network on one computer, on every system and without special rights.
//!
//! ```sh
//! cargo run --release -p ae-gem-net --example bad-network -- 127.0.0.1:7779 127.0.0.1:7778 100 2
//! ```
//!
//! passes everything that comes to the first address on to a server at the second one. Each
//! packet takes 100 ms, and 2% are lost, in both directions. Clients connect to the first.

mod middle;

use std::net::SocketAddr;
use std::time::Duration;

use tokio::net::UdpSocket;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [from, to, delay, loss] = &arguments[..] else {
        return Err("give an address, the address of the server, milliseconds and percent".into());
    };
    let (from, to): (SocketAddr, SocketAddr) = (from.parse()?, to.parse()?);
    let how = (
        Duration::from_millis(delay.parse()?),
        loss.parse::<f64>()? / 100.0,
    );
    tokio::runtime::Runtime::new()?.block_on(async {
        middle::stand_between(UdpSocket::bind(from).await?, to, how).await;
        Ok(())
    })
}
