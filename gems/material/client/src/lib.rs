//! Materials that are made of nodes.
//!
//! A [`Graph`] is a kind of material: [`compile`] checks it and writes one shader for it. Its
//! [parameters](Parameter) are what the materials of that kind can set for themselves without
//! another shader. [`NODES`] has all kinds of nodes.
//!
//! ```
//! use ae_gem_material_client::{Graph, Value, compile};
//!
//! let mut graph = Graph::default();
//! let glow = graph.add("own-color");
//! graph.set(glow, "name", Value::Text("Glow".into()));
//! let rim = graph.add("rim");
//! let both = graph.add("multiply");
//! let surface = graph.add("surface");
//! graph.link((glow, "out"), (both, "a"));
//! graph.link((rim, "out"), (both, "b"));
//! graph.link((both, "out"), (surface, "light"));
//! let shader = compile(&graph).unwrap();
//! assert_eq!(shader.parameters[0].name, "Glow");
//! ```
//!
//! # In a game
//!
//! [`MaterialGem`] reads the files of a project. A file has a graph, or it is a [`Look`]: the name
//! of another file, and values for its parameters. An entity gets one with [`Wears`], and
//! [`Painted`] lets scripts choose others and change values. Things with the same file have the
//! same material, so they are drawn together. A thing whose values a script changes gets one for
//! itself, without another shader.
//!
//! Every eighth picture, one of the files in use is looked at, and read again if it has changed.
//! `cargo bench -p ae-gem-material-client` measures what thousands of changes cost.
//!
//! # Network
//!
//! Nothing here is sent. Materials are only looks, and a server does not know them.

/// The code in the manual has to work.
#[cfg(doctest)]
#[doc = include_str!("../../../../docs/manual/materials.md")]
mod manual {}

mod code;
mod compile;
mod files;
mod flat;
mod glow;
mod graph;
mod library;
mod nodes;
mod paint;
mod part;

pub use compile::{Compiled, Layer, Parameter, Preset, REACH, compile};
pub use files::{Contents, Look, Materials};
pub use glow::{GLOW, Glow};
pub use graph::{End, Graph, Group, Link, Mistake, Node, Note, Value};
pub use library::{Form, Library, Port, Quality};
pub use nodes::{Corner, Holds, Input, NODES, NodeKind, Output, Role, Unlinked, node_kind};
pub use paint::{Brush, PAINT, Paint, PaintFile, Paints, paint};
pub use part::{MATERIAL, OwnValues, Painted, Wears};

use astra_engine_client::prelude::*;
use astra_engine_client::render::RenderSet;

/// Gives things in scenes the materials of files, with the part "Material" ([`Wears`]).
#[derive(Clone, Copy, Debug, Default)]
pub struct MaterialGem;

impl Gem for MaterialGem {
    fn info(&self) -> GemInfo {
        gem_info!()
    }

    fn build(&self, app: &mut App) {
        app.init_resource::<Materials>();
        part::add(app);
        paint::add(app);
        glow::add(app);
        // Without a scene, as on a server, there is nothing to dress.
        let has_scene = resource_exists::<Scene>;
        let systems = (
            files::watch,
            paint::read,
            paint::coat,
            part::wear,
            glow::shine,
        )
            .chain()
            .run_if(has_scene);
        // Before each picture, after all scripts, and also while a scene is only edited.
        app.add_systems(Render, systems.before(RenderSet::Prepare));
    }
}
