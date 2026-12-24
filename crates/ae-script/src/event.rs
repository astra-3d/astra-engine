//! What scripts are told besides their times: about the pointer, their family, whether they are
//! seen, and the application.

use std::marker::PhantomData;

use ae_ecs::change_detection::Tick;
use ae_ecs::prelude::*;
use ae_input::{Input, MouseButton};
use ae_look::{Watched, Watching};
use ae_scene::{Inside, Regrouped};

use crate::run::{Live, call};
use crate::touch::{Bumps, Touching, upwards};
use crate::{Collision, Script, Sketch};

/// Something that a script is told.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Event {
    MouseEnter,
    MouseOver,
    MouseExit,
    MouseDown,
    MouseDrag,
    MouseUp,
    MouseClick,
    MouseRightClick,
    MouseMiddleClick,
    MouseScroll(f32),
    Visible(bool),
    Focus(bool),
    Pause(bool),
    Quit,
    /// When it was. What a script finds at its start is nothing new to it.
    Children(Tick),
    Parent(Tick),
    CollisionStay(Entity),
    TriggerStay(Entity),
    Bump(Collision),
    Sketch,
}

impl Event {
    fn name(self) -> &'static str {
        match self {
            Self::MouseEnter => "on_mouse_enter",
            Self::MouseOver => "on_mouse_over",
            Self::MouseExit => "on_mouse_exit",
            Self::MouseDown => "on_mouse_down",
            Self::MouseDrag => "on_mouse_drag",
            Self::MouseUp => "on_mouse_up",
            Self::MouseClick => "on_mouse_click",
            Self::MouseRightClick => "on_mouse_right_click",
            Self::MouseMiddleClick => "on_mouse_middle_click",
            Self::MouseScroll(_) => "on_mouse_scroll",
            Self::Visible(_) => "on_visible",
            Self::Focus(_) => "on_focus",
            Self::Pause(_) => "on_pause",
            Self::Quit => "on_quit",
            Self::Children(_) => "on_children_changed",
            Self::Parent(_) => "on_parent_changed",
            Self::CollisionStay(_) => "on_collision_stay",
            Self::TriggerStay(_) => "on_trigger_stay",
            Self::Bump(_) => "on_bump",
            Self::Sketch => "on_sketch",
        }
    }

    /// Its place among those that a kind does not use.
    fn bit(self) -> u32 {
        1 << match self {
            Self::MouseEnter => 0,
            Self::MouseOver => 1,
            Self::MouseExit => 2,
            Self::MouseDown => 3,
            Self::MouseDrag => 4,
            Self::MouseUp => 5,
            Self::MouseClick => 6,
            Self::Visible(_) => 7,
            Self::Focus(_) => 8,
            Self::Pause(_) => 9,
            Self::Quit => 10,
            Self::Children(_) => 11,
            Self::Parent(_) => 12,
            Self::CollisionStay(_) => 13,
            Self::TriggerStay(_) => 14,
            Self::Bump(_) => 15,
            Self::Sketch => 16,
            Self::MouseRightClick => 17,
            Self::MouseMiddleClick => 18,
            Self::MouseScroll(_) => 19,
        }
    }
}

/// The events for which a kind of script has no function, so that nobody calls it for them again.
#[derive(Resource)]
pub(crate) struct Unused<S>(u32, PhantomData<fn() -> S>);

impl<S> Default for Unused<S> {
    fn default() -> Self {
        Self(0, PhantomData)
    }
}

fn uses<S: Script>(world: &World, event: Event) -> bool {
    let unused = world.get_resource::<Unused<S>>();
    unused.is_none_or(|u| u.0 & event.bit() == 0)
}

