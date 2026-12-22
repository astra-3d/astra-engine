//! The same server without the engine's gem.

use astra_engine::prelude::*;
use outside_gem::OutsideGem;

fn main() -> AppExit {
    log::init();
    App::new().add_gem(OutsideGem).run()
}
