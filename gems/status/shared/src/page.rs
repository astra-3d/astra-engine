use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;
use std::io::{Read, Result, Write};
use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use astra_engine::prelude::*;

use crate::TOO_LONG;

/// Upper ends of the groups that ticks are sorted into, in seconds.
const GROUPS: [f64; 10] = [
    0.001, 0.002, 0.004, 0.008, 0.016, 0.033, 0.05, 0.1, 0.25, 1.0,
];

/// Nobody may keep the only thread for longer.
const PATIENCE: Duration = Duration::from_secs(1);

/// More than any request for a page needs.
const MOST_BYTES: usize = 8 * 1024;

/// A small web server with one thread. Clones are the same page, and it closes with the last.
#[derive(Clone, Debug)]
pub struct StatusPage(Arc<Listening>);

#[derive(Debug)]
struct Listening {
    address: SocketAddr,
    shared: Arc<Shared>,
}

#[derive(Debug, Default)]
struct Shared {
    is_closed: AtomicBool,
    board: Mutex<Board>,
}

#[derive(Debug, Default)]
struct Board {
    next: u64,
    kinds: BTreeMap<&'static str, Kind>,
}

/// Counts since the start, and the worlds that exist now.
#[derive(Debug, Default)]
struct Kind {
    groups: [u64; GROUPS.len()],
    ticks: u64,
    total: Duration,
    dropped: u64,
    worlds: HashMap<u64, World>,
}

#[derive(Debug)]
struct World {
    last_tick: Instant,
    players: usize,
}

/// What a world tells after a tick.
pub(crate) struct Seen {
    pub took: Option<Duration>,
    pub dropped: u64,
    pub players: usize,
}

impl StatusPage {
    /// Opens the page. Port 0 takes a free one.
    ///
    /// # Errors
    ///
    /// If the address is taken or not allowed.
    pub fn listen(address: SocketAddr) -> Result<Self> {
        let listener = TcpListener::bind(address)?;
        let address = listener.local_addr()?;
        let shared = Arc::<Shared>::default();
        let page = Self(Arc::new(Listening {
            address,
            shared: shared.clone(),
        }));
        std::thread::Builder::new()
            .name("status page".into())
            .spawn(move || serve(&listener, &shared))?;
        Ok(page)
    }

    /// Where it listens.
    pub fn address(&self) -> SocketAddr {
        self.0.address
    }

    pub(crate) fn enter(&self, kind: &'static str) -> u64 {
        let mut board = self.0.shared.board();
        board.next += 1;
        let number = board.next;
        let world = World {
            last_tick: Instant::now(),
            players: 0,
        };
        let kind = board.kinds.entry(kind).or_default();
        kind.worlds.insert(number, world);
        number
    }

    pub(crate) fn leave(&self, kind: &'static str, number: u64) {
        if let Some(kind) = self.0.shared.board().kinds.get_mut(kind) {
            kind.worlds.remove(&number);
        }
    }

    pub(crate) fn note(&self, kind: &'static str, number: u64, seen: Seen) {
        let now = Instant::now();
        let mut board = self.0.shared.board();
        let Some(kind) = board.kinds.get_mut(kind) else {
            return;
        };
        if let Some(took) = seen.took {
            let seconds = took.as_secs_f64();
            if let Some(group) = GROUPS.iter().position(|end| seconds <= *end) {
                kind.groups[group] += 1;
            }
            kind.ticks += 1;
            kind.total += took;
        }
        kind.dropped += seen.dropped;
        if let Some(world) = kind.worlds.get_mut(&number) {
            world.last_tick = now;
            world.players = seen.players;
        }
    }
}

impl Drop for Listening {
    fn drop(&mut self) {
        self.shared.is_closed.store(true, Ordering::Release);
        // Wakes the thread, which waits for someone to come.
        let mut address = self.address;
        if address.ip().is_unspecified() {
            address.set_ip(match address {
                SocketAddr::V4(_) => Ipv4Addr::LOCALHOST.into(),
                SocketAddr::V6(_) => Ipv6Addr::LOCALHOST.into(),
            });
        }
        let _ = TcpStream::connect_timeout(&address, PATIENCE);
    }
}