fn send<S: Script>(world: &mut World, entity: Entity, event: Event) {
    let Some(live) = world.get::<Live<S>>(entity).filter(|l| l.is_started) else {
        return;
    };
    if let Event::Children(at) | Event::Parent(at) = event
        && !at.is_newer_than(live.since, world.read_change_tick())
    {
        return;
    }
    let is_tick = matches!(
        event,
        Event::CollisionStay(_) | Event::TriggerStay(_) | Event::Bump(_)
    );
    let is_unused = call::<S>(world, entity, is_tick, event.name(), |s, me| match event {
        Event::MouseEnter => s.on_mouse_enter(me),
        Event::MouseOver => s.on_mouse_over(me),
        Event::MouseExit => s.on_mouse_exit(me),
        Event::MouseDown => s.on_mouse_down(me),
        Event::MouseDrag => s.on_mouse_drag(me),
        Event::MouseUp => s.on_mouse_up(me),
        Event::MouseClick => s.on_mouse_click(me),
        Event::MouseRightClick => s.on_mouse_right_click(me),
        Event::MouseMiddleClick => s.on_mouse_middle_click(me),
        Event::MouseScroll(lines) => s.on_mouse_scroll(me, lines),
        Event::Visible(is) => s.on_visible(me, is),
        Event::Focus(has) => s.on_focus(me, has),
        Event::Pause(is) => s.on_pause(me, is),
        Event::Quit => s.on_quit(me),
        Event::Children(_) => s.on_children_changed(me),
        Event::Parent(_) => s.on_parent_changed(me),
        Event::CollisionStay(other) => s.on_collision_stay(me, other),
        Event::TriggerStay(other) => s.on_trigger_stay(me, other),
        Event::Bump(hit) => s.on_bump(me, &hit),
        // It has a way of its own.
        Event::Sketch => {}
    });
    if is_unused {
        world.get_resource_or_init::<Unused<S>>().0 |= event.bit();
        if matches!(event, Event::Visible(_)) {
            for entity in started::<S>(world) {
                unwatch::<S>(world, entity);
            }
        }
    }
}

fn started<S: Script>(world: &mut World) -> Vec<Entity> {
    let mut all = world.query::<(Entity, &Live<S>)>();
    let all = all.iter(world).filter(|(_, live)| live.is_started);
    all.map(|(entity, _)| entity).collect()
}

/// Tells all scripts of a kind.
pub(crate) fn send_all<S: Script>(world: &mut World, event: Event) {
    if !uses::<S>(world, event) {
        return;
    }
    for entity in started::<S>(world) {
        if !uses::<S>(world, event) {
            return;
        }
        send::<S>(world, entity, event);
    }
}

pub(crate) fn suspend<S: Script>(world: &mut World) {
    send_all::<S>(world, Event::Pause(true));
}

pub(crate) fn resume<S: Script>(world: &mut World) {
    send_all::<S>(world, Event::Pause(false));
}

pub(crate) fn quit<S: Script>(world: &mut World) {
    send_all::<S>(world, Event::Quit);
}

/// What is under the pointer: the nearest thing with a collider. Whoever knows where things are,
/// such as physics, sets it in each frame before [`Answers`](crate::Answers).
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pointed(pub Option<Entity>);

/// What happened in this frame, and to whom. Without an entity it is for everybody.
#[derive(Resource, Default)]
pub(crate) struct Events(Vec<(Option<Entity>, Event)>);

/// What the pointer did in the last frame.
#[derive(Default)]
pub(crate) struct Mouse {
    /// What was under it, with everything that this is inside of.
    over: Vec<Entity>,
    /// Where the button went down.
    held: Vec<Entity>,
    /// The same for the right and the middle one.
    others: [Vec<Entity>; 2],
    lacks_focus: bool,
}

