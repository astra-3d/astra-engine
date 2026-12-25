//! The tasks and facts that every project has.

use std::sync::Arc;

use ae_gem_navigation::{Going, HabitsOne, TravelsOne, Trip};
use ae_gem_physics::Footing;
use astra_engine::math::EulerRot;
use astra_engine::prelude::*;
use astra_engine::scene::{Inside, Value, with_inside};
use astra_engine::script::tell;

use super::brain::Brain;
use super::kinds::{AddMind, Fact, Job, Setting, Takes, TaskKind, Thing};
use crate::squad::{Attack, Squads};
use crate::uses::tell_used;
use crate::{
    Asks, AwareOne, Does, Formation, Places, Relation, Spot, Squad, TacticsOne, UsesThings,
};

const GO: &str = "Go";
const FIGHT: &str = "Fight";
const KNOW: &str = "Values and events";
const THINGS: &str = "Things";

/// How long there may be no way until somebody gives up, in seconds.
const PATIENCE: f32 = 2.5;

const fn speed(usual: f32) -> Setting {
    Setting::number(
        "speed",
        "Speed",
        "How fast it goes.",
        usual,
        (0.0, 1000.0),
        "m/s",
    )
}

const fn enemy(key: &'static str, name: &'static str) -> Setting {
    Setting::target(key, name, "Usually the enemy that matters most.", "enemy")
}

const fn meters(key: &'static str, name: &'static str, about: &'static str, usual: f32) -> Setting {
    Setting::number(key, name, about, usual, (0.0, 10000.0), "m")
}

const fn seconds(
    key: &'static str,
    name: &'static str,
    about: &'static str,
    usual: f32,
) -> Setting {
    Setting::number(key, name, about, usual, (0.0, 100_000.0), "s")
}

const INSIDE: Setting = Setting::new(
    "part",
    "Object inside",
    "The name of an object inside of it, or nothing for itself.",
    Takes::Text(""),
);

fn local(place: Position) -> Vec3 {
    place - Position::default()
}

fn busy(is_there: bool) -> Does {
    if is_there { Does::Done } else { Does::Busy }
}

fn going(me: &One<'_>) -> Does {
    match me.going() {
        Some(Going::There) => Does::Done,
        Some(Going::NoWay) => Does::Failed,
        _ => Does::Busy,
    }
}

fn go_to(me: &mut One<'_>, job: &mut Job<'_>) -> Does {
    let (speed, near) = (job.number("speed"), job.number("near"));
    let trip = match (job.target("to"), job.place("to")) {
        // Whom it does not see it looks for where it saw them last.
        (Thing::Object(who), Some(place)) => match me.known(who) {
            Some(known) if !known.is_seen => Trip::to(known.place, speed),
            Some(_) => Trip::after(who, speed),
            None => {
                let is_near = (place - me.place()).with_y(0.0).length() < near.max(1.0);
                // What does not walk is gone to once, and not hunted.
                let walks = me.get_of::<Footing>(who).is_some();
                if is_near {
                    return Does::Done;
                }
                if walks {
                    Trip::after(who, speed)
                } else {
                    Trip::to(place, speed)
                }
            }
        },
        (_, Some(place)) => Trip::to(place, speed),
        _ => return Does::Failed,
    };
    let trip = Trip {
        near: trip.near.max(near),
        ..trip
    };
    if me.get::<Trip>() != Some(&trip) {
        me.put(trip);
        return Does::Busy;
    }
    let does = going(me);
    let lost = job.memo::<f32>();
    if does != Does::Failed {
        *lost = 0.0;
        return does;
    }
    // It looks again from time to time, and a door may open or the ground be known by then.
    *lost += me.delta();
    if *lost > PATIENCE { does } else { Does::Busy }
}

fn stop(me: &mut One<'_>, _: &mut Job<'_>) {
    me.stop_going();
}

fn route(me: &One<'_>, object: Option<Entity>) -> Vec<Vec3> {
    let inside = object.and_then(|object| me.get_of::<Inside>(object));
    let places = inside.into_iter().flat_map(Inside::iter);
    let places = places.filter_map(|spot| me.place_of(spot)).map(local);
    places.collect()
}

fn patrol(me: &mut One<'_>, job: &mut Job<'_>) -> Does {
    #[derive(Default)]
    struct Route(Vec<Vec3>);
    if job.is_first() {
        let places = route(me, job.object("route"));
        job.memo::<Route>().0 = places;
    }
    let (speed, rest) = (job.number("speed"), job.number("rest"));
    let route = &job.memo::<Route>().0;
    if route.is_empty() {
        return Does::Failed;
    }
    me.patrol(route, speed, rest);
    Does::Busy
}