impl Shared {
    fn board(&self) -> MutexGuard<'_, Board> {
        // Numbers are still numbers after a panic somewhere else.
        self.board.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Board {
    fn is_healthy(&self, now: Instant) -> bool {
        let mut worlds = self.kinds.values().flat_map(|kind| kind.worlds.values());
        worlds.any(|world| now.saturating_duration_since(world.last_tick) < TOO_LONG)
    }

    fn metrics(&self, now: Instant) -> String {
        let mut text = String::new();
        let mut table = |name: &str, what: &str, help: &str, value: &dyn Fn(&Kind) -> f64| {
            let _ = writeln!(text, "# HELP {name} {help}\n# TYPE {name} {what}");
            for (label, kind) in &self.kinds {
                let _ = writeln!(
                    text,
                    "{name}{{world=\"{}\"}} {}",
                    escape(label),
                    value(kind)
                );
            }
        };
        table("ae_worlds", "gauge", "Worlds that run.", &|kind| {
            kind.worlds.len() as f64
        });
        table("ae_players", "gauge", "Connected players.", &|kind| {
            kind.worlds
                .values()
                .map(|world| world.players)
                .sum::<usize>() as f64
        });
        let help = "Time since the last tick of the world that waits longest.";
        table("ae_last_tick_age_seconds", "gauge", help, &|kind| {
            let ages = kind.worlds.values();
            let ages = ages.map(|world| now.saturating_duration_since(world.last_tick));
            ages.max().unwrap_or_default().as_secs_f64()
        });
        let help = "Ticks skipped because the server was too slow.";
        table("ae_ticks_dropped_total", "counter", help, &|kind| {
            kind.dropped as f64
        });
        let name = "ae_tick_seconds";
        let _ = writeln!(
            text,
            "# HELP {name} Time that ticks took.\n# TYPE {name} histogram"
        );
        for (label, kind) in &self.kinds {
            let label = escape(label);
            let mut sum = 0;
            for (end, count) in GROUPS.iter().zip(kind.groups) {
                sum += count;
                let _ = writeln!(
                    text,
                    "{name}_bucket{{world=\"{label}\",le=\"{end}\"}} {sum}"
                );
            }
            let (ticks, total) = (kind.ticks, kind.total.as_secs_f64());
            let _ = writeln!(
                text,
                "{name}_bucket{{world=\"{label}\",le=\"+Inf\"}} {ticks}\n\
                 {name}_sum{{world=\"{label}\"}} {total}\n\
                 {name}_count{{world=\"{label}\"}} {ticks}"
            );
        }
        text
    }
}

fn escape(label: &str) -> String {
    let label = label.replace('\\', "\\\\").replace('"', "\\\"");
    label.replace('\n', "\\n")
}

fn serve(listener: &TcpListener, shared: &Shared) {
    loop {
        let stream = listener.accept();
        if shared.is_closed.load(Ordering::Acquire) {
            return;
        }
        match stream {
            // Whoever hangs up early misses the answer, and nothing else happens.
            Ok((stream, _)) => drop(answer(stream, shared)),
            Err(error) => {
                log::warn!(%error, "the status page cannot take a connection");
                std::thread::sleep(PATIENCE);
            }
        }
    }
}

fn answer(mut stream: TcpStream, shared: &Shared) -> Result<()> {
    let request = read(&mut stream)?;
    let mut words = request.split(|byte| byte.is_ascii_whitespace());
    let (method, path) = (words.next(), words.next());
    let (status, body) = match (method, path) {
        (Some(b"GET"), Some(b"/health")) => match shared.board().is_healthy(Instant::now()) {
            true => ("200 OK", "ok\n".to_owned()),
            false => (
                "503 Service Unavailable",
                "no world is running\n".to_owned(),
            ),
        },
        (Some(b"GET"), Some(b"/metrics")) => ("200 OK", shared.board().metrics(Instant::now())),
        (Some(b"GET"), Some(_)) => ("404 Not Found", "try /health or /metrics\n".to_owned()),
        _ => ("400 Bad Request", "only GET works here\n".to_owned()),
    };
    stream.set_write_timeout(Some(PATIENCE))?;
    let length = body.len();
    let answer = format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/plain; version=0.0.4; charset=utf-8\r\n\
         Content-Length: {length}\r\nConnection: close\r\n\r\n{body}"
    );
    stream.write_all(answer.as_bytes())
}

