//! The editor of Astra Engine, as a library that each project builds with its own gems.
//!
//! # Owns
//!
//! The editor's window and interface, built with the [Astra](astra) GUI framework.
//!
//! # Does not own
//!
//! Widgets and looks, which are Astra's. If something is hard to express with its public
//! API, fix it in Astra.
//!
//! # Status
//!
//! A window that lists the gems of the project. It proves that a project, its gems and
//! Astra build into one program. Editing arrives in M8; see the roadmap in `PROJECT.md`.

use ae_app::GemInfo;
use astra::app::{AppError, AppOptions, RunReport, WindowOptions};
use astra::style::{TextRole, Theme};
use astra::text::FontSystem;
use astra::ui::Element;
use astra::widgets::{Flex, Label, Panel, PanelKind, Section};
use astra::{FontFamily, Insets, Size};

pub use astra;

/// Bundled, so nothing depends on what is installed.
const FONT: &[u8] = include_bytes!("../assets/fonts/NotoSans-Regular.ttf");

/// Opens the editor for a project with these gems and runs until its window is closed.
///
/// `options` controls the run itself, such as its length in a smoke test. The theme and
/// background are the editor's own. Must be called from the main thread.
///
/// # Errors
///
/// Fails if the window or the GPU cannot be set up, or the GPU fails while running.
pub fn run(gems: Vec<GemInfo>, options: AppOptions) -> Result<RunReport, AppError> {
    let options = AppOptions {
        window: WindowOptions {
            title: "Astra Engine".into(),
            size: Size::new(960.0, 600.0),
            min_size: Some(Size::new(480.0, 320.0)),
            ..options.window
        },
        background: theme().anchors.background,
        theme: theme(),
        ..options
    };
    astra::run_ui(options, fonts, move || root(&gems))
}

/// The editor's look, in the bundled font.
pub fn theme() -> Theme {
    Theme::editor_dark().with_font_family(FontFamily::named("Noto Sans"))
}

/// The editor's fonts.
pub fn fonts() -> FontSystem {
    let mut fonts = FontSystem::without_system_fonts();
    fonts.register_font(FONT.to_vec());
    fonts
}

/// The whole interface, for a project with these gems.
pub fn root(gems: &[GemInfo]) -> Element {
    let rows: Vec<Element> = if gems.is_empty() {
        vec![Element::new(
            Label::new("This project has no gems").role(TextRole::Muted),
        )]
    } else {
        gems.iter()
            .map(|gem| Element::new(Label::new(gem.to_string())))
            .collect()
    };
    Element::new(Panel::new(PanelKind::Base)).child(
        Flex::column()
            .padding(Insets::uniform(16.0))
            .with([Section::new("Gems").with(rows)]),
    )
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use astra::render::{GpuContext, Renderer, wgpu};
    use astra::ui::Ui;

    use super::*;

    const GEM: GemInfo = GemInfo {
        name: "ae-gem-example",
        version: "1.2.3",
    };

    fn editor(gems: &[GemInfo]) -> Ui {
        let mut ui = Ui::with_theme(fonts(), theme(), root(gems));
        ui.set_size(Size::new(960.0, 600.0));
        ui.frame(Duration::ZERO);
        ui
    }

    fn shows(ui: &Ui, text: &str) -> bool {
        ui.access_tree()
            .nodes
            .iter()
            .any(|n| n.label.as_deref() == Some(text) || n.value.as_deref() == Some(text))
    }

    #[test]
    fn lists_the_gems_of_the_project() {
        assert!(shows(&editor(&[GEM]), "ae-gem-example 1.2.3"));
        assert!(shows(&editor(&[]), "This project has no gems"));
    }

    /// Draws with the GPU, which finds mistakes in how Astra and `wgpu` fit together.
    #[test]
    fn draws_offscreen() {
        let gpu = match GpuContext::new_headless() {
            Ok(gpu) => gpu,
            Err(e) => {
                assert!(
                    !std::env::var("AE_REQUIRE_GPU").is_ok_and(|v| !v.is_empty()),
                    "{e}"
                );
                eprintln!("skipping GPU test: {e}");
                return;
            }
        };
        let mut renderer = Renderer::new(&gpu, wgpu::TextureFormat::Rgba8Unorm);
        let mut ui = editor(&[GEM]);
        let (list, _) = ui.frame(Duration::from_millis(500));
        let background = theme().anchors.background;
        let (image, _) = renderer
            .render_to_image(&gpu, list, 960, 600, 1.0, background)
            .expect("the editor renders");
        let (pixels, _) = image.pixels.as_chunks::<4>();
        assert!(
            pixels.iter().any(|pixel| *pixel != pixels[0]),
            "the picture is one flat colour"
        );
    }
}
