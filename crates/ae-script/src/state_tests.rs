//! States in a small game.

use ae_app::App;
use ae_ecs::prelude::*;
use ae_scene::{Part, SceneFile, SceneFileGem, Shown, show};

use crate::{
    AddScript, Me, Notes, One, Script, State, Stateful, StatefulOne, States, script, states,
};

states! {
    /// How it feels.
    #[derive(Default)]
    pub enum Mood {
        /// Nothing goes on.
        #[default]
        Calm,
        Fight {
            Chase,
            Strike { Swing, Rest },
            Block,
        },
        Flee
    }
}

script! {
    /// Fights, and writes it down.
    struct Fighter {
        mood: States<Mood>,
        told: Vec<String>,
        ticks: u32,
    }
}

impl Stateful for Fighter {
    type State = Mood;

    fn states(&mut self) -> &mut States<Mood> {
        &mut self.mood
    }

    fn enter(&mut self, state: Mood, _: &mut Me<'_>) {
        self.told.push(format!("+{}", state.name()));
    }

    fn during(&mut self, state: Mood, _: &mut Me<'_>) -> Option<Mood> {
        self.told.push(state.name().to_lowercase());
        match (self.ticks, state) {
            // The outer one is asked first.
            (2, Mood::Calm) => Some(Mood::Fight),
            (3, Mood::Chase) => Some(Mood::Strike),
            // It is there already, so nothing happens.
            (4, Mood::Swing) => Some(Mood::Fight),
            (5, Mood::Swing) => Some(Mood::Rest),
            (6, Mood::Fight) => Some(Mood::Flee),
            (6, _) => unreachable!("the outer one has decided"),
            _ => None,
        }
    }

    fn leave(&mut self, state: Mood, _: &mut Me<'_>) {
        self.told.push(format!("-{}", state.name()));
    }
}

impl Script for Fighter {
    fn fixed_update(&mut self, me: &mut Me<'_>) {
        self.ticks += 1;
        self.told.push(self.ticks.to_string());
        if self.ticks == 8 {
            self.mood.go(Mood::Block);
        }
        self.run_states(me);
    }
}

script! {
    /// Blinks, as one of many.
    struct Blinks {
        mood: States<Mood>,
        changes: u32,
    }
}

impl StatefulOne for Blinks {
    type State = Mood;

    fn states(&mut self) -> &mut States<Mood> {
        &mut self.mood
    }

    fn during(&mut self, state: Mood, _: &mut One<'_>) -> Option<Mood> {
        let is_over = self.mood.seconds_in(state) > 0.09;
        match state {
            Mood::Calm if is_over => Some(Mood::Flee),
            Mood::Flee if is_over => Some(Mood::Calm),
            _ => None,
        }
    }

    fn leave(&mut self, _: Mood, _: &mut One<'_>) {
        self.changes += 1;
    }
}

impl Script for Blinks {
    fn crowd_update(&mut self, me: &mut One<'_>) {
        self.run_states(me);
    }
}

fn game(script: &str, count: usize) -> (App, Vec<Entity>) {
    let mut app = App::new();
    app.add_gem(SceneFileGem::default())
        .add_script::<Fighter>()
        .add_script::<Blinks>()
        .insert_resource(crate::Saves::nowhere())
        .init_resource::<Notes>();
    app.build().unwrap();
    let mut scene = SceneFile::default();
    let ids: Vec<_> = (0..count)
        .map(|_| scene.add("Somebody", None, vec![Part::new(script)]))
        .collect();
    show(app.world_mut(), &scene, std::path::Path::new("."));
    let shown = app.world().resource::<Shown>();
    let all = ids.iter().map(|id| shown.entity(*id).unwrap()).collect();
    (app, all)
}

#[test]
fn states_are_entered_and_left_in_order() {
    assert_eq!(Mood::default(), Mood::Calm);
    assert_eq!(Mood::ALL.len(), 8);
    let (mut app, all) = game("Fighter", 1);
    app.world_mut().resource_mut::<Notes>().watch(all.clone());
    app.run_ticks(9).unwrap();
    let mut me = Me::new(app.world_mut(), all[0], true);
    let fighter = me.script::<Fighter>().unwrap();
    let should = "1 +Calm 2 calm -Calm +Fight +Chase \
        3 fight chase -Chase +Strike +Swing 4 fight strike swing \
        5 fight strike swing -Swing +Rest \
        6 fight -Rest -Strike -Fight +Flee 7 flee \
        8 -Flee +Fight +Block 9 fight block";
    assert_eq!(fighter.told.join(" "), should);
    let mood = fighter.mood;
    assert!(mood.is_in(Mood::Fight) && !mood.is_in(Mood::Strike));
    assert_eq!((mood.now(), mood.before()), (Mood::Block, Some(Mood::Flee)));
    assert!(mood.seconds() > 0.0 && mood.seconds_in(Mood::Calm) == 0.0);
    let notes = app.world().resource::<Notes>().of(all[0]);
    assert!(notes[0].1.starts_with("Fight / Block, 0."), "{notes:?}");
    assert_eq!(notes[1], ("before".into(), "Flee".into()));
    // Nobody else is listened to.
    app.world_mut().resource_mut::<Notes>().watch(vec![]);
    app.run_ticks(1).unwrap();
    assert!(app.world().resource::<Notes>().of(all[0]).is_empty());
}

#[test]
fn a_crowd_has_states_too() {
    let (mut app, all) = game("Blinks", 1000);
    app.run_ticks(40).unwrap();
    for entity in all {
        let mut me = Me::new(app.world_mut(), entity, true);
        let script = me.script::<Blinks>().unwrap();
        assert!(script.changes >= 4, "{}", script.changes);
    }
}
