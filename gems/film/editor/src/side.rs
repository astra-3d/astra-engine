//! What is set about the film, and about what is chosen in it.

use ae_editor::astra::reactive::{effect, signal, untrack};
use ae_editor::astra::ui::Element;
use ae_editor::astra::widgets::{Dynamic, Flex, NumberField, ScrollArea};
use ae_editor::kit::{self, icons, named, row, title};
use ae_editor::timeline::Act;
use ae_gem_animation::{How, set};
use ae_gem_film::{ANGLE, Actor, FilmCamera, Reel, Take, Who};
use astra_engine_client::scene::{Holds, Value};

use crate::edit::{self, Track};
use crate::work::{Doc, Spot, Work};

const HOW: [(How, &str); 3] = [
    (How::Soft, "Smoothly"),
    (How::Even, "Evenly"),
    (How::Hold, "At once"),
];

/// The longest film and block, in seconds.
const LONGEST: f64 = 3600.0;
/// Objects that are offered to look at. With more, a menu would only be in the way.
const OFFERED: usize = 400;

type Rows = Vec<Element>;

pub fn side(work: Work) -> Element {
    let made = Dynamic::new(
        move || {
            let track = work.track();
            let own = work.chosen();
            let own = own.into_iter().find(|(t, _)| Some(t) == track.as_ref());
            // A preview that has just begun knows more about whoever is chosen.
            let is_ready = work.is_ready();
            (work.open.path(), track, own.map(|(_, id)| id), is_ready)
        },
        move |(path, track, chosen, _)| {
            let mut rows = Vec::new();
            if path.is_some() {
                untrack(|| {
                    if let Some(track) = track {
                        one(work, track, *chosen, &mut rows);
                    }
                    whole(work, &mut rows);
                });
            }
            Flex::column().with(rows)
        },
    );
    ScrollArea::new().with(made)
}

fn whole(work: Work, rows: &mut Rows) {
    rows.push(title("Film", []));
    let open = work.open;
    let long = open.number(
        "Seconds",
        [0.05, LONGEST],
        " s",
        |d| Some(d.0.seconds),
        |d, to| d.0.seconds = to,
    );
    rows.extend(named("Length", long));
    let repeats = open.switch("Repeats", |d| Some(d.0.repeats), |d, to| d.0.repeats = to);
    rows.extend(named("Repeats", repeats));
    let back = open.switch(
        "Everything goes back afterwards",
        |d| Some(d.0.goes_back),
        |d, to| d.0.goes_back = to,
    );
    rows.extend(named("Goes back", back));
}

fn one(work: Work, track: &Track, chosen: Option<u32>, rows: &mut Rows) {
    let name = work.open.with(|d| track.title(&d.0));
    let key = {
        let track = track.clone();
        let name = if track.has_keys() {
            "Put a key here"
        } else {
            "Add another one here"
        };
        kit::button(icons::MARK, name, move |_| {
            untrack(|| work.add_at(&track, work.sheet.time.get_untracked()));
        })
    };
    let mut buttons = vec![key];
    if !matches!(track, Track::Shots | Track::Marks) {
        let own = track.clone();
        let name = "Take it out of the film";
        buttons.push(kit::button(icons::TRASH, name, move |_| work.forget(&own)));
    }
    if let Track::Camera(i) = *track {
        let name = "Put the camera where you look from";
        let here = kit::button(icons::EYE, name, move |_| work.camera_here(i));
        buttons.insert(0, here);
    }
    rows.push(title(name, buttons));
    match track {
        Track::Camera(i) => camera(work, *i, rows),
        Track::Place(i) => actor(work, *i, rows),
        Track::Setting(i, j) => setting(work, *i, *j, rows),
        _ => {}
    }
    let Some(id) = chosen else { return };
    if track.has_keys() {
        keys(work, rows);
        return;
    }
    let remove = kit::button(icons::TRASH, "Remove it", move |_| work.act(Act::Remove));
    let kind = match track {
        Track::Shots => "Shot",
        Track::Sounds(_) => "Sound",
        Track::Effects(_) => "Effect",
        Track::Marks => "Mark",
        _ => "Movement",
    };
    rows.push(title(kind, [remove]));
    let n = id as usize;
    match track {
        Track::Shots => shot(work, n, rows),
        Track::Body(i) => take(work, *i, false, n, rows),
        Track::Face(i) => take(work, *i, true, n, rows),
        Track::Sounds(_) => sound(work, n, rows),
        Track::Effects(_) => spark(work, n, rows),
        Track::Marks => {
            let name = work.open.line(
                "What scripts hear",
                move |d| Some(d.0.marks.get(n)?.name.clone()),
                move |d, to| d.0.marks[n].name = to,
            );
            rows.extend(named("Name", name));
        }
        _ => {}
    }
}