fn face(me: &mut One<'_>, job: &mut Job<'_>) -> Does {
    let Some(place) = job.place("to") else {
        return busy(!job.is_on("always"));
    };
    let way = (place - me.place()).with_y(0.0);
    if way.length_squared() < 1e-6 {
        return busy(!job.is_on("always"));
    }
    let to = Quat::from_rotation_y((-way.x).atan2(-way.z));
    let far = me.rotation().angle_between(to);
    let step = job.number("turns").to_radians() * me.delta();
    if far > 1e-3 {
        let turned = me.rotation().slerp(to, (step / far).min(1.0));
        me.set_rotation(turned);
    }
    busy(far <= step.max(0.02) && !job.is_on("always"))
}

/// Goes to a free place at something, and uses it for a while.
fn use_thing(me: &mut One<'_>, job: &mut Job<'_>) -> Does {
    let spot = me.seek(job.text("what"), job.number("reach"));
    let (end, speed) = (job.number("seconds"), job.number("speed"));
    let (is_first, delta) = (job.is_first(), me.delta());
    let use_ = job.memo::<Use>();
    use_.waits += delta;
    let Some(spot) = spot else {
        // Somebody took the thing away, or there is none that is free.
        let is_lost = use_.spot.is_some() || use_.waits > PATIENCE;
        return if is_lost { Does::Failed } else { Does::Busy };
    };
    use_.waits = 0.0;
    if is_first || use_.spot.is_none_or(|old| old.thing != spot.thing) {
        *use_ = Use {
            spot: Some(spot),
            ..Use::default()
        };
    }
    if !use_.is_there {
        let trip = Trip {
            near: 0.25,
            ..Trip::to(spot.place, speed)
        };
        if me
            .get::<Trip>()
            .is_none_or(|old| (old.to, old.near) != (trip.to, trip.near))
        {
            me.put(trip);
            return Does::Busy;
        }
        match going(me) {
            Does::Busy => use_.lost = 0.0,
            Does::Failed => {
                use_.lost += delta;
                if use_.lost > PATIENCE {
                    return Does::Failed;
                }
            }
            Does::Done => {
                use_.is_there = true;
                me.stop_going();
                let what: Arc<str> = job.text("what").into();
                job.memo::<Use>().what = Some(Arc::clone(&what));
                me.later(move |me| {
                    tell_used(me, spot, &what, false);
                    moves_with(me, spot, true);
                });
            }
        }
        return Does::Busy;
    }
    let far = me.rotation().angle_between(spot.turn);
    let step = std::f32::consts::TAU * delta;
    let turned = me
        .rotation()
        .slerp(spot.turn, (step / far.max(1e-3)).min(1.0));
    me.set_rotation(turned);
    use_.seconds += delta;
    busy(end > 0.0 && use_.seconds >= end)
}

/// Lets somebody do the movement for a thing, such as to sit, or end it.
#[cfg(feature = "animation")]
fn moves_with(me: &mut Me<'_>, spot: Spot, begins: bool) {
    let usable = me.world().get::<crate::Usable>(spot.thing);
    let movement = usable.map(|usable| Arc::clone(&usable.movement));
    match movement.filter(|movement| !movement.is_empty()) {
        Some(movement) if begins => super::moves::begin(me, &movement),
        Some(movement) => super::moves::end(me, &movement),
        None => {}
    }
}

