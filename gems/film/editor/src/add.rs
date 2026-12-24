//! The menu with everything that can be put into a film.

use ae_editor::astra::ui::EventCx;
use ae_editor::astra::widgets::MenuEntry;
use ae_editor::kit::{self, Pictured, icons};
use ae_gem_film::{Noise, SEEN, Setting, Spark};
use astra_engine_client::scene::{Holds, PartKinds};

use crate::edit::{self, Track};
use crate::work::Work;

const SOUNDS: &[&str] = &["wav", "ogg", "mp3", "flac"];
const EFFECTS: &[&str] = &["avfx"];

pub fn menu(work: Work) -> Vec<MenuEntry> {
    let mut all = vec![
        MenuEntry::item("Camera, as you look now", None, move |_| work.add_camera())
            .icon_in(Track::Camera(0).look()),
        cuts(work),
    ];
    // What is chosen in the film, or in the scene.
    let actor = work.track().and_then(|t| t.actor());
    let who = actor.and_then(|i| work.open.with(|d| d.0.actors[i].who.object));
    if let Some(object) = who.or_else(|| work.desk.selected())
        && let Some(who) = work.who(object)
    {
        all.push(MenuEntry::separator());
        all.push(MenuEntry::heading(who.name.clone()));
        if actor.is_none() {
            let pick = move |_: &mut EventCx<'_>| {
                if let Some(i) = work.actor(object) {
                    work.add_at(&Track::Place(i), work.sheet.time.get_untracked());
                }
            };
            let entry = MenuEntry::item("Moves and turns", None, pick);
            all.push(entry.icon_in(Track::Place(0).look()));
        }
        let (motions, has_face) = work.motions_of(&who);
        if !motions.is_empty() {
            all.push(takes(work, object, &motions, false));
            if has_face {
                all.push(takes(work, object, &motions, true));
            }
        }
        all.push(settings(work, object));
    } else {
        let hint = "Select an object of the scene for more";
        all.push(MenuEntry::item(hint, None, |_| {}).disabled(true));
    }
    all.push(MenuEntry::separator());
    let sounds = files(work, SOUNDS, |file, at, long| {
        move |work: Work| {
            let track = Track::Sounds(file.clone());
            let noise = Noise {
                at,
                long,
                file: file.clone(),
                ..Noise::default()
            };
            work.edit("", |reel| reel.sounds.push(noise));
            let last = work.open.with(|d| d.0.sounds.len()) - 1;
            work.choose_one(&track, u32::try_from(last).unwrap_or(0));
        }
    });
    let look = Track::Sounds(String::new()).look();
    all.push(MenuEntry::submenu("Sound", None, sounds).icon_in(look));
    let effects = files(work, EFFECTS, |file, at, long| {
        move |work: Work| {
            let track = Track::Effects(file.clone());
            // On whoever is chosen.
            let on = work.desk.selected().and_then(|id| work.who(id));
            let spark = Spark {
                at,
                long,
                file: file.clone(),
                on,
                ..Spark::default()
            };
            work.edit("", |reel| reel.effects.push(spark));
            let last = work.open.with(|d| d.0.effects.len()) - 1;
            work.choose_one(&track, u32::try_from(last).unwrap_or(0));
        }
    });
    let look = Track::Effects(String::new()).look();
    all.push(MenuEntry::submenu("Effect", None, effects).icon_in(look));
    let mark = MenuEntry::item("Mark for scripts", None, move |_| {
        work.add_at(&Track::Marks, work.sheet.time.get_untracked());
    });
    all.push(mark.icon_in(Track::Marks.look()));
    all
}

/// A cut to one of the cameras.
fn cuts(work: Work) -> MenuEntry {
    let cameras = work.open.with(|d| {
        let names = d.0.cameras.iter().map(|c| c.name.clone());
        names.chain([String::new()]).collect::<Vec<_>>()
    });
    let cut = |name: String| {
        let title = if name.is_empty() {
            "The camera of the game".to_owned()
        } else {
            name.clone()
        };
        MenuEntry::item(title, None, move |_| {
            let (time, mut new) = (work.sheet.time.get_untracked(), 0);
            work.edit("", |reel| new = edit::cut(reel, time, name.clone()));
            work.choose_one(&Track::Shots, new);
        })
        .icon(icons::CAMERA)
    };
    let cuts = cameras.into_iter().map(cut).collect();
    MenuEntry::submenu("Cut to", None, cuts).icon_in(Track::Shots.look())
}