/// How it goes on after the keys that are chosen.
fn keys(work: Work, rows: &mut Rows) {
    let remove = kit::button(icons::TRASH, "Remove the keys", move |_| {
        work.act(Act::Remove);
    });
    rows.push(title("Keys", [remove]));
    let index = work.open.bind(
        "",
        move |d| {
            let chosen = work.chosen();
            let (track, id) = chosen.first()?;
            let mut pieces = edit::pieces(&d.0, track).into_iter();
            // While keys are moved, the chosen ones follow a moment later.
            let how = pieces.find(|p| p.id == *id).map_or(How::Soft, |p| p.how);
            HOW.iter().position(|(h, _)| *h == how)
        },
        move |d, i: usize| edit::set_how(&mut d.0, &work.chosen(), HOW[i].0),
    );
    let names = HOW.map(|(_, name)| name);
    let field = index.map(|i| kit::choice("Goes on", &names, i));
    rows.extend(named("Goes on", field));
}

/// An object of the scene, or nobody.
fn who(
    work: Work,
    name: &'static str,
    none: &str,
    read: impl Fn(&Reel) -> Option<Option<&Who>> + 'static,
    write: impl Fn(&mut Reel, Option<Who>) + 'static,
) -> Option<Element> {
    let scene = work.scene.get();
    let names = scene.objects().iter().map(|o| o.name.clone());
    let mut names: Vec<String> = names.take(OFFERED).collect();
    names.sort();
    names.dedup();
    names.insert(0, String::new());
    work.open.one_of(
        name,
        names,
        none,
        move |d| Some(read(&d.0)?.map(|w| w.name.clone()).unwrap_or_default()),
        move |d, name| {
            let scene = work.scene.get_untracked();
            let object = scene.objects().iter().find(|o| o.name == name);
            write(&mut d.0, object.map(|o| Who::new(o.id, name)));
        },
    )
}

/// Three numbers beside each other, that are read and written together.
fn numbers(
    work: Work,
    name: &'static str,
    ([low, high], digits): ([f64; 2], u8),
    read: impl Fn() -> Option<[f32; 3]> + Clone + 'static,
    write: impl Fn([f32; 3]) + Clone + 'static,
) -> Vec<(f32, Element)> {
    let field = |i: usize| {
        let axis = ["X", "Y", "Z"][i];
        // Without the sign of a zero.
        let round = |v: f32| (f64::from(v) * 1000.0).round() / 1000.0 + 0.0;
        let now = {
            let read = read.clone();
            move || read().map(|all| round(all[i]))
        };
        let value = signal(untrack(&now).unwrap_or(0.0));
        let seen = now.clone();
        effect(move || {
            if let Some(now) = seen() {
                untrack(|| value.set_if_changed(now));
            }
        });
        let (read, write) = (read.clone(), write.clone());
        effect(move || {
            let new = value.get();
            untrack(|| {
                // What plays is not changed by its own numbers.
                let Some(mut all) = read().filter(|_| !work.plays.get()) else {
                    return;
                };
                if (round(all[i]) - new).abs() > 1e-9 {
                    all[i] = new as f32;
                    write(all);
                }
            });
        });
        let field = NumberField::new(format!("{name} {axis}"), value, low..=high);
        (1.0, field.precision(digits.into()).unlabelled().into())
    };
    [0, 1, 2].map(field).into()
}

/// The numbers of a place or the like, of a camera or an actor.
fn spot(
    work: Work,
    track: &Track,
    name: &'static str,
    range: ([f64; 2], u8),
    get: fn(Spot) -> [f32; 3],
    put: fn(Work, &Track, [f32; 3]),
) -> Element {
    let own = track.clone();
    let read = move || {
        // The preview is a step behind the film.
        let _ = work.preview.get().round();
        work.spot(&own).map(get)
    };
    let own = track.clone();
    let write = move |new| put(work, &own, new);
    row(name, numbers(work, name, range, read, write))
}

