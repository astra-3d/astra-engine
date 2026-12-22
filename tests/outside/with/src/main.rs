//! A server with a gem from the engine's repository and one from outside it.

use ae_gem_diagnostics::DiagnosticsGem;
use astra_engine::prelude::*;
use outside_gem::OutsideGem;

fn main() -> AppExit {
    log::init();
    let every = 2.try_into().expect("2 is not zero");
    App::new()
        .add_gem(OutsideGem)
        .add_gem(DiagnosticsGem { every })
        .run()
}
