//! A window cleared by the renderer. Escape closes it.
//!
//! ```sh
//! cargo run -p astra-engine-client --example empty
//! ```

use astra_engine_client::prelude::*;

fn leave(input: Res<Input>, mut exit: ResMut<ExitRequest>) {
    if input.key_just_pressed(KeyCode::Escape) {
        exit.exit(AppExit::Success);
    }
}

fn main() -> AppExit {
    log::init();
    App::new()
        .add_gem(ClientGem::default())
        .add_systems(Update, leave)
        .run()
}