fn place_and_turn(work: Work, track: &Track, rows: &mut Rows) {
    rows.push(spot(
        work,
        track,
        "Place",
        ([-50_000.0, 50_000.0], 2),
        |s| s.at.to_array(),
        |work, track, to| work.put(track, Some(to.into()), None, None),
    ));
    rows.push(spot(
        work,
        track,
        "Turned",
        ([-180.0, 180.0], 1),
        |s| edit::angles(s.turn),
        |work, track, to| work.put(track, None, Some(edit::turn(to)), None),
    ));
}

fn camera(work: Work, i: usize, rows: &mut Rows) {
    let open = work.open;
    let get = move |d: &Doc| -> Option<FilmCamera> { d.0.cameras.get(i).cloned() };
    let name = open.line(
        "Name of the camera",
        move |d| Some(get(d)?.name),
        move |d, to| edit::rename(&mut d.0, i, to),
    );
    rows.extend(named("Name", name));
    place_and_turn(work, &Track::Camera(i), rows);
    let angle = open.number(
        "Angle",
        [1.0, 170.0],
        "°",
        move |d| {
            let time = work.sheet.time.get();
            Some(ae_gem_animation::at(&get(d)?.angle, time, None).unwrap_or(ANGLE))
        },
        move |d, to| {
            set(
                &mut d.0.cameras[i].angle,
                work.sheet.time.get_untracked(),
                to,
            )
        },
    );
    rows.extend(named("Angle", angle));
    let looks = who(
        work,
        "Looks at",
        "Where it is turned",
        move |r| Some(r.cameras.get(i)?.looks_at.as_ref()),
        move |r, to| r.cameras[i].looks_at = to,
    );
    rows.extend(named("Looks at", looks));
    let above = open.number(
        "Above it",
        [-100.0, 100.0],
        " m",
        move |d| Some(get(d)?.above),
        move |d, to| d.0.cameras[i].above = to,
    );
    rows.extend(named("Above it", above));
    let follows = who(
        work,
        "Goes with",
        "Nobody",
        move |r| Some(r.cameras.get(i)?.follows.as_ref()),
        move |r, to| r.cameras[i].follows = to,
    );
    rows.extend(named("Goes with", follows));
    let shake = open.number(
        "Trembles",
        [0.0, 20.0],
        "",
        move |d| Some(get(d)?.shake),
        move |d, to| d.0.cameras[i].shake = to,
    );
    rows.extend(named("Trembles", shake));
}

fn actor(work: Work, i: usize, rows: &mut Rows) {
    let track = Track::Place(i);
    let object = who(
        work,
        "Object",
        "Nobody",
        move |r| Some(Some(&r.actors.get(i)?.who)),
        move |r, to| r.actors[i].who = to.unwrap_or_default(),
    );
    rows.extend(named("Object", object));
    let get = move |d: &Doc| -> Option<Actor> { d.0.actors.get(i).cloned() };
    let waits = work.open.switch(
        "Its scripts wait",
        move |d| Some(get(d)?.waits),
        move |d, to| d.0.actors[i].waits = to,
    );
    rows.extend(named("Scripts wait", waits));
    place_and_turn(work, &track, rows);
    rows.push(spot(
        work,
        &track,
        "Size",
        ([0.001, 10_000.0], 2),
        |s| s.size.to_array(),
        |work, track, to| work.put(track, None, None, Some(to.into())),
    ));
}

/// When a block begins, and how long it is.
macro_rules! times {
    ($work:expr, $rows:expr, |$reel:ident| $all:expr, $n:expr) => {{
        let n = $n;
        let at = $work.open.number(
            "Begins",
            [0.0, LONGEST],
            " s",
            move |d| {
                let $reel = &d.0;
                Some($all.get(n)?.at)
            },
            move |d, to| {
                let $reel = &mut d.0;
                $all[n].at = to;
            },
        );
        $rows.extend(named("Begins", at));
        let long = $work.open.number(
            "Lasts",
            [0.01, LONGEST],
            " s",
            move |d| {
                let $reel = &d.0;
                Some($all.get(n)?.long)
            },
            move |d, to| {
                let $reel = &mut d.0;
                $all[n].long = to;
            },
        );
        $rows.extend(named("Lasts", long));
    }};
}