/// Reads up to the empty line that ends a request, within limits of time and size.
fn read(stream: &mut TcpStream) -> Result<Vec<u8>> {
    let end = Instant::now() + PATIENCE;
    let mut request = Vec::new();
    let mut bytes = [0; 1024];
    while request.len() < MOST_BYTES && !request.windows(4).any(|four| four == b"\r\n\r\n") {
        let left = end.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(std::io::ErrorKind::TimedOut.into());
        }
        stream.set_read_timeout(Some(left))?;
        match stream.read(&mut bytes)? {
            0 => break,
            size => request.extend_from_slice(&bytes[..size]),
        }
    }
    Ok(request)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::StatusGem;

    fn ask(page: &StatusPage, request: &str) -> String {
        let mut stream = TcpStream::connect(page.address()).unwrap();
        stream.write_all(request.as_bytes()).unwrap();
        let mut answer = String::new();
        stream.read_to_string(&mut answer).unwrap();
        answer
    }

    fn get(page: &StatusPage, path: &str) -> String {
        ask(page, &format!("GET {path} HTTP/1.1\r\nHost: test\r\n\r\n"))
    }

    fn page() -> StatusPage {
        StatusPage::listen(([127, 0, 0, 1], 0).into()).unwrap()
    }

    fn world(page: &StatusPage, kind: &'static str) -> App {
        let mut app = App::new();
        let page = page.clone();
        app.add_gem(StatusGem { page, kind });
        app
    }

    #[test]
    fn worlds_of_a_kind_are_counted_together() {
        let page = page();
        assert!(get(&page, "/health").starts_with("HTTP/1.1 503"));
        let mut town = world(&page, "town");
        let mut rooms = [world(&page, "room"), world(&page, "room")];
        town.run_ticks(4).unwrap();
        for room in &mut rooms {
            room.run_ticks(3).unwrap();
        }
        assert!(get(&page, "/health").starts_with("HTTP/1.1 200"));
        let metrics = get(&page, "/metrics");
        for line in [
            "ae_worlds{world=\"room\"} 2",
            "ae_worlds{world=\"town\"} 1",
            "ae_players{world=\"town\"} 0",
            "ae_tick_seconds_count{world=\"room\"} 4",
            "ae_tick_seconds_bucket{world=\"town\",le=\"+Inf\"} 3",
        ] {
            assert!(metrics.lines().any(|l| l == line), "{line} in {metrics}");
        }

        // What was counted stays when worlds close.
        drop(rooms);
        let metrics = get(&page, "/metrics");
        assert!(metrics.contains("ae_worlds{world=\"room\"} 0\n"));
        assert!(metrics.contains("ae_tick_seconds_count{world=\"room\"} 4\n"));
        drop(town);
        assert!(get(&page, "/health").starts_with("HTTP/1.1 503"));
    }

    #[test]
    fn a_world_that_hangs_is_only_unhealthy_when_it_is_the_last() {
        let mut board = Board::default();
        let start = Instant::now();
        let later = start + TOO_LONG + Duration::from_secs(1);
        let world = |last_tick| World {
            last_tick,
            players: 0,
        };
        let kind = board.kinds.entry("room").or_default();
        kind.worlds.insert(1, world(start));
        assert!(board.is_healthy(start));
        assert!(!board.is_healthy(later));
        board
            .kinds
            .entry("town")
            .or_default()
            .worlds
            .insert(2, world(later));
        assert!(board.is_healthy(later));
        assert!(
            board
                .metrics(later)
                .contains("ae_last_tick_age_seconds{world=\"room\"} 6\n")
        );
    }

    #[test]
    fn nonsense_and_silence_do_not_stop_it() {
        let page = page();
        let _silent = TcpStream::connect(page.address()).unwrap();
        assert!(ask(&page, "\0\u{1}\r\n\r\n").starts_with("HTTP/1.1 400"));
        assert!(get(&page, "/../secret").starts_with("HTTP/1.1 404"));
        // Too long, and cut off. The system may drop the answer, but the next one is there.
        let mut stream = TcpStream::connect(page.address()).unwrap();
        let _ = stream.write_all(&[b'a'; 4 * MOST_BYTES]);
        assert!(get(&page, "/health").starts_with("HTTP/1.1 503"));
    }

    #[test]
    fn it_closes_with_the_last_clone() {
        let page = page();
        let address = page.address();
        let app = world(&page, "town");
        drop(page);
        assert!(TcpStream::connect(address).is_ok());
        drop(app);
        let end = Instant::now() + Duration::from_secs(5);
        while TcpListener::bind(address).is_err() {
            assert!(Instant::now() < end, "it still listens");
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}