type NewInside = QueryState<(Entity, Ref<'static, Inside>), Changed<Inside>>;
type NewSight = QueryState<(Entity, Ref<'static, Watched>), Changed<Watched>>;

/// Finds out what has happened since the last frame.
pub(crate) fn gather(
    world: &mut World,
    inside: &mut NewInside,
    seen: &mut NewSight,
    mut mouse: Local<Mouse>,
) {
    let mut events = std::mem::take(&mut world.resource_mut::<Events>().0);
    events.clear();

    let input = world.resource::<Input>();
    if mouse.lacks_focus == input.has_focus() {
        mouse.lacks_focus = !input.has_focus();
        events.push((None, Event::Focus(input.has_focus())));
    }
    if let Some(mut regrouped) = world.get_resource_mut::<Regrouped>() {
        let all = std::mem::take(&mut regrouped.0);
        let all = all.into_iter();
        events.extend(all.map(|(entity, at)| (Some(entity), Event::Parent(at))));
    }
    let all = inside.iter(world);
    events.extend(all.map(|(e, inside)| (Some(e), Event::Children(inside.last_changed()))));
    for (entity, watched) in seen.iter(world) {
        // Nobody has looked at a new one yet.
        if watched.is_seen || !watched.is_added() {
            events.push((Some(entity), Event::Visible(watched.is_seen)));
        }
    }

    let pointed = world.get_resource::<Pointed>().and_then(|p| p.0);
    let over: Vec<Entity> = pointed
        .into_iter()
        .flat_map(|entity| upwards(world, entity))
        .collect();
    let mut tell = |all: &[Entity], event| {
        events.extend(all.iter().map(|entity| (Some(*entity), event)));
    };
    let without = |all: &[Entity], others: &[Entity]| -> Vec<Entity> {
        let all = all.iter().filter(|e| !others.contains(e));
        all.copied().collect()
    };
    tell(&without(&mouse.over, &over), Event::MouseExit);
    tell(&without(&over, &mouse.over), Event::MouseEnter);
    tell(&over, Event::MouseOver);
    let input = world.resource::<Input>();
    if input.button_just_pressed(MouseButton::Left) && !input.is_covered() {
        tell(&over, Event::MouseDown);
        mouse.held.clone_from(&over);
    }
    if input.button(MouseButton::Left) {
        tell(&mouse.held, Event::MouseDrag);
    } else {
        tell(&mouse.held, Event::MouseUp);
        let clicked = mouse.held.iter().filter(|e| over.contains(e));
        tell(&clicked.copied().collect::<Vec<_>>(), Event::MouseClick);
        mouse.held.clear();
    }
    let others = [
        (MouseButton::Right, Event::MouseRightClick),
        (MouseButton::Middle, Event::MouseMiddleClick),
    ];
    for ((button, event), held) in others.into_iter().zip(&mut mouse.others) {
        if input.button_just_pressed(button) && !input.is_covered() {
            held.clone_from(&over);
        }
        if !input.button(button) {
            held.retain(|e| over.contains(e));
            tell(held, event);
            held.clear();
        }
    }
    let lines = input.scroll()[1];
    if lines != 0.0 && !input.is_covered() {
        tell(&over, Event::MouseScroll(lines));
    }
    mouse.over = over;
    world.resource_mut::<Events>().0 = events;
}

/// Tells the scripts of one kind what happened in this frame.
pub(crate) fn hear<S: Script>(world: &mut World, mut own: Local<Vec<(Option<Entity>, Event)>>) {
    let all = world.resource::<Events>().0.iter().copied();
    own.extend(all.filter(|(entity, event)| {
        uses::<S>(world, *event) && entity.is_none_or(|e| world.get::<Live<S>>(e).is_some())
    }));
    for (entity, event) in own.drain(..) {
        match entity {
            Some(entity) => send::<S>(world, entity, event),
            None => send_all::<S>(world, event),
        }
    }
}

/// Tells the scripts of one kind what they still touch.
pub(crate) fn stay<S: Script>(world: &mut World, mut own: Local<Vec<(Entity, Event)>>) {
    let does = [
        Event::CollisionStay(Entity::PLACEHOLDER),
        Event::TriggerStay(Entity::PLACEHOLDER),
    ]
    .map(|event| uses::<S>(world, event));
    if does == [false; 2] {
        return;
    }
    let Some(touching) = world.get_resource::<Touching>() else {
        return;
    };
    let all = touching.lasting().filter(|(entity, _, is_trigger)| {
        does[usize::from(*is_trigger)] && world.get::<Live<S>>(*entity).is_some()
    });
    own.extend(all.map(|(entity, other, is_trigger)| {
        let event = if is_trigger {
            Event::TriggerStay(other)
        } else {
            Event::CollisionStay(other)
        };
        (entity, event)
    }));
    for (entity, event) in own.drain(..) {
        if uses::<S>(world, event) {
            send::<S>(world, entity, event);
        }
    }
}

/// Tells the scripts of one kind what their characters walk against.
pub(crate) fn bump<S: Script>(world: &mut World, mut own: Local<Vec<(Entity, Collision)>>) {
    let Some(bumps) = world.get_resource::<Bumps>() else {
        return;
    };
    let Some((_, first)) = bumps.0.first() else {
        return;
    };
    if !uses::<S>(world, Event::Bump(*first)) {
        return;
    }
    let all = bumps.0.iter().copied();
    own.extend(all.filter(|(entity, _)| world.get::<Live<S>>(*entity).is_some()));
    for (entity, hit) in own.drain(..) {
        if uses::<S>(world, Event::Bump(hit)) {
            send::<S>(world, entity, Event::Bump(hit));
        }
    }
}

/// Lets the scripts of one kind draw their lines, if somebody shows them.
pub(crate) fn sketch<S: Script>(world: &mut World) {
    if world.contains_resource::<Sketch>() {
        draw::<S>(world, |live| live.runs());
    }
}

/// The same in a scene that is only looked at, where no script has started.
pub(crate) fn sketch_still<S: Script>(world: &mut World) {
    draw::<S>(world, |_| true);
}

fn draw<S: Script>(world: &mut World, does: fn(&Live<S>) -> bool) {
    if !uses::<S>(world, Event::Sketch) {
        return;
    }
    let mut all = world.query::<(Entity, &Live<S>)>();
    let all = all.iter(world).filter(|(_, live)| does(live));
    for entity in all.map(|(entity, _)| entity).collect::<Vec<_>>() {
        if call::<S>(world, entity, false, "on_sketch", |s, me| s.on_sketch(me)) {
            world.get_resource_or_init::<Unused<S>>().0 |= Event::Sketch.bit();
            return;
        }
    }
}

/// How many scripts of an entity want to know whether it is seen.
#[derive(Component)]
struct Watchers(u32);

/// Asks the renderer, if there is one, to look whether an entity is in the picture.
pub(crate) fn watch<S: Script>(world: &mut World, entity: Entity) {
    if !world.contains_resource::<Watching>() || !uses::<S>(world, Event::Visible(true)) {
        return;
    }
    let Some(mut live) = world.get_mut::<Live<S>>(entity) else {
        return;
    };
    if std::mem::replace(&mut live.is_watching, true) {
        return;
    }
    if let Some(mut watchers) = world.get_mut::<Watchers>(entity) {
        watchers.0 += 1;
    } else {
        let new = (Watchers(1), Watched::default());
        world.entity_mut(entity).insert(new);
    }
}

pub(crate) fn unwatch<S: Script>(world: &mut World, entity: Entity) {
    let live = world.get_mut::<Live<S>>(entity);
    if !live.is_some_and(|mut l| std::mem::take(&mut l.is_watching)) {
        return;
    }
    let Some(mut watchers) = world.get_mut::<Watchers>(entity) else {
        return;
    };
    watchers.0 -= 1;
    if watchers.0 == 0 {
        world.entity_mut(entity).remove::<(Watchers, Watched)>();
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use ae_app::{App, AppExit, Resume, Suspend, Update};
    use ae_scene::{Part, SceneFile, SceneFileGem, Shown, Value, show};

    use super::*;
    use crate::{AddScript, Me, Meeting, Meetings, script};

    /// What was heard, by the name of the object.
    #[derive(Resource, Default)]
    struct Heard(Vec<String>);

    fn say(me: &mut Me<'_>, what: &str) {
        let text = format!("{} {what}", me.name());
        me.world().resource_mut::<Heard>().0.push(text);
    }

    script! {
        /// Hears everything.
        struct Ear {
            /// Something to set.
            size: f32 = 1.0,
        }
    }
    impl Script for Ear {
        fn awake(&mut self, me: &mut Me<'_>) {
            say(me, "awake");
        }
        fn start(&mut self, me: &mut Me<'_>) {
            say(me, "start");
        }
        fn on_collision_stay(&mut self, me: &mut Me<'_>, _: Entity) {
            say(me, "stay");
        }
        fn on_trigger_stay(&mut self, me: &mut Me<'_>, _: Entity) {
            say(me, "inside");
        }
        fn on_joint_break(&mut self, me: &mut Me<'_>) {
            say(me, "break");
        }
        fn on_mouse_enter(&mut self, me: &mut Me<'_>) {
            say(me, "enter");
        }
        fn on_mouse_exit(&mut self, me: &mut Me<'_>) {
            say(me, "exit");
        }
        fn on_mouse_down(&mut self, me: &mut Me<'_>) {
            say(me, "down");
        }
        fn on_mouse_drag(&mut self, me: &mut Me<'_>) {
            say(me, "drag");
        }
        fn on_mouse_up(&mut self, me: &mut Me<'_>) {
            say(me, "up");
        }
        fn on_mouse_click(&mut self, me: &mut Me<'_>) {
            say(me, "click");
        }
        fn on_mouse_right_click(&mut self, me: &mut Me<'_>) {
            say(me, "right");
        }
        fn on_mouse_middle_click(&mut self, me: &mut Me<'_>) {
            say(me, "middle");
        }
        fn on_mouse_scroll(&mut self, me: &mut Me<'_>, lines: f32) {
            say(me, &format!("scroll {lines}"));
        }
        fn on_visible(&mut self, me: &mut Me<'_>, is_visible: bool) {
            say(me, if is_visible { "seen" } else { "unseen" });
        }
        fn on_children_changed(&mut self, me: &mut Me<'_>) {
            let count = me.children().len();
            say(me, &format!("children {count}"));
        }
        fn on_parent_changed(&mut self, me: &mut Me<'_>) {
            say(me, "parent");
        }
        fn on_settings_changed(&mut self, me: &mut Me<'_>) {
            say(me, &format!("size {}", self.size));
        }
        fn on_focus(&mut self, me: &mut Me<'_>, has_focus: bool) {
            say(me, if has_focus { "focus" } else { "no focus" });
        }
        fn on_pause(&mut self, me: &mut Me<'_>, is_paused: bool) {
            say(me, if is_paused { "pause" } else { "go on" });
        }
        fn on_quit(&mut self, me: &mut Me<'_>) {
            say(me, "quit");
        }
        fn on_destroy(&mut self, me: &mut Me<'_>) {
            say(me, "destroy");
        }
    }

    script! {
        /// Hears nothing.
        struct Deaf {}
    }
    impl Script for Deaf {}

    /// A with B inside of it, and C, which also has the deaf script.
    fn game() -> (App, [Entity; 3]) {
        let mut app = App::new();
        app.add_gem(SceneFileGem::default());
        app.add_script::<Ear>().add_script::<Deaf>();
        app.init_resource::<Heard>().init_resource::<Watching>();
        app.init_resource::<Touching>();
        app.run_ticks(0).unwrap();
        let mut file = SceneFile::default();
        let ear = || Part::new("Ear");
        let a = file.add("A", None, vec![ear()]);
        let b = file.add("B", Some(a), vec![ear()]);
        let c = file.add("C", None, vec![ear(), Part::new("Deaf")]);
        show(app.world_mut(), &file, Path::new(""));
        let all = [a, b, c].map(|id| app.world().resource::<Shown>().entity(id).unwrap());
        (app, all)
    }

    fn heard(app: &mut App) -> Vec<String> {
        let mut all = std::mem::take(&mut app.world_mut().resource_mut::<Heard>().0);
        // The order of the objects is not promised, only that of each one.
        all.sort_by_key(|text| text.as_bytes()[0]);
        all
    }

    fn frame(app: &mut App) -> Vec<String> {
        app.world_mut().run_schedule(Update);
        app.world_mut().resource_mut::<Input>().end_frame();
        heard(app)
    }

    #[test]
    fn all_wake_before_one_starts_and_old_news_is_none() {
        let (mut app, _) = game();
        app.world_mut().run_schedule(Update);
        let all = std::mem::take(&mut app.world_mut().resource_mut::<Heard>().0);
        assert_eq!(all.len(), 6, "{all:?}");
        assert!(all[..3].iter().all(|t| t.ends_with("awake")));
        assert!(all[3..].iter().all(|t| t.ends_with("start")));
        assert!(frame(&mut app).is_empty());
    }

    #[test]
    fn the_mouse_is_heard_by_what_it_points_at_and_above() {
        let (mut app, [a, b, c]) = game();
        frame(&mut app);
        let point = |app: &mut App, at| app.insert_resource(Pointed(at)).world_mut().flush();
        let press = |app: &mut App, on| {
            let mut input = app.world_mut().resource_mut::<Input>();
            input.set_button(MouseButton::Left, on);
        };
        point(&mut app, Some(b));
        assert_eq!(frame(&mut app), ["A enter", "B enter"]);
        point(&mut app, Some(a));
        assert_eq!(frame(&mut app), ["B exit"]);
        press(&mut app, true);
        assert_eq!(frame(&mut app), ["A down", "A drag"]);
        // It is held somewhere else, and let go there.
        point(&mut app, Some(c));
        assert_eq!(frame(&mut app), ["A exit", "A drag", "C enter"]);
        press(&mut app, false);
        assert_eq!(frame(&mut app), ["A up"]);
        // Both in one frame.
        press(&mut app, true);
        press(&mut app, false);
        assert_eq!(frame(&mut app), ["C down", "C up", "C click"]);
        // The other buttons only click, and only where they were pressed.
        for (button, text) in [
            (MouseButton::Right, "right"),
            (MouseButton::Middle, "middle"),
        ] {
            let press = |app: &mut App, on| {
                let mut input = app.world_mut().resource_mut::<Input>();
                input.set_button(button, on);
            };
            press(&mut app, true);
            assert!(frame(&mut app).is_empty());
            press(&mut app, false);
            assert_eq!(frame(&mut app), [format!("C {text}")]);
            press(&mut app, true);
            frame(&mut app);
            point(&mut app, None);
            frame(&mut app);
            press(&mut app, false);
            assert!(frame(&mut app).is_empty());
            point(&mut app, Some(c));
            frame(&mut app);
        }
        let mut input = app.world_mut().resource_mut::<Input>();
        input.add_scroll([1.0, -2.0]);
        assert_eq!(frame(&mut app), ["C scroll -2"]);
        assert!(frame(&mut app).is_empty());
        // Something of the interface is in front.
        app.world_mut().resource_mut::<Input>().set_covered(true);
        press(&mut app, true);
        assert!(frame(&mut app).is_empty());
    }

    #[test]
    fn a_family_hears_who_comes_and_goes() {
        let (mut app, [_, b, c]) = game();
        frame(&mut app);
        assert!(Me::new(app.world_mut(), b, false).set_parent(Some(c)));
        assert_eq!(
            frame(&mut app),
            ["A children 0", "B parent", "C children 1"]
        );
        // The same again is nothing new.
        assert!(Me::new(app.world_mut(), b, false).set_parent(Some(c)));
        assert!(!frame(&mut app).contains(&"B parent".to_owned()));
        ae_scene::despawn(app.world_mut(), b);
        assert_eq!(frame(&mut app), ["B destroy", "C children 0"]);
    }

    #[test]
    fn settings_focus_pause_and_the_end_are_heard() {
        let (mut app, [a, b, _]) = game();
        frame(&mut app);
        for entity in [b, a] {
            app.world_mut().despawn(entity);
        }
        heard(&mut app);
        let c = app.world_mut().resource::<Shown>().file().objects()[2].id;
        let c = app.world().resource::<Shown>().entity(c).unwrap();
        assert!(Me::new(app.world_mut(), c, false).set("Ear", "size", Value::Number(3.0)));
        assert_eq!(heard(&mut app), ["C size 3"]);
        for has_focus in [false, true] {
            let mut input = app.world_mut().resource_mut::<Input>();
            input.set_focus(has_focus);
            let text = if has_focus { "C focus" } else { "C no focus" };
            assert_eq!(frame(&mut app), [text]);
        }
        app.world_mut().run_schedule(Suspend);
        app.world_mut().run_schedule(Resume);
        assert_eq!(heard(&mut app), ["C pause", "C go on"]);
        app.set_runner(|_| AppExit::Success);
        assert_eq!(app.run(), AppExit::Success);
        assert_eq!(heard(&mut app), ["C quit", "C destroy"]);
    }

    #[test]
    fn who_stays_is_told_once_in_each_later_tick() {
        let (mut app, [a, b, c]) = game();
        app.run_ticks(1).unwrap();
        heard(&mut app);
        let mut touching = app.world_mut().resource_mut::<Touching>();
        // B is a part of the body A, and both of its colliders touch C.
        touching.begin([b, c], [a, c], false);
        touching.begin([c, a], [c, a], false);
        app.run_ticks(1).unwrap();
        assert!(heard(&mut app).is_empty(), "it has only begun");
        app.world_mut().resource_mut::<Touching>().go_on();
        app.run_ticks(1).unwrap();
        assert_eq!(heard(&mut app), ["A stay", "B stay", "C stay"]);
        let mut touching = app.world_mut().resource_mut::<Touching>();
        assert_eq!(touching.end([c, b]), Some([c, a]));
        assert_eq!(touching.end([a, c]), Some([a, c]));
        assert_eq!(touching.end([a, c]), None);
        touching.begin([a, c], [a, c], true);
        touching.go_on();
        app.world_mut().resource_mut::<Meetings>().0 = vec![(c, Meeting::Broke)];
        app.run_ticks(1).unwrap();
        assert_eq!(heard(&mut app), ["A inside", "C break", "C inside"]);
    }

    script! {
        struct Draws {
            /// Where its line goes.
            way: ae_world::glam::Vec3 = ae_world::glam::Vec3::X,
        }
    }
    impl Script for Draws {
        fn on_sketch(&self, me: &Me<'_>) {
            let color = crate::Hue::hex(0xFF_FFFF);
            me.draw_line(me.position(), me.position() + self.way, color, 0.0);
        }
        fn update(&mut self, me: &mut Me<'_>) {
            say(me, "update");
        }
        fn fixed_update(&mut self, me: &mut Me<'_>) {
            say(me, "tick");
        }
        fn on_enable(&mut self, me: &mut Me<'_>) {
            say(me, "enable");
        }
        fn on_disable(&mut self, me: &mut Me<'_>) {
            say(me, "disable");
            // Its timers go on, so it can wake itself.
            me.after(0.2, |_: &mut Self, me| me.set_running::<Self>(true));
        }
    }

    /// The lengths of the lines that are there.
    fn lines(app: &App) -> Vec<f32> {
        let lines = app.world().resource::<Sketch>().lines();
        let long = lines.iter().map(|l| (l.ends[1] - l.ends[0]).length());
        long.collect()
    }

    #[test]
    fn lines_are_drawn_while_it_runs_and_while_it_is_edited() {
        let (mut app, [a, ..]) = game();
        app.add_script::<Draws>();
        ae_scene::add_part(app.world_mut(), a, Part::new("Draws"));
        crate::sketch_still(app.world_mut());
        assert!(!app.world().contains_resource::<Sketch>());
        app.init_resource::<Sketch>();
        // Nothing has started, and it is not started by that.
        for _ in 0..2 {
            crate::sketch_still(app.world_mut());
            assert_eq!(lines(&app), [1.0]);
        }
        assert!(heard(&mut app).is_empty());
        let long = Value::Vector([0.0, 3.0, 0.0]);
        assert!(Me::new(app.world_mut(), a, false).set("Draws", "way", long));
        crate::sketch_still(app.world_mut());
        assert_eq!(lines(&app), [3.0]);
        for _ in 0..2 {
            frame(&mut app);
            assert_eq!(lines(&app), [3.0]);
        }
    }

    #[test]
    fn a_script_rests_and_goes_on_where_it_was() {
        let (mut app, [a, b, _]) = game();
        app.add_script::<Draws>();
        app.init_resource::<Sketch>();
        ae_scene::add_part(app.world_mut(), a, Part::new("Draws"));
        app.run_ticks(1).unwrap();
        frame(&mut app);
        let mut me = Me::new(app.world_mut(), a, false);
        me.script::<Draws>().unwrap().way.x = 7.0;
        assert!(me.is_running::<Draws>());
        for _ in 0..2 {
            // The second time is nothing new.
            me.set_running::<Draws>(false);
        }
        assert!(!me.other(b).is_running::<Draws>(), "it has none");
        app.run_ticks(1).unwrap();
        frame(&mut app);
        let me = Me::new(app.world_mut(), a, false);
        assert!(!me.is_running::<Draws>());
        app.world_mut().resource_mut::<Heard>().0.clear();
        app.run_ticks(1).unwrap();
        assert!(frame(&mut app).is_empty() && lines(&app).is_empty());
        app.run_ticks(30).unwrap();
        let all = frame(&mut app);
        assert_eq!(all.iter().filter(|t| *t == "A enable").count(), 1);
        assert!(all.contains(&"A tick".into()) && all.contains(&"A update".into()));
        assert_eq!(lines(&app), [7.0], "it remembers");
    }

    #[test]
    fn only_those_who_listen_are_looked_at() {
        let (mut app, [a, b, c]) = game();
        frame(&mut app);
        assert!(frame(&mut app).is_empty(), "nobody has looked yet");
        for (is_seen, text) in [(true, "C seen"), (false, "C unseen")] {
            app.world_mut().get_mut::<Watched>(c).unwrap().is_seen = is_seen;
            assert_eq!(frame(&mut app), [text]);
        }
        // The deaf one does not count any more, and the other one still does.
        assert_eq!(app.world().get::<Watchers>(c).unwrap().0, 1);
        Me::new(app.world_mut(), c, false).turn_off("Ear");
        frame(&mut app);
        assert!(app.world().get::<Watched>(c).is_none());
        assert!(
            [a, b]
                .iter()
                .all(|e| app.world().get::<Watched>(*e).is_some())
        );
    }

    #[test]
    fn a_script_can_stop_all_of_its_timers() {
        let (mut app, [a, _, c]) = game();
        app.run_ticks(1).unwrap();
        heard(&mut app);
        for entity in [a, c] {
            let mut me = Me::new(app.world_mut(), entity, false);
            me.after(0.1, |_: &mut Ear, me| say(me, "after"));
            me.every(0.1, |_: &mut Ear, me| say(me, "every"));
        }
        Me::new(app.world_mut(), a, false).cancel_all::<Ear>();
        app.run_ticks(30).unwrap();
        let all = heard(&mut app);
        assert!(
            all.len() > 2 && all.iter().all(|t| t.starts_with('C')),
            "{all:?}"
        );
    }
}