fn shot(work: Work, n: usize, rows: &mut Rows) {
    let open = work.open;
    let names = open.with(|d| {
        let names = d.0.cameras.iter().map(|c| c.name.clone());
        names.chain([String::new()]).collect()
    });
    let camera = open.one_of(
        "Camera",
        names,
        "The camera of the game",
        move |d| Some(d.0.shots.get(n)?.camera.clone()),
        move |d, to| d.0.shots[n].camera = to,
    );
    rows.extend(named("Camera", camera));
    times!(work, rows, |r| r.shots, n);
    let blend = open.number(
        "Goes over in",
        [0.0, 60.0],
        " s",
        move |d| Some(d.0.shots.get(n)?.blend),
        move |d, to| d.0.shots[n].blend = to,
    );
    rows.extend(named("Goes over in", blend));
}

fn take(work: Work, i: usize, is_face: bool, n: usize, rows: &mut Rows) {
    fn all(reel: &Reel, i: usize, is_face: bool) -> Option<&Vec<Take>> {
        let actor = reel.actors.get(i)?;
        Some(if is_face { &actor.faces } else { &actor.takes })
    }
    fn all_mut(reel: &mut Reel, i: usize, is_face: bool) -> &mut Vec<Take> {
        let actor = &mut reel.actors[i];
        if is_face {
            &mut actor.faces
        } else {
            &mut actor.takes
        }
    }
    let open = work.open;
    let get = move |d: &Doc| -> Option<Take> { all(&d.0, i, is_face)?.get(n).cloned() };
    let change = move |d: &mut Doc, change: &dyn Fn(&mut Take)| {
        if let Some(take) = all_mut(&mut d.0, i, is_face).get_mut(n) {
            change(take);
        }
    };
    let names = work.motions(i).0.into_iter().map(|(name, _)| name);
    let motion = open.one_of(
        "Movement",
        names.collect(),
        "None",
        move |d| Some(get(d)?.motion),
        move |d, to| change(d, &|t| t.motion.clone_from(&to)),
    );
    rows.extend(named("Movement", motion));
    let number =
        |name: &'static str, range, unit, read: fn(&Take) -> f32, write: fn(&mut Take, f32)| {
            let field = open.number(
                name,
                range,
                unit,
                move |d| Some(read(&get(d)?)),
                move |d, to| change(d, &|t| write(t, to)),
            );
            named(name, field)
        };
    rows.extend(number(
        "Begins",
        [0.0, LONGEST],
        " s",
        |t| t.at,
        |t, to| t.at = to,
    ));
    rows.extend(number(
        "Lasts",
        [0.01, LONGEST],
        " s",
        |t| t.long,
        |t, to| t.long = to,
    ));
    rows.extend(number(
        "Speed",
        [0.0, 20.0],
        "",
        |t| t.speed,
        |t, to| t.speed = to,
    ));
    rows.extend(number(
        "Goes over in",
        [0.0, 10.0],
        " s",
        |t| t.fade,
        |t, to| t.fade = to,
    ));
    let repeats = open.switch(
        "Movement repeats",
        move |d| Some(get(d)?.repeats),
        move |d, to| change(d, &|t| t.repeats = to),
    );
    rows.extend(named("Repeats", repeats));
}

fn sound(work: Work, n: usize, rows: &mut Rows) {
    times!(work, rows, |r| r.sounds, n);
    let volume = work.open.number(
        "Volume",
        [0.0, 4.0],
        "",
        move |d| Some(d.0.sounds.get(n)?.volume),
        move |d, to| d.0.sounds[n].volume = to,
    );
    rows.extend(named("Volume", volume));
    let from = who(
        work,
        "Comes from",
        "Everywhere",
        move |r| Some(r.sounds.get(n)?.from.as_ref()),
        move |r, to| r.sounds[n].from = to,
    );
    rows.extend(named("Comes from", from));
}

