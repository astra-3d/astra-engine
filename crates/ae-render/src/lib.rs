//! The renderer.
//!
//! # Owns
//!
//! The GPU device, the render graph, the scene of meshes that the GPU culls and draws, and the
//! light of the sun and of lamps.
//!
//! # Does not own
//!
//! Windows, which are `ae-platform`'s, and effects such as water or fog, which are gems
//! that add passes to the graph.

mod glow;
mod gpu;
mod graph;
mod lights;
mod picture;
mod scene;
mod schedule;
mod shade;
mod shader;
mod shadow;
mod surface;
mod surroundings;
mod tone;
mod view;

pub use ae_look::{Camera, Elsewhere, Hidden, PointLight, Smooth, SpotLight, Sun};
pub use gpu::{Gpu, GpuError};
pub use graph::{GraphError, Pass, PassContext, RenderGraph, TargetId, TextureDescription};
pub use lights::{LIGHTS_WGSL, LocalLights, NO_LIGHTS_WGSL};
pub use picture::Picture;
pub use scene::{
    Bone, COLOR_FORMAT, COLOR_TEXTURE, CULL_PASS, CastGround, DECAL_PASS, DEPTH_TEXTURE, Detail,
    Extras, Grounds, Hit, Image, ImageError, ImageKind, InstanceId, Instances, KIND_WGSL, Kind,
    KindId, Kinds, LIGHT_WGSL, MAX_KINDS, ManyId, Material, MaterialId, Mesh, MeshError, MeshId,
    MeshInstance, Model, ModelError, OPAQUE_PASS, Picker, Posed, Primitive, REGOLITH_PASS,
    REST_PASS, RegolithStats, Rig, SCENE_WGSL, SEE_THROUGH_PASS, SHADOW_PASS, SURFACE_WGSL, Scene,
    SceneBuffers, SceneGem, SceneStartup, SceneTime, Shows, Skin, TextureId, Unfinished,
    VEILS_WGSL, Veils, Vertex, WaitsForKinds,
};
pub use schedule::{RenderSet, RenderStartup, Screen, configure};
pub use shade::{SHADE_WGSL, ShadeArea, ShadeUniform, SunShade};
pub use shader::Wgsl;
pub use shadow::{SHADOW_WGSL, SunShadow};
pub use surface::{Frame, WindowSurface};
pub use surroundings::{SURROUNDINGS_WGSL, Surroundings};
pub use tone::{Edges, Look, TONE_PASS, Tone};
pub use view::{Rays, View};
pub use wgpu;
