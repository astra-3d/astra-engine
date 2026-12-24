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
//! # Network
//!
//! Nothing here is sent. Materials are only looks, and a server does not know them.

mod compile;
mod graph;
mod nodes;

pub use compile::{Compiled, Default, FRAME_WGSL, Parameter, compile};
pub use graph::{End, Graph, Link, Mistake, Node, Value};
pub use nodes::{Holds, Input, NODES, NodeKind, Output, Role, Unlinked, node_kind};