fn spark(work: Work, n: usize, rows: &mut Rows) {
    times!(work, rows, |r| r.effects, n);
    let on = who(
        work,
        "Goes with",
        "Nobody",
        move |r| Some(r.effects.get(n)?.on.as_ref()),
        move |r, to| r.effects[n].on = to,
    );
    rows.extend(named("Goes with", on));
    let read = move || work.open.with(|d| Some(d.0.effects.get(n)?.place));
    let write = move |to| work.edit("place of an effect", |r| r.effects[n].place = to);
    let range = ([-50_000.0, 50_000.0], 2);
    rows.push(row("Place", numbers(work, "Place", range, read, write)));
    let size = work.open.number(
        "Size",
        [0.01, 100.0],
        "",
        move |d| Some(d.0.effects.get(n)?.size),
        move |d, to| d.0.effects[n].size = to,
    );
    rows.extend(named("Size", size));
}

/// The value of a setting at the time that is shown.
fn setting(work: Work, i: usize, j: usize, rows: &mut Rows) {
    let own = work.open.with(|d| {
        let set = &d.0.actors[i].settings[j];
        (set.part.clone(), set.key.clone())
    });
    let Some(holds) = work.holds(&own.0, &own.1) else {
        return;
    };
    let now = move |d: &Doc| {
        let time = work.sheet.time.get();
        d.0.actors.get(i)?.settings.get(j)?.at(time)
    };
    let put = move |d: &mut Doc, to: Value| {
        let time = work.sheet.time.get_untracked();
        edit::set_value(&mut d.0.actors[i].settings[j].keys, time, to);
    };
    let number = move |d: &Doc| match now(d)? {
        Value::Number(v) => Some(v),
        _ => None,
    };
    let text = move |d: &Doc| match now(d)? {
        Value::Text(v) => Some(v),
        _ => None,
    };
    let one_of = |all: Vec<String>| {
        work.open.one_of("Value", all, "None", text, move |d, to| {
            put(d, Value::Text(to))
        })
    };
    let field = match holds {
        Holds::Switch(_) => work.open.switch(
            "Value",
            move |d| match now(d)? {
                Value::Switch(v) => Some(v),
                _ => None,
            },
            move |d, to| put(d, Value::Switch(to)),
        ),
        Holds::Number { range, unit, .. } => {
            let range = [range.0, range.1].map(f64::from);
            let write = move |d: &mut Doc, to| put(d, Value::Number(to));
            work.open.number("Value", range, unit, number, write)
        }
        Holds::Whole { range, .. } => {
            let range = [range.0, range.1].map(f64::from);
            let write = move |d: &mut Doc, to: f32| put(d, Value::Number(to.round()));
            work.open.number("Value", range, "", number, write)
        }
        Holds::Vector(_) | Holds::Color(_) => {
            let read = move || {
                work.open.with(|d| match now(d)? {
                    Value::Vector(v) => Some(v),
                    _ => None,
                })
            };
            let write = move |to| work.open.edit("value", |d| put(d, Value::Vector(to)));
            let range = match holds {
                Holds::Color(_) => [0.0, 1.0],
                _ => [-50_000.0, 50_000.0],
            };
            rows.push(row(
                "Value",
                numbers(work, "Value", (range, 2), read, write),
            ));
            return;
        }
        Holds::Choice(names) => one_of(names.iter().map(|n| (*n).to_owned()).collect()),
        Holds::File(endings) => one_of(work.desk.files(endings)),
        Holds::Text(_) => {
            let write = move |d: &mut Doc, to| put(d, Value::Text(to));
            work.open.line("Value", text, write)
        }
        _ => None,
    };
    rows.extend(named("Value", field));
}

#[cfg(test)]
mod tests {
    use super::*;
    use astra_engine_client::math::Quat;
    use astra_engine_client::prelude::Vec3;

    #[test]
    fn angles_come_back() {
        let turn = edit::turn([20.0, -130.0, 5.0]);
        let same = edit::turn(edit::angles(turn));
        assert!(turn.angle_between(same) < 1e-3);
        assert!((same * Vec3::X).distance(turn * Vec3::X) < 1e-3);
        assert_eq!(edit::angles(Quat::IDENTITY), [0.0; 3]);
    }
}
