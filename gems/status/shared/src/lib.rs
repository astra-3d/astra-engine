//! A page that says how a server is doing, for the programs that watch over it.
//!
//! - `/health` answers 200 while the server runs, and 503 when none of its worlds has done a
//!   tick for five seconds. Systems that restart a server that hangs ask for this.
//! - `/metrics` has numbers in the text format of Prometheus.
//!
//! ```no_run
//! use ae_gem_status::{StatusGem, StatusPage};
//! use astra_engine::prelude::*;
//!
//! let page = StatusPage::listen(([127, 0, 0, 1], 9100).into()).unwrap();
//! App::new().add_gem(StatusGem { page, kind: "town" }).run();
//! ```
//!
//! With many worlds, each gets the gem with a clone of the same page. Worlds of one kind are
//! counted together, so rooms that come and go do not make the list longer.
//!
//! The page has no password and no encryption. It belongs on an address that only the own
//! computer or a private network can reach. It never says who plays.
//!
//! # Network
//!
//! Nothing here replicates or persists.

mod page;

use std::time::Duration;

use ae_gem_net::ServerLink;
use astra_engine::prelude::*;

use page::Seen;
pub use page::StatusPage;

/// Puts a world on a [`StatusPage`].
#[derive(Clone, Debug)]
pub struct StatusGem {
    /// Where it is shown.
    pub page: StatusPage,
    /// What this world is. All worlds of a kind are counted together.
    pub kind: &'static str,
}

impl Gem for StatusGem {
    fn info(&self) -> GemInfo {
        gem_info!()
    }

    fn build(&self, app: &mut App) {
        app.insert_resource(Entry {
            number: self.page.enter(self.kind),
            page: self.page.clone(),
            kind: self.kind,
            dropped: 0,
        })
        .add_systems(FixedLast, note);
    }
}

/// The world leaves the page together with this, also when it has panicked.
#[derive(Resource)]
struct Entry {
    page: StatusPage,
    kind: &'static str,
    number: u64,
    dropped: u64,
}

impl Drop for Entry {
    fn drop(&mut self) {
        self.page.leave(self.kind, self.number);
    }
}

fn note(
    mut entry: ResMut<Entry>,
    time: Res<TickTime>,
    stats: Res<TickStats>,
    link: Option<Res<ServerLink>>,
) {
    let seen = Seen {
        // The time of a tick is known in the next one.
        took: (time.tick > 1).then_some(stats.last),
        dropped: stats.dropped - entry.dropped,
        players: link.map_or(0, |link| link.clients().count()),
    };
    entry.dropped = stats.dropped;
    entry.page.note(entry.kind, entry.number, seen);
}

/// A server whose worlds have all done nothing for so long is not healthy.
const TOO_LONG: Duration = Duration::from_secs(5);
