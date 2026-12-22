//! An empty window that prints input. Escape closes it.
//!
//! ```sh
//! cargo run -p ae-platform --example window
//! ```

use ae_app::{App, AppExit, ExitRequest, FrameTime, Update};
use ae_ecs::prelude::*;
use ae_platform::{Input, KeyCode, MouseButton, WindowGem};

fn report(input: Res<Input>, time: Res<FrameTime>, mut exit: ResMut<ExitRequest>) {
    if input.button_just_pressed(MouseButton::Left) {
        println!("frame {}: click at {:?}", time.frame, input.pointer());
    }
    if input.key_just_pressed(KeyCode::Escape) {
        exit.exit(AppExit::Success);
    }
}

fn main() -> AppExit {
    ae_core::log::init();
    App::new()
        .add_gem(WindowGem::default())
        .add_systems(Update, report)
        .run()
}