fn takes(
    work: Work,
    object: astra_engine_client::scene::ObjectId,
    motions: &[(String, f32)],
    is_face: bool,
) -> MenuEntry {
    let take = |motion: &(String, f32)| {
        let own = motion.clone();
        MenuEntry::item(motion.0.clone(), None, move |_| {
            if let Some(i) = work.actor(object) {
                work.add_take(i, is_face, own.clone());
            }
        })
    };
    let all = motions.iter().map(take).collect();
    let (name, look) = if is_face {
        ("Movement of the face", Track::Face(0).look())
    } else {
        ("Movement", Track::Body(0).look())
    };
    MenuEntry::submenu(name, None, all).icon_in(look)
}

/// The settings of all parts of an object.
fn settings(work: Work, object: astra_engine_client::scene::ObjectId) -> MenuEntry {
    let scene = work.scene.get_untracked();
    let own = scene.get(object).map(|o| o.parts.clone());
    let entry = |part: &str, key: &str, title: &str| {
        let (part, key) = (part.to_owned(), key.to_owned());
        MenuEntry::item(title, None, move |_| add_setting(work, object, &part, &key))
    };
    let seen = entry(SEEN.0, SEEN.1, "Seen or hidden").icon(icons::EYE);
    let parts = work.ask(|world| {
        let kinds = world.get_resource::<PartKinds>()?;
        let parts = own.iter().flatten().filter_map(|part| {
            let kind = kinds.get(&part.kind)?;
            let can = |holds: Holds| {
                !matches!(holds, Holds::List { .. } | Holds::Group(_) | Holds::Object)
            };
            let all = kind.properties.iter().filter(|p| can(p.holds));
            let all: Vec<_> = all.map(|p| entry(kind.key, p.key, p.label)).collect();
            let look = kit::part(kind.key);
            let menu = || MenuEntry::submenu(kind.name, None, all).icon_in(look);
            (!kind.properties.is_empty()).then(menu)
        });
        Some(parts.collect::<Vec<_>>())
    });
    let all = [seen].into_iter().chain(parts.into_iter().flatten());
    MenuEntry::submenu("Setting", None, all.collect()).icon_in(Track::Setting(0, 0).look())
}

fn add_setting(work: Work, object: astra_engine_client::scene::ObjectId, part: &str, key: &str) {
    let Some(i) = work.actor(object) else { return };
    let Some(value) = work.value(object, part, key) else {
        return;
    };
    let time = work.sheet.time.get_untracked();
    let mut j = 0;
    work.edit("", |reel| {
        let all = &mut reel.actors[i].settings;
        let known = all.iter().position(|s| s.part == part && s.key == key);
        j = known.unwrap_or_else(|| {
            all.push(Setting {
                part: part.into(),
                key: key.into(),
                keys: Vec::new(),
            });
            all.len() - 1
        });
        let value = all[j].at(time).unwrap_or(value);
        edit::set_value(&mut all[j].keys, time, value);
    });
    work.choose_one(&Track::Setting(i, j), edit::mark(time));
}

/// An entry for each file, that begins now.
fn files<A: Fn(Work) + 'static>(
    work: Work,
    endings: &[&str],
    add: impl Fn(String, f32, f32) -> A,
) -> Vec<MenuEntry> {
    let time = work.sheet.time.get_untracked();
    let long = work.open.with(|d| edit::room(&d.0, time, 2.0));
    let files = work.desk.files(endings);
    if files.is_empty() {
        let none = MenuEntry::item("There are no such files in the project", None, |_| {});
        return vec![none.disabled(true)];
    }
    let entry = |file: String| {
        let act = add(file.clone(), time, long);
        MenuEntry::item(file, None, move |_| act(work))
    };
    files.into_iter().map(entry).collect()
}
