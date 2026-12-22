//! The editor of a project with one gem.
//!
//! ```sh
//! cargo run -p ae-editor --example editor                # add `-- --frames 3` to exit by itself
//! ```

use astra_engine::prelude::*;

struct ExampleGem;

impl Gem for ExampleGem {
    fn info(&self) -> GemInfo {
        GemInfo {
            name: "example",
            version: "0.1.0",
        }
    }

    fn build(&self, _app: &mut App) {}
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let frames = std::env::args()
        .skip_while(|arg| arg != "--frames")
        .nth(1)
        .map(|n| n.parse())
        .transpose()?;
    let mut app = App::new();
    app.add_gem(ExampleGem).build()?;
    let options = ae_editor::astra::app::AppOptions {
        exit_after_frames: frames,
        ..Default::default()
    };
    let report = ae_editor::run(app.gems().to_vec(), options)?;
    println!("{} frames on {}", report.frames, report.adapter);
    Ok(())
}
