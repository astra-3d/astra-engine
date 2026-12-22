//! The application from the outside, as a project uses it.

use std::time::Duration;

use ae_app::*;
use ae_core::time::TickRate;
use ae_ecs::prelude::*;

#[derive(Resource, Default, Debug, PartialEq, Eq, Clone)]
struct Trace(Vec<&'static str>);

#[derive(Component)]
struct Spawned;

fn first(mut trace: ResMut<Trace>, mut commands: Commands) {
    trace.0.push("first");
    commands.spawn(Spawned);
}

fn second(mut trace: ResMut<Trace>, spawned: Query<&Spawned>) {
    // Commands of `first` are applied by now, because this system runs after it.
    assert!(!spawned.is_empty());
    trace.0.push("second");
}

fn never(mut trace: ResMut<Trace>) {
    trace.0.push("never");
}

fn exclusive(world: &mut World) {
    world.resource_mut::<Trace>().0.push("exclusive");
}

fn sleepy() {
    std::thread::sleep(Duration::from_millis(5));
}

struct FirstGem;
impl Gem for FirstGem {
    fn info(&self) -> GemInfo {
        GemInfo {
            name: "first",
            version: "1",
        }
    }
    fn build(&self, app: &mut App) {
        app.init_resource::<Trace>().add_systems(FixedUpdate, first);
    }
}

/// Orders itself after a system of another gem, and uses every kind of system.
struct SecondGem;
impl Gem for SecondGem {
    fn info(&self) -> GemInfo {
        GemInfo {
            name: "second",
            version: "1",
        }
    }
    fn requires(&self, needs: &mut Requirements) {
        needs.gem::<FirstGem>();
    }
    fn build(&self, app: &mut App) {
        app.add_systems(
            FixedUpdate,
            (
                second.after(first),
                ApplyDeferred,
                never.run_if(|| false),
                exclusive,
                sleepy,
            )
                .chain(),
        );
    }
}

fn app(timed: bool) -> App {
    let mut app = App::new();
    app.add_gem(SecondGem).add_gem(FirstGem).time_gems(timed);
    app
}

#[test]
fn timing_gems_does_not_change_what_systems_do() {
    let expected = ["first", "second", "exclusive"].repeat(3);
    for timed in [false, true] {
        let mut app = app(timed);
        app.run_ticks(3).unwrap();
        assert_eq!(app.world().resource::<Trace>().0, expected, "timed {timed}");
        assert_eq!(app.world().get_resource::<GemTimes>().is_some(), timed);
    }
}

#[test]
fn time_goes_to_the_gem_that_spent_it() {
    let mut app = app(true);
    app.add_systems(FixedUpdate, sleepy);
    app.run_ticks(3).unwrap();
    let times: Vec<_> = app.world().resource::<GemTimes>().iter().collect();
    assert_eq!((times[0].0.name, times[1].0.name), ("first", "second"));
    assert!(times[1].1 >= Duration::from_millis(15), "{times:?}");
    assert!(times[0].1 < Duration::from_millis(5), "{times:?}");
}

/// Each region will be an application of its own, built from the same gems.
#[test]
fn applications_are_independent_and_run_on_any_thread() {
    let mut apps = [app(true), app(false)];
    std::thread::scope(|scope| {
        for (app, ticks) in apps.iter_mut().zip([2, 5]) {
            scope.spawn(move || app.run_ticks(ticks).unwrap());
        }
    });
    let ticks = apps.map(|app| app.world().resource::<TickTime>().tick);
    assert_eq!(ticks, [2, 5]);
}

#[test]
fn a_missing_gem_stops_the_application_before_it_starts() {
    let mut app = App::new();
    app.add_gem(SecondGem);
    let errors = app.run_ticks(1).unwrap_err();
    assert_eq!(errors.missing.len(), 1);
}

struct Nesting;
impl Gem for Nesting {
    fn info(&self) -> GemInfo {
        gem_info!()
    }
    fn build(&self, app: &mut App) {
        app.add_gem(FirstGem);
    }
}

#[test]
fn a_gem_cannot_add_gems_while_it_is_built() {
    let mut app = App::new();
    app.add_gem(Nesting);
    let errors = app.build().unwrap_err();
    assert_eq!(errors.added_while_building.len(), 1);
}

#[test]
fn startup_runs_once_and_a_system_can_end_the_run() {
    #[derive(Resource, Default)]
    struct Starts(u32);

    let mut app = App::new();
    app.init_resource::<Starts>()
        .set_tick_rate(TickRate::new(1_000).unwrap())
        .add_systems(Startup, |mut starts: ResMut<Starts>| starts.0 += 1)
        .add_systems(
            FixedUpdate,
            |time: Res<TickTime>, mut exit: ResMut<ExitRequest>| {
                if time.tick == 3 {
                    exit.exit(AppExit::ERROR);
                    exit.exit(AppExit::Success);
                }
            },
        );
    assert_eq!(app.run(), AppExit::ERROR);
    assert_eq!(app.world().resource::<TickTime>().tick, 3);
    assert_eq!(app.world().resource::<Starts>().0, 1);
}

#[test]
fn a_system_can_spread_over_threads() {
    #[derive(Component)]
    struct Number(u32);

    let mut app = App::new();
    app.world_mut().spawn_batch((0..10_000).map(Number));
    app.add_systems(FixedUpdate, |mut numbers: Query<&mut Number>| {
        numbers.par_iter_mut().for_each(|mut n| n.0 += 1);
    });
    app.run_ticks(2).unwrap();
    let mut query = app.world_mut().query::<&Number>();
    let sum: u32 = query.iter(app.world()).map(|n| n.0).sum();
    assert_eq!(sum, (0..10_000).sum::<u32>() + 20_000);
}

#[test]
fn a_frame_runs_the_ticks_that_are_due_and_then_draws() {
    fn note(what: &'static str) -> impl FnMut(ResMut<Trace>) {
        move |mut trace| trace.0.push(what)
    }

    let mut app = App::new();
    app.init_resource::<Trace>()
        .add_systems(Render, note("render"))
        .add_systems(Update, note("update"))
        .add_systems(FixedUpdate, note("tick"))
        .add_systems(FixedLast, note("tick end"))
        // A runner that plays three frames of 40 ms at 20 ticks per second.
        .set_runner(|app| {
            for _ in 0..3 {
                assert_eq!(app.frame(Duration::from_millis(40)), None);
            }
            AppExit::ERROR
        });
    assert_eq!(app.run(), AppExit::ERROR);
    let expected = ["update", "render", "tick", "tick end", "update", "render"];
    assert_eq!(app.world().resource::<Trace>().0[..6], expected);
    let time = app.world().resource::<FrameTime>();
    assert_eq!(time.frame, 3);
    assert!((time.fraction - 0.4).abs() < 1e-6, "{time:?}");
}
