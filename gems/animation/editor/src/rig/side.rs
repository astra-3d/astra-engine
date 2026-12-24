//! What is set about the movement, the control and the keys that are chosen.

use std::rc::Rc;

use ae_editor::astra::reactive::{effect, signal, untrack};
use ae_editor::astra::ui::Element;
use ae_editor::astra::widgets::{Dynamic, Flex, NumberField, ScrollArea, Toggle};
use ae_editor::kit::{self, icons, named, row, title};
use ae_gem_animation::{Clip, How};

use super::edit::{self, Control};
use super::work::Work;

const HOW: [(How, &str); 3] = [
    (How::Soft, "Smoothly"),
    (How::Even, "Evenly"),
    (How::Hold, "At once"),
];

pub fn side(work: Work) -> Element {
    let made = Dynamic::new(
        move || {
            let motions = work.motions.get();
            let names: Vec<String> = motions
                .map(|m| m.all.iter().map(|m| m.name.clone()).collect())
                .unwrap_or_default();
            let has_keys = !work.sheet.chosen.with(|c| c.is_empty());
            (work.open.path(), names, work.control(), has_keys)
        },
        move |(path, names, control, has_keys)| {
            let mut rows = Vec::new();
            if path.is_some() {
                untrack(|| {
                    whole(work, names, &mut rows);
                    if *has_keys {
                        keys(work, &mut rows);
                    }
                    if let Some(control) = control {
                        one(work, control, &mut rows);
                    }
                });
            }
            Flex::column().with(rows)
        },
    );
    ScrollArea::new().with(made)
}

/// One of several texts of the clip.
fn one_of(
    work: Work,
    name: &'static str,
    all: Vec<String>,
    none: &str,
    read: fn(&Clip) -> &String,
    write: fn(&mut Clip, String),
) -> Option<Element> {
    let mut all = all;
    let now = work.open.with(|d| read(&d.0).clone());
    if !all.contains(&now) {
        all.push(now);
    }
    let all: Rc<[String]> = all.into();
    let shown: Vec<&str> = all
        .iter()
        .map(|n| if n.is_empty() { none } else { n })
        .collect();
    let known = Rc::clone(&all);
    let own = Rc::clone(&all);
    let index = work.open.bind(
        "",
        move |d| known.iter().position(|n| n == read(&d.0)),
        move |d, i: usize| {
            if let Some(name) = own.get(i) {
                write(&mut d.0, name.clone());
            }
        },
    )?;
    Some(kit::choice(name, &shown, index))
}

fn whole(work: Work, names: &[String], rows: &mut Vec<Element>) {
    rows.push(title("Movement", []));
    let model = one_of(
        work,
        "Model",
        work.models(),
        "None",
        |c| &c.model,
        |c, model| c.model = model,
    );
    rows.extend(named("Model", model));
    let mut below = vec![String::new()];
    below.extend(names.iter().cloned());
    let over = one_of(
        work,
        "Movement below",
        below,
        "None",
        |c| &c.over,
        |c, over| c.over = over,
    );
    rows.extend(named("Changes", over));
    let seconds = work.open.bind(
        "seconds",
        |d| Some(f64::from(d.0.seconds)),
        move |d, seconds: f64| {
            let stretch = work.stretch.get_untracked();
            edit::set_seconds(&mut d.0, seconds as f32, stretch);
        },
    );
    let field = seconds.map(|s| {
        let field = NumberField::new("Seconds", s, 0.05..=600.0);
        field.precision(2).unlabelled().unit(" s").into()
    });
    rows.extend(named("Length", field));
    let along = Toggle::new(work.stretch).named("Keys go along with the length");
    rows.extend(named("Stretch keys", Some(along.into())));
    let repeats = work.open.bind(
        "",
        |d| Some(d.0.repeats),
        |d, repeats| d.0.repeats = repeats,
    );
    let repeats = repeats.map(|r| Toggle::new(r).named("Repeats").into());
    rows.extend(named("Repeats", repeats));
}

/// How it goes on after the keys that are chosen.
fn keys(work: Work, rows: &mut Vec<Element>) {
    let remove = kit::button(icons::TRASH, "Remove the keys", move |_| {
        work.act(ae_editor::timeline::Act::Remove);
    });
    rows.push(title("Keys", [remove]));
    let index = work.open.bind(
        "",
        move |d| {
            let chosen = work.chosen();
            let (control, at) = chosen.first()?;
            let times = edit::times(&d.0, control).into_iter();
            let mut own = times.filter(|(time, _)| edit::mark(*time) == *at);
            // While keys are moved, the chosen ones follow a moment later.
            let how = own.next().map_or(How::Soft, |(_, how)| how);
            HOW.iter().position(|(h, _)| *h == how)
        },
        move |d, i: usize| edit::set_how(&mut d.0, &work.chosen(), HOW[i].0),
    );
    let names = HOW.map(|(_, name)| name);
    let field = index.map(|i| kit::choice("Goes on", &names, i));
    rows.extend(named("Goes on", field));
}

/// The numbers of a control.
fn one(work: Work, control: &Control, rows: &mut Vec<Element>) {
    let own = control.clone();
    let key = kit::button(icons::MARK, "Put a key here", move |_| {
        work.add_key(&own, work.sheet.time.get_untracked());
    });
    let own = control.clone();
    let free = kit::button(icons::TRASH, "Remove all of its keys", move |_| {
        work.edit("", |clip| edit::forget(clip, &own));
    });
    rows.push(title(control.title(), [key, free]));
    if matches!(control, Control::Shape(_)) {
        return;
    }
    let turn = numbers(
        control,
        "Turn",
        [-180.0, 180.0, 1.0],
        move |c| edit::angles(work.now(c).0),
        move |c, angles| work.put(c, Some(edit::turn(angles)), None),
    );
    rows.push(row("Turned", turn));
    let place = numbers(
        control,
        "Place",
        [-10.0, 10.0, 0.0],
        move |c| work.now(c).1.to_array(),
        move |c, place| work.put(c, None, Some(place.into())),
    );
    rows.push(row("Moved", place));
}

/// Three numbers beside each other, that are read and written together.
fn numbers(
    control: &Control,
    name: &'static str,
    [low, high, step]: [f64; 3],
    read: impl Fn(&Control) -> [f32; 3] + Copy + 'static,
    write: impl Fn(&Control, [f32; 3]) + Copy + 'static,
) -> Vec<(f32, Element)> {
    let field = |i: usize| {
        let axis = ["X", "Y", "Z"][i];
        // Without the sign of a zero.
        let round = |v: f32| (f64::from(v) * 1000.0).round() / 1000.0 + 0.0;
        let value = signal(round(read(control)[i]));
        let own = control.clone();
        effect(move || {
            let now = round(read(&own)[i]);
            untrack(|| value.set_if_changed(now));
        });
        let own = control.clone();
        effect(move || {
            let new = value.get();
            untrack(|| {
                let mut all = read(&own);
                if (round(all[i]) - new).abs() > 1e-9 {
                    all[i] = new as f32;
                    write(&own, all);
                }
            });
        });
        let field = NumberField::new(format!("{name} {axis}"), value, low..=high);
        let digits = if step > 0.0 { 1 } else { 3 };
        (1.0, field.precision(digits).unlabelled().into())
    };
    [0, 1, 2].map(field).into()
}
