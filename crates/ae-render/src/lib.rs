//! The renderer.
//!
//! # Owns
//!
//! The GPU device, the render graph, and the scene of meshes that the GPU culls and draws.
//!
//! # Does not own
//!
//! Windows, which are `ae-platform`'s, and effects such as water or fog, which are gems
//! that add passes to the graph.

mod gpu;
mod graph;
mod picture;
mod scene;
mod schedule;
mod shade;
mod shader;
mod surface;
mod tone;
mod view;

pub use gpu::{Gpu, GpuError};
pub use graph::{GraphError, Pass, PassContext, RenderGraph, TargetId, TextureDescription};
pub use picture::Picture;
pub use scene::{
    COLOR_FORMAT, COLOR_TEXTURE, DEPTH_TEXTURE, Hit, Image, ImageError, ImageKind, InstanceId,
    LIGHT_WGSL, Material, MaterialId, Mesh, MeshError, MeshId, MeshInstance, Model, ModelError,
    OPAQUE_PASS, Picker, Primitive, SCENE_WGSL, Scene, SceneBuffers, SceneGem, SceneStartup,
    Smooth, TextureId, Vertex,
};
pub use schedule::{RenderSet, RenderStartup, configure};
pub use shade::{SHADE_WGSL, ShadeArea, ShadeUniform, SunShade};
pub use shader::Wgsl;
pub use surface::{Frame, WindowSurface};
pub use tone::{Edges, Look, TONE_PASS, Tone};
pub use view::{Camera, Rays, Sun, View};
pub use wgpu;
