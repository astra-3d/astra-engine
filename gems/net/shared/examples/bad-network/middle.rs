//! Someone in between who delays packets and loses some.

use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use tokio::net::UdpSocket;

struct Dice(AtomicU64);

impl Dice {
    /// Whether something happens that has this chance.
    fn is_hit(&self, chance: f64) -> bool {
        let mut n = self.0.fetch_add(0x9E37_79B9_7F4A_7C15, Ordering::Relaxed);
        n = (n ^ (n >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        n = (n ^ (n >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((n ^ (n >> 31)) >> 11) as f64 / ((1_u64 << 53) as f64) < chance
    }
}

/// Passes a packet on, later or never.
fn pass(
    socket: &Arc<UdpSocket>,
    to: SocketAddr,
    bytes: &[u8],
    (delay, loss): (Duration, f64),
    dice: &Dice,
) {
    if dice.is_hit(loss) {
        return;
    }
    let (socket, bytes) = (socket.clone(), bytes.to_vec());
    tokio::spawn(async move {
        tokio::time::sleep(delay).await;
        let _ = socket.send_to(&bytes, to).await;
    });
}

/// Passes packets between `server` and everyone who sends something to `front`. Each takes
/// this long, and this part of them is lost.
pub async fn stand_between(front: UdpSocket, server: SocketAddr, how: (Duration, f64)) {
    let (front, dice) = (Arc::new(front), Arc::new(Dice(AtomicU64::new(1))));
    let mut lines: HashMap<SocketAddr, Arc<UdpSocket>> = HashMap::new();
    let mut bytes = vec![0; 2_048];
    loop {
        let Ok((size, client)) = front.recv_from(&mut bytes).await else {
            continue;
        };
        if let Entry::Vacant(line) = lines.entry(client) {
            let back = Arc::new(UdpSocket::bind("127.0.0.1:0").await.expect("a free port"));
            line.insert(back.clone());
            let (front, dice) = (front.clone(), dice.clone());
            tokio::spawn(async move {
                let mut bytes = vec![0; 2_048];
                while let Ok((size, _)) = back.recv_from(&mut bytes).await {
                    pass(&front, client, &bytes[..size], how, &dice);
                }
            });
        }
        pass(&lines[&client], server, &bytes[..size], how, &dice);
    }
}
