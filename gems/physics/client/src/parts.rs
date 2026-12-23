//! The parts of a scene that are bodies and colliders.

use std::collections::HashMap;
use std::sync::{Arc, Weak};

use ae_gem_physics::{Body, Character, Collider, Footing, Locks, Moves, Shape, Triangles, Walk};
use astra_engine_client::prelude::*;
use astra_engine_client::scene::{AddPart, Holds, Meshes, PartKind, Property, SHAPE, Settings};

use crate::outline::outline;

/// The key of the part that lets an object move.
pub const BODY: &str = "body";
/// The key of the part that lets an object walk.
pub const CHARACTER: &str = "character";
/// The key of the part that others cannot pass.
pub const COLLIDER: &str = "collider";

const BODY_PROPERTIES: &[Property] = &[
    Property::new(
        "moves",
        "Moves",
        "Freely, as gravity and others push it, or only as scripts move it, like a lift.",
        Holds::Choice(&[FREELY, "By scripts"]),
    ),
    Property::number(
        "mass",
        "Mass",
        "How heavy it is, with everything inside of it.",
        1.0,
        (0.001, 1e6),
        "kg",
    )
    .only("moves", &[FREELY]),
    Property::number(
        "gravity",
        "Gravity",
        "1 to fall as usual, 0 to float, and less to rise.",
        1.0,
        (-10.0, 10.0),
        "",
    )
    .only("moves", &[FREELY]),
    Property::number(
        "drag",
        "Drag",
        "How quickly it gets slower by itself.",
        0.0,
        (0.0, 100.0),
        "",
    )
    .only("moves", &[FREELY]),
    Property::number(
        "spin_drag",
        "Spin drag",
        "How quickly it stops turning by itself.",
        0.05,
        (0.0, 100.0),
        "",
    )
    .only("moves", &[FREELY]),
    Property::new(
        "upright",
        "Stays upright",
        "It never falls over, like a person.",
        Holds::Switch(false),
    )
    .only("moves", &[FREELY]),
    Property::new(
        "bullet",
        "Very fast",
        "Never passes through other moving things. This costs more.",
        Holds::Switch(false),
    )
    .only("moves", &[FREELY]),
];
const FREELY: &str = "Freely";

const CHARACTER_PROPERTIES: &[Property] = &[
    Property::number(
        "step",
        "Step",
        "The highest step that it walks up without a jump.",
        0.35,
        (0.0, 10.0),
        "m",
    ),
    Property::number(
        "slope",
        "Slope",
        "The steepest ground that it can stand on.",
        50.0,
        (0.0, 89.0),
        "°",
    ),
    Property::number(
        "quickness",
        "Quickness",
        "How quickly it reaches its speed on the ground.",
        50.0,
        (0.0, 1000.0),
        "m/s²",
    ),
    Property::number(
        "air",
        "In the air",
        "How quickly it can change its way while it falls or jumps.",
        12.0,
        (0.0, 1000.0),
        "m/s²",
    ),
    Property::number(
        "gravity",
        "Gravity",
        "1 to fall as usual, and less to jump further.",
        1.0,
        (0.0, 10.0),
        "",
    ),
    Property::number(
        "strength",
        "Strength",
        "How hard it pushes what is in its way.",
        400.0,
        (0.0, 1e6),
        "N",
    ),
    Property::number(
        "grace",
        "Grace",
        "For how long a jump still works after a ledge, or is kept before landing.",
        0.1,
        (0.0, 1.0),
        "s",
    ),
];