#[cfg(not(feature = "animation"))]
fn moves_with(_: &mut Me<'_>, _: Spot, _: bool) {}

/// How somebody uses something.
#[derive(Default)]
struct Use {
    what: Option<Arc<str>>,
    spot: Option<Spot>,
    is_there: bool,
    seconds: f32,
    /// How long it has had no place.
    waits: f32,
    /// How long there was no way.
    lost: f32,
}

fn stop_using(me: &mut One<'_>, job: &mut Job<'_>) {
    let own = std::mem::take(job.memo::<Use>());
    me.stop_going();
    me.leave_spot();
    if let Some(spot) = own.spot.filter(|_| own.is_there) {
        me.later(move |me| {
            tell_used(me, spot, &own.what.unwrap_or_default(), true);
            moves_with(me, spot, false);
        });
    }
}

fn find_place(me: &mut One<'_>, job: &mut Job<'_>) -> Does {
    // The middle of somebody, and not their feet.
    let eyes = Vec3::Y * 0.7;
    let mut wanted = Places::up_to(job.number("reach")).by_chance(job.number("luck"));
    if let Some(place) = job.place("near") {
        wanted = wanted.near(place, 2.0);
    }
    if let Some(place) = job.place("away") {
        wanted = wanted.far_from(place, 2.0);
    }
    if let Some(place) = job.place("sees") {
        wanted = wanted.sees(place);
    }
    if let Some(place) = job.place("hides") {
        wanted = wanted.hidden_from(place + eyes);
    }
    if let Some(place) = job.place("around") {
        wanted = wanted.between(place, job.number("least"), job.number("most"));
    }
    // It is much work, and the ground may not be known at first.
    let (seconds, delta) = (job.seconds(), me.delta());
    let tries = (seconds / 0.25) as u32;
    if !job.is_first() && ((seconds - delta) / 0.25) as u32 == tries {
        return Does::Busy;
    }
    match me.best_place(&wanted) {
        Some(place) => {
            job.change("value", Some(place));
            Does::Done
        }
        None if seconds < PATIENCE => Does::Busy,
        None => Does::Failed,
    }
}

fn formation(name: &str) -> Formation {
    match name {
        "Line" => Formation::Line,
        "Column" => Formation::Column,
        "Circle" => Formation::Circle,
        _ => Formation::Wedge,
    }
}

/// Said to the scripts of an object whose behaviour asks them to do something, in every tick
/// until one of them [answers](Self::answer) that it is over.
///
/// ```
/// use ae_gem_ai::Does;
/// use ae_gem_ai::mind::Asked;
/// use astra_engine::prelude::*;
///
/// script! {
///     /// Strikes when its behaviour says so.
///     struct Fist {}
/// }
///
/// impl Script for Fist {
///     fn start(&mut self, me: &mut Me) {
///         me.listen(|_: &mut Self, me, asked: &Asked| {
///             if asked.is("strike") {
///                 log::info!("{} strikes", me.name());
///                 asked.answer(me, Does::Done);
///             }
///         });
///     }
/// }
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct Asked {
    /// What it is asked for.
    pub what: String,
    /// The number that the behaviour gives along, such as how strong.
    pub number: f32,
    /// The object that the behaviour gives along.
    pub object: Option<Entity>,
    /// Whether this is the first time.
    pub is_first: bool,
}

impl Asked {
    /// Whether it is asked for this.
    pub fn is(&self, what: &str) -> bool {
        self.what == what
    }

    /// Says how it goes. As long as nobody does, it is asked again.
    pub fn answer(&self, me: &mut Me<'_>, does: Does) {
        if let Some(mut brain) = me.get_mut::<Brain>() {
            brain.answer(does);
        }
    }
}

fn ask_script(me: &mut Me<'_>, job: &mut Job<'_>) -> Does {
    let answer = job.answer().filter(|_| !job.is_first());
    if let Some(does) = answer
        && does != Does::Busy
    {
        return does;
    }
    let asked = Asked {
        what: job.text("what").to_owned(),
        number: job.number("number"),
        object: job.object("about"),
        is_first: job.is_first(),
    };
    let own = me.entity();
    tell(me.world(), Some(own), asked);
    Does::Busy
}

/// The object that a task is about: itself, or one inside of it.
fn part(me: &Me<'_>, job: &Job<'_>) -> Option<Entity> {
    match job.text("part") {
        "" => Some(me.entity()),
        name => me.child(name),
    }
}

/// How an object stood when a behaviour moved it for the first time, seen from what it is inside
/// of.
#[derive(Component, Clone, Copy)]
struct Stood(Vec3, Quat);

/// Where an object stood in the beginning, moved and turned with what it is inside of.
fn stood(me: &mut Me<'_>) -> (Vec3, Quat) {
    let above = me.parent().and_then(|parent| {
        let at = me.position_of(parent)?;
        Some((at, me.peek().get::<Transform>(parent)?.rotation))
    });
    let (at, turn) = above.unwrap_or_default();
    let known = me.get::<Stood>().copied();
    let Stood(place, own) = known.unwrap_or_else(|| {
        let back = turn.inverse();
        let new = Stood(back * (me.position() - at), back * me.rotation());
        me.insert(new);
        new
    });
    (at + turn * place, turn * own)
}

fn shift(me: &mut Me<'_>, job: &mut Job<'_>) -> Does {
    let Some(thing) = part(me, job) else {
        return Does::Failed;
    };
    let mut thing = me.other(thing);
    let (place, turn) = stood(&mut thing);
    let to = place + turn * job.vector("by");
    let step = job.number("speed") * thing.delta();
    busy(thing.move_towards(to, step))
}

fn turn(me: &mut Me<'_>, job: &mut Job<'_>) -> Does {
    let Some(thing) = part(me, job) else {
        return Does::Failed;
    };
    let mut thing = me.other(thing);
    let (_, turn) = stood(&mut thing);
    let by = job.vector("by") * std::f32::consts::PI / 180.0;
    let to = turn * Quat::from_euler(EulerRot::YXZ, by.y, by.x, by.z);
    let far = thing.rotation().angle_between(to);
    let step = job.number("speed").to_radians() * thing.delta();
    if far <= step.max(1e-3) {
        thing.set_rotation(to);
        return Does::Done;
    }
    let turned = thing.rotation().slerp(to, step / far);
    thing.set_rotation(turned);
    Does::Busy
}

fn set_part(me: &mut Me<'_>, job: &mut Job<'_>) -> Does {
    let Some(thing) = part(me, job) else {
        return Does::Failed;
    };
    let value = match job.text("is") {
        "A number" => Value::Number(job.number("number")),
        "A text" => Value::Text(job.text("text").into()),
        "Three numbers" => Value::Vector(job.vector("vector").into()),
        is => Value::Switch(is == "On"),
    };
    let (kind, key) = (job.text("kind"), job.text("key"));
    me.other(thing).set(kind, key, value).into()
}

fn tell_others(me: &mut One<'_>, job: &mut Job<'_>) -> Does {
    let event = job.text("event").to_owned();
    let to = job.text("to").to_owned();
    let who = job.object("who");
    me.later(move |me| {
        let own = me.entity();
        let world = me.world();
        let all: Vec<Entity> = match &*to {
            "Its squad" => {
                let squad = world.get::<Squad>(own);
                let squads = world.get_resource::<Squads>();
                let all = squad.zip(squads);
                let all = all.map_or(&[][..], |(squad, squads)| squads.members(squad));
                let others = all.iter().map(|m| m.0).filter(|m| *m != own);
                others.collect()
            }
            "Everybody" => {
                let mut all = world.query_filtered::<Entity, With<Brain>>();
                all.iter(world).collect()
            }
            "Itself" => vec![own],
            // Also what is inside, such as the doors of a gate.
            _ => who.map_or(vec![], |who| with_inside(world, who)),
        };
        for other in all {
            if let Some(mut brain) = world.get_mut::<Brain>(other) {
                brain.fire_by(&event, own);
            }
        }
    });
    Does::Done
}

fn make(me: &mut Me<'_>, job: &mut Job<'_>) -> Does {
    let Some(place) = job.place("at") else {
        return Does::Failed;
    };
    let pattern = Pattern(job.text("file").to_owned());
    let at = local(place) + job.vector("aside");
    let made = me.spawn_pattern(&pattern, at);
    let done = made.is_some();
    if let Some(made) = made {
        job.change("as", made);
    }
    done.into()
}

const TARGET: Setting = Setting::target("to", "To", "A place or an object.", "home");
const FROM: &[Setting] = &[enemy("from", "From"), speed(4.5)];
const SHOT: &[Setting] = &[
    enemy("at", "At"),
    meters("near", "Not nearer than", "", 4.0),
    meters("far", "Not further than", "", 15.0),
    speed(4.0),
];

#[expect(clippy::too_many_lines, reason = "it is a list")]
fn tasks(app: &mut App) {
    let go = |name, about, settings, act: fn(&mut One<'_>, &mut Job<'_>) -> Does| {
        TaskKind::new(name, about, settings, act).in_group(GO)
    };
    let fight = |name, about, settings, act: fn(&mut One<'_>, &mut Job<'_>) -> Does| {
        TaskKind::new(name, about, settings, act).in_group(FIGHT)
    };
    let know = |name, about, settings, act: fn(&mut One<'_>, &mut Job<'_>) -> Does| {
        TaskKind::new(name, about, settings, act).in_group(KNOW)
    };
    let thing = |name, about, settings, act: fn(&mut Me<'_>, &mut Job<'_>) -> Does| {
        TaskKind::alone(name, about, settings, act).in_group(THINGS)
    };
    app.add_task(
        go(
            "go to",
            "Walks to a place or after an object, around everything that is in the way.",
            const {
                &[
                    TARGET,
                    speed(2.0),
                    meters("near", "As near as", "Then it is there.", 0.3),
                ]
            },
            go_to,
        )
        .on_leave(stop),
    )
    .add_task(
        go(
            "patrol",
            "Walks from one object to the next that are inside of a route.",
            const {
                &[
                    Setting::target("route", "Route", "An object with others inside.", "home"),
                    speed(1.5),
                    seconds("rest", "Rests", "At each of them.", 1.0),
                ]
            },
            patrol,
        )
        .on_leave(stop)
        .endless(),
    )
    .add_task(
        go(
            "wander",
            "Strolls about near a place.",
            const {
                &[
                    Setting::target("around", "Around", "", "home"),
                    meters("radius", "Up to", "How far from it.", 10.0),
                    speed(1.4),
                ]
            },
            |me, job| {
                let Some(middle) = job.place("around") else {
                    return Does::Failed;
                };
                me.wander(local(middle), job.number("radius"), job.number("speed"));
                Does::Busy
            },
        )
        .on_leave(stop)
        .endless(),
    )
    .add_task(
        go(
            "flee",
            "Runs away until it is far enough.",
            const {
                &[
                    enemy("from", "From"),
                    meters("far", "Until", "How far is enough.", 20.0),
                    speed(5.0),
                ]
            },
            |me, job| match job.object("from") {
                Some(who) => busy(me.flee(who, job.number("far"), job.number("speed"))),
                None => Does::Done,
            },
        )
        .on_leave(stop),
    )
    .add_task(
        go(
            "keep distance",
            "Follows and backs away, so that it stays between two distances.",
            const {
                &[
                    enemy("to", "To"),
                    meters("near", "Not nearer than", "", 5.0),
                    meters("far", "Not further than", "", 10.0),
                    speed(3.0),
                ]
            },
            |me, job| {
                let Some(who) = job.object("to") else {
                    return Does::Failed;
                };
                me.keep_distance(
                    who,
                    job.number("near"),
                    job.number("far"),
                    job.number("speed"),
                );
                Does::Busy
            },
        )
        .on_leave(stop)
        .endless(),
    )
    .add_task(go(
        "face",
        "Turns to something.",
        const {
            &[
                enemy("to", "To"),
                Setting::number("turns", "Turns", "How fast.", 360.0, (0.0, 1e5), "°/s"),
                Setting::new(
                    "always",
                    "Goes on",
                    "It keeps looking there, and is never done.",
                    Takes::Switch(false),
                ),
            ]
        },
        face,
    ))
    .add_task(
        go(
            "follow",
            "Walks behind somebody in a formation.",
            const {
                &[
                    Setting::target("who", "Whom", "A leader.", "who"),
                    Setting::new(
                        "as",
                        "As",
                        "How they walk.",
                        Takes::Choice(&["Wedge", "Column", "Line", "Circle"]),
                    ),
                    meters("gap", "Apart", "Between two of them.", 1.5),
                    speed(2.0),
                ]
            },
            |me, job| {
                let Some(who) = job.object("who") else {
                    return Does::Failed;
                };
                let formation = formation(job.text("as"));
                me.follow(who, formation, job.number("gap"), job.number("speed"));
                Does::Busy
            },
        )
        .on_leave(stop)
        .endless(),
    )
    .add_task(go(
        "appear",
        "Is at another place at once, such as where it began.",
        const { &[Setting::target("at", "At", "Where.", "home")] },
        |me, job| {
            let Some(place) = job.place("at") else {
                return Does::Failed;
            };
            me.stop_going();
            me.later(move |me| me.set_position(local(place)));
            Does::Done
        },
    ))
    .add_task(
        go(
            "use",
            "Goes to the nearest thing that is for something and free, and uses it. Things have the \
             part \"Something to use\", and their behaviours hear \"used\" and \"left\".",
            const {
                &[
                    Setting::new("what", "What for", "Such as sit.", Takes::Text("sit")),
                    meters("reach", "Up to", "How far it looks for one.", 40.0),
                    seconds("seconds", "Seconds", "How long, or 0 for ever.", 5.0),
                    speed(1.6),
                ]
            },
            use_thing,
        )
        .on_leave(stop_using),
    )
    .add_task(go("stop", "Stands still.", &[], |me, _| {
        me.stop_going();
        Does::Done
    }))
    .add_task(
        fight(
            "take cover",
            "Goes behind something that hides it, and stays there.",
            FROM,
            |me, job| match job.object("from") {
                Some(who) if me.take_cover(who, job.number("speed")) != Does::Failed => Does::Busy,
                _ => Does::Failed,
            },
        )
        .on_leave(stop)
        .endless(),
    )
    .add_task(fight(
        "take a shot",
        "Goes to where nothing is in the way of a shot.",
        SHOT,
        |me, job| match job.object("at") {
            Some(who) => {
                let [near, far] = ["near", "far"].map(|key| job.number(key));
                me.take_shot(who, near, far, job.number("speed"))
            }
            None => Does::Failed,
        },
    ))
    .add_task(
        fight(
            "surround",
            "Goes around somebody with all of its squad who do the same.",
            const {
                &[
                    enemy("who", "Whom"),
                    meters("radius", "Away", "How far from them.", 3.0),
                    speed(4.0),
                ]
            },
            |me, job| match job.object("who") {
                Some(who) => {
                    me.surround(who, job.number("radius"), job.number("speed"));
                    Does::Busy
                }
                None => Does::Failed,
            },
        )
        .on_leave(stop)
        .endless(),
    )
    .add_task(fight(
        "get angry",
        "Holds something against somebody, or less with a number below 0, and goes for them \
         rather than for others. Anger fades with time.",
        const {
            &[
                Setting::target("at", "At", "Usually who was behind the last event.", "who"),
                Setting::number("much", "Much", "", 1.0, (-1000.0, 1000.0), ""),
            ]
        },
        |me, job| match job.object("at") {
            Some(who) => {
                me.provoke(who, job.number("much"));
                Does::Done
            }
            None => Does::Failed,
        },
    ))
    .add_task(fight(
        "change sides",
        "Changes what two sides are to each other, for everybody in the world.",
        const {
            &[
                Setting::new("one", "One", "A side.", Takes::Text("Guards")),
                Setting::new("other", "Other", "Another side.", Takes::Text("Villagers")),
                Setting::new(
                    "are",
                    "Are",
                    "What they are from now on.",
                    Takes::Choice(&["enemies", "at peace", "friends"]),
                ),
            ]
        },
        |me, job| {
            let relation = match job.text("are") {
                "friends" => Relation::Friends,
                "at peace" => Relation::Peace,
                _ => Relation::Enemies,
            };
            me.set_relation(job.text("one"), job.text("other"), relation);
            Does::Done
        },
    ))
    .add_task(
        fight(
            "take turns",
            "Asks its squad for a turn to attack, as long as it goes on. \"its turn\" tells \
             whether it has it.",
            const {
                &[
                    enemy("who", "Whom"),
                    Setting::number("most", "At once", "", 2.0, (1.0, 1000.0), ""),
                ]
            },
            |me, job| {
                if let Some(who) = job.object("who") {
                    me.may_attack(who, job.number("most") as u32);
                }
                Does::Busy
            },
        )
        .endless(),
    )
    .add_task(
        fight(
            "search",
            "Looks for somebody who is gone: where they were last, and then behind things.",
            const {
                &[
                    enemy("for", "For"),
                    meters("radius", "Around", "How far it looks.", 12.0),
                    speed(3.0),
                ]
            },
            |me, job| match job.place("for") {
                Some(place) => me.search(place, job.number("radius"), job.number("speed")),
                None => Does::Failed,
            },
        )
        .on_leave(stop),
    )
    .add_task(
        fight(
            "dodge",
            "Gets away from the danger that it has noticed.",
            const { &[speed(6.0)] },
            |me, job| me.dodge(job.number("speed")),
        )
        .on_leave(stop),
    )
    .add_task(fight(
        "give up",
        "Forgets somebody.",
        const { &[enemy("who", "Whom")] },
        |me, job| {
            if let Some(who) = job.object("who") {
                me.give_up(who);
            }
            Does::Done
        },
    ))
    .add_task(fight(
        "notice",
        "Knows somebody at once, such as whoever has hit it.",
        const { &[Setting::target("who", "Whom", "", "who")] },
        |me, job| {
            let who = job.object("who");
            who.inspect(|who| me.notice(*who)).is_some().into()
        },
    ))
    .add_task(fight(
        "make a noise",
        "Others hear it.",
        const { &[meters("reach", "Reaches", "How far one hears it.", 15.0)] },
        |me, job| {
            me.make_noise(job.number("reach"));
            Does::Done
        },
    ))
    .add_task(know(
        "wait",
        "Does nothing for a while.",
        const {
            &[
                seconds("seconds", "Seconds", "", 1.0),
                seconds(
                    "more",
                    "And up to",
                    "By chance, so that not all are the same.",
                    0.0,
                ),
            ]
        },
        |me, job| {
            let more = job.number("more");
            if job.is_first() && more > 0.0 {
                *job.memo::<f32>() = me.random() * more;
            }
            let end = job.number("seconds") + if more > 0.0 { *job.memo::<f32>() } else { 0.0 };
            busy(job.seconds() + 1e-4 >= end)
        },
    ))
    .add_task(know(
        "set",
        "Changes a number.",
        const {
            &[
                Setting::new("value", "Value", "Which one.", Takes::Value),
                Setting::number("to", "To", "", 1.0, (-1e9, 1e9), ""),
            ]
        },
        |_, job| {
            let to = job.number("to");
            job.change("value", to);
            Does::Done
        },
    ))
    .add_task(know(
        "add",
        "Adds to a number.",
        const {
            &[
                Setting::new("value", "Value", "Which one.", Takes::Value),
                Setting::number("more", "More", "", 1.0, (-1e9, 1e9), ""),
            ]
        },
        |_, job| {
            let more = job.number("more");
            job.add("value", more);
            Does::Done
        },
    ))
    .add_task(know(
        "find a place",
        "Looks for the best place around, and keeps it in a value. Then it can go there.",
        const {
            &[
                Setting::new("value", "Value", "Where it is kept.", Takes::Value),
                meters("reach", "Up to", "How far it looks. At most 40.", 15.0),
                Setting::target("near", "Near", "The nearer to it, the better.", ""),
                Setting::target("away", "Away from", "The further from it, the better.", ""),
                Setting::target("sees", "Sees", "It has to see this from there.", ""),
                Setting::target("hides", "Hidden from", "This must not see it there.", ""),
                Setting::target("around", "Around", "The distances are from here.", "me"),
                meters("least", "At least", "How far it has to be from there.", 0.0),
                meters("most", "At most", "How far it can be from there.", 10000.0),
                meters("luck", "By chance", "How much worse it may be than the best.", 0.0),
            ]
        },
        find_place,
    ))
    .add_task(know(
        "remember",
        "Keeps an object, or the place where something is now.",
        const {
            &[
                Setting::new("value", "Value", "Where it is kept.", Takes::Value),
                Setting::target("what", "What", "", "enemy"),
                Setting::new(
                    "place",
                    "Only its place",
                    "It does not follow what moves.",
                    Takes::Switch(false),
                ),
            ]
        },
        |_, job| {
            let what = if job.is_on("place") {
                job.place("what").into()
            } else {
                job.target("what")
            };
            job.change("value", what);
            Does::Done
        },
    ))
    .add_task(know(
        "tell",
        "Lets something happen for others who wait for it.",
        const {
            &[
                Setting::new("event", "What", "The name of the event.", Takes::Text("go")),
                Setting::new(
                    "to",
                    "To",
                    "Who hears it.",
                    Takes::Choice(&["Its squad", "An object", "Everybody", "Itself"]),
                ),
                Setting::target("who", "Object", "With all that is inside of it.", "who"),
            ]
        },
        tell_others,
    ))
    .add_task(
        TaskKind::alone(
            "ask a script",
            "A script on the object does something, and says when it is done.",
            const {
                &[
                    Setting::new(
                        "what",
                        "What",
                        "A name that the script knows.",
                        Takes::Text(""),
                    ),
                    Setting::number("number", "Number", "Given along.", 0.0, (-1e9, 1e9), ""),
                    Setting::target("about", "Object", "Given along.", "enemy"),
                ]
            },
            ask_script,
        )
        .in_group(KNOW),
    )
    .add_task(thing(
        "move",
        "Moves to a place that is so far from where it was in the beginning, such as a door.",
        const {
            &[
                INSIDE,
                Setting::new(
                    "by",
                    "By",
                    "Seen from the object. Nothing leads back to the beginning.",
                    Takes::Vector([0.0; 3]),
                ),
                speed(2.0),
            ]
        },
        shift,
    ))
    .add_task(thing(
        "turn",
        "Turns so far from how it was in the beginning, such as a lever.",
        const {
            &[
                INSIDE,
                Setting::new(
                    "by",
                    "By",
                    "In degrees around its axes. Nothing leads back to the beginning.",
                    Takes::Vector([0.0; 3]),
                ),
                Setting::number("speed", "Speed", "How fast.", 180.0, (0.0, 1e5), "°/s"),
            ]
        },
        turn,
    ))
    .add_task(thing(
        "show",
        "Lets an object be seen, or hides it.",
        const { &[INSIDE, Setting::new("is", "Seen", "", Takes::Switch(true))] },
        |me, job| {
            let Some(thing) = part(me, job) else {
                return Does::Failed;
            };
            if job.is_on("is") {
                me.other(thing).show();
            } else {
                me.other(thing).hide();
            }
            Does::Done
        },
    ))
    .add_task(thing(
        "change a part",
        "Changes a setting of a part, such as the strength of a light.",
        const {
            &[
                INSIDE,
                Setting::new("kind", "Part", "Such as light.", Takes::Text("light")),
                Setting::new(
                    "key",
                    "Setting",
                    "Such as strength.",
                    Takes::Text("strength"),
                ),
                Setting::new(
                    "is",
                    "Is",
                    "What the setting takes.",
                    Takes::Choice(&["A number", "A text", "Three numbers", "On", "Off"]),
                ),
                Setting::number("number", "Number", "", 1.0, (-1e9, 1e9), ""),
                Setting::new("text", "Text", "", Takes::Text("")),
                Setting::new("vector", "Three", "", Takes::Vector([1.0; 3])),
            ]
        },
        set_part,
    ))
    .add_task(thing(
        "make",
        "Makes a new one of an object that has a file of its own.",
        const {
            &[
                Setting::new("file", "File", "", Takes::File(&["aobject"])),
                Setting::target("at", "At", "Where.", "home"),
                Setting::new(
                    "aside",
                    "Aside",
                    "How far from there.",
                    Takes::Vector([0.0; 3]),
                ),
            ]
        },
        make,
    ))
    .add_task(thing(
        "destroy",
        "Takes the object out of the world.",
        &[],
        |me, _| {
            me.destroy();
            Does::Busy
        },
    ))
    .add_task(thing(
        "write",
        "Writes a line into the log, to see that it gets here.",
        const { &[Setting::new("text", "Text", "", Takes::Text("here"))] },
        |me, job| {
            me.print(job.text("text"));
            Does::Done
        },
    ));
}

fn facts(app: &mut App) {
    app.add_fact(Fact::target("me", "Itself.", |me| me.entity()))
        .add_fact(Fact::target(
            "enemy",
            "The enemy that matters most: one it is sure of, better seen than remembered.",
            |me| me.foe().map(|foe| foe.who),
        ))
        .add_fact(Fact::switch(
            "enemy seen",
            "It sees the enemy at this moment.",
            |me| me.foe().is_some_and(|foe| foe.is_seen),
        ))
        .add_fact(Fact::number(
            "enemy distance",
            "How far away the enemy is, in metres. Very far if there is none.",
            |me| {
                me.foe()
                    .map_or(1e6, |foe| (foe.place - me.place()).length())
            },
        ))
        .add_fact(Fact::number(
            "anger",
            "How angry it is with the enemy, from 0 on.",
            |me| me.foe().map_or(0.0, |foe| me.anger_at(foe.who)),
        ))
        .add_fact(Fact::number(
            "enemy unseen",
            "For how many seconds it has not noticed the enemy.",
            |me| me.foe().map_or(1e6, |foe| foe.age),
        ))
        .add_fact(Fact::target(
            "noise",
            "Where it has noticed something without being sure.",
            |me| me.suspicion().map(|it| it.place),
        ))
        .add_fact(Fact::target(
            "suspect",
            "Whom it has noticed without being sure, to give them up.",
            |me| me.suspicion().map(|it| it.who),
        ))
        .add_fact(Fact::target(
            "danger",
            "What it has to get away from, such as a grenade.",
            |me| me.danger().map(|it| it.who),
        ))
        .add_fact(Fact::switch(
            "its turn",
            "It may attack now. The task \"take turns\" has to go on.",
            |me| me.get::<Attack>().is_some_and(|attack| attack.may),
        ))
        .add_fact(Fact::number(
            "mates",
            "How many others are in its squad.",
            |me| {
                let squad = me.get::<Squad>().zip(me.resource::<Squads>());
                squad.map_or(0.0, |(squad, all)| {
                    all.members(squad).len().saturating_sub(1) as f32
                })
            },
        ))
        .add_fact(Fact::switch(
            "arrived",
            "It is where it wanted to go.",
            |me| me.has_arrived(),
        ))
        .add_fact(Fact::number("speed", "How fast it goes, in m/s.", |me| {
            let footing = me.get::<Footing>();
            footing.map_or(0.0, |f| f.speed().with_y(0.0).length())
        }))
        .add_fact(Fact::number(
            "chance",
            "Any number from 0 to 1, another one each time.",
            |me| me.random(),
        ));
}

pub(crate) fn add(app: &mut App) {
    tasks(app);
    facts(app);
}