const LIKE_SHAPE: &str = "Like the shape";
const COLLIDER_PROPERTIES: &[Property] = &[
    Property::new(
        "form",
        "Form",
        "Like what is seen, or a simpler form.",
        Holds::Choice(&[
            LIKE_SHAPE, "Box", "Ball", "Capsule", "Cylinder", "Cone", "Hull",
        ]),
    ),
    Property::new(
        "size",
        "Size",
        "How large the box is, before the scale of the object.",
        Holds::Vector([1.0; 3]),
    )
    .only("form", &["Box"]),
    Property::number(
        "radius",
        "Radius",
        "From its middle to its side, before the scale of the object.",
        0.5,
        (0.001, 1000.0),
        "m",
    )
    .only("form", &["Ball", "Capsule", "Cylinder", "Cone"]),
    Property::number(
        "height",
        "Height",
        "From its bottom to its top, before the scale of the object.",
        2.0,
        (0.001, 1000.0),
        "m",
    )
    .only("form", &["Capsule", "Cylinder", "Cone"]),
    Property::new(
        "middle",
        "Middle",
        "Where its middle is, seen from the object.",
        Holds::Vector([0.0; 3]),
    ),
    Property::new(
        "trigger",
        "Trigger",
        "Others pass through it, and scripts are told who is in it.",
        Holds::Switch(false),
    ),
    Property::number(
        "friction",
        "Friction",
        "0 is ice, and 1 is rubber.",
        0.5,
        (0.0, 10.0),
        "",
    ),
    Property::number(
        "bounce",
        "Bounce",
        "0 is sand, and 1 never loses speed.",
        0.0,
        (0.0, 1.0),
        "",
    ),
];

/// A collider as the scene describes it. [`fit`] makes the real one, once the shape is there.
#[derive(Component, Clone, Debug)]
pub(crate) struct Described {
    form: &'static str,
    size: Vec3,
    radius: f32,
    height: f32,
    middle: Vec3,
    is_trigger: bool,
    friction: f32,
    bounce: f32,
}

impl Described {
    fn read(set: &Settings<'_>) -> Self {
        Self {
            form: set.choice("form"),
            size: set.vector("size").into(),
            radius: set.number("radius"),
            height: set.number("height"),
            middle: set.vector("middle").into(),
            is_trigger: set.switch("trigger"),
            friction: set.number("friction"),
            bounce: set.number("bounce"),
        }
    }

    fn collider(&self, world: Seen<'_>, entity: Entity) -> Collider {
        let (radius, height) = (self.radius, self.height);
        // Shapes of the engine are 1 m wide.
        let (half, one) = (0.5, 1.0);
        let mut middle = self.middle;
        let mut like = |form| match form {
            "Ball" => Shape::Ball(half),
            "Capsule" => Shape::Capsule {
                radius: half,
                height: 2.0,
            },
            "Cylinder" => Shape::Cylinder {
                radius: half,
                height: one,
            },
            "Cone" => Shape::Cone {
                radius: half,
                height: one,
            },
            "Plane" => {
                // Thick enough for things that fall on it, and still flat above.
                middle.y -= 0.05;
                Shape::Box(Vec3::new(one, 0.1, one))
            }
            _ => Shape::Box(Vec3::ONE),
        };
        let shape = match self.form {
            "Box" => Shape::Box(self.size),
            "Ball" => Shape::Ball(radius),
            "Capsule" => Shape::Capsule { radius, height },
            "Cylinder" => Shape::Cylinder { radius, height },
            "Cone" => Shape::Cone { radius, height },
            form => {
                let own = world.meshes.and_then(|m| m.form(entity));
                let mesh = world.meshes.and_then(|m| m.shape(entity));
                match (own, mesh) {
                    (Some(own), _) if form == LIKE_SHAPE => like(own),
                    (_, Some(mesh)) => {
                        let mesh = world.triangles(mesh);
                        match form {
                            LIKE_SHAPE => Shape::Mesh(mesh),
                            _ => Shape::Hull(Arc::new(mesh.points.clone())),
                        }
                    }
                    // An empty object, such as the zone of a trigger.
                    _ => like("Box"),
                }
            }
        };
        Collider {
            middle,
            is_trigger: self.is_trigger,
            friction: self.friction,
            bounce: self.bounce,
            ..Collider::new(shape)
        }
    }
}

/// What can be seen in a scene.
#[derive(Clone, Copy)]
struct Seen<'a> {
    meshes: Option<&'a Meshes>,
    models: Option<&'a Models>,
}
impl Seen<'_> {
    fn triangles(self, mesh: &Arc<Mesh>) -> Arc<Triangles> {
        let known = self.models.and_then(|m| m.0.get(&key(mesh)));
        let known = known.filter(|(of, _)| of.strong_count() > 0);
        known.map_or_else(|| Arc::new(triangles(mesh)), |(_, t)| Arc::clone(t))
    }
}

/// The triangles of models, so that equal ones are prepared once.
#[derive(Resource, Default)]
pub(crate) struct Models(HashMap<usize, (Weak<Mesh>, Arc<Triangles>)>);

fn key(mesh: &Arc<Mesh>) -> usize {
    Arc::as_ptr(mesh) as usize
}

fn triangles(mesh: &Mesh) -> Triangles {
    let corners = mesh
        .primitives
        .iter()
        .flat_map(|p| p.indices.as_chunks::<3>().0);
    Triangles {
        points: mesh.vertices.iter().map(|v| v.position.into()).collect(),
        corners: corners.copied().collect(),
    }
}

/// The collider that an entity of a scene has, also in an editor, where nothing is simulated.
/// Nothing if it is made of many points.
pub(crate) fn seen(world: &World, entity: Entity) -> Option<Collider> {
    let described = world.get::<Described>(entity)?;
    let meshes: Option<&Meshes> = world.get_resource();
    let is_simple = || {
        let has = |m: &Meshes| m.form(entity).is_some() || m.shape(entity).is_none();
        meshes.is_none_or(has)
    };
    let is_drawn = match described.form {
        "Hull" => false,
        LIKE_SHAPE => is_simple(),
        _ => true,
    };
    let seen = Seen {
        meshes,
        models: None,
    };
    is_drawn.then(|| described.collider(seen, entity))
}

pub(crate) type News = Or<(Changed<Described>, Changed<MeshInstance>)>;

/// Gives entities the colliders that the scene describes, when it or their shape has changed.
pub(crate) fn fit(
    new: Query<(Entity, &Described), News>,
    meshes: Option<Res<Meshes>>,
    mut models: ResMut<Models>,
    mut commands: Commands,
) {
    for (entity, described) in &new {
        let meshes = meshes.as_deref();
        let is_model = |m: &&Meshes| m.form(entity).is_none();
        if let Some(mesh) = meshes.filter(is_model).and_then(|m| m.shape(entity))
            && matches!(described.form, LIKE_SHAPE | "Hull")
        {
            models.0.retain(|_, (mesh, _)| mesh.strong_count() > 0);
            let make = || (Arc::downgrade(mesh), Arc::new(triangles(mesh)));
            models.0.entry(key(mesh)).or_insert_with(make);
        }
        let seen = Seen {
            meshes,
            models: Some(&models),
        };
        commands
            .entity(entity)
            .insert(described.collider(seen, entity));
    }
}

pub(crate) fn add(app: &mut App) {
    let body = PartKind::new(
        BODY,
        "Body",
        "Lets it fall, roll and be pushed.",
        BODY_PROPERTIES,
        |set| Body {
            moves: match set.choice("moves") {
                FREELY => Moves::Freely,
                _ => Moves::ByRules,
            },
            mass: set.number("mass"),
            gravity: set.number("gravity"),
            drag: set.number("drag"),
            spin_drag: set.number("spin_drag"),
            locks: if set.switch("upright") {
                Locks::UPRIGHT
            } else {
                Locks::default()
            },
            is_bullet: set.switch("bullet"),
        },
    );
    let collider = PartKind::with(
        COLLIDER,
        "Collider",
        "Others cannot pass through it.",
        COLLIDER_PROPERTIES,
        |world, entity, set, _| {
            world.entity_mut(entity).insert(Described::read(set));
        },
        |world, entity| {
            world.entity_mut(entity).remove::<(Described, Collider)>();
        },
    );
    let character = PartKind::with(
        CHARACTER,
        "Character",
        "Walks like a person, over steps and slopes. It needs a script that says where to.",
        CHARACTER_PROPERTIES,
        |world, entity, set, _| {
            world.entity_mut(entity).insert(Character {
                step: set.number("step"),
                slope: set.number("slope"),
                quickness: set.number("quickness"),
                air: set.number("air"),
                gravity: set.number("gravity"),
                strength: set.number("strength"),
                grace: set.number("grace"),
            });
        },
        |world, entity| {
            let mut entity = world.entity_mut(entity);
            // Its body came with it, unless the scene gives it one.
            let is_own = entity.get::<Body>() == Some(&Body::by_rules());
            entity.remove::<(Character, Walk, Footing)>();
            if is_own {
                entity.remove::<Body>();
            }
        },
    );
    app.init_resource::<Models>()
        .add_part(body)
        .add_part(character)
        .add_part(
            collider
                .along_with(&[SHAPE, BODY, CHARACTER])
                .outlined(outline),
        );
}
