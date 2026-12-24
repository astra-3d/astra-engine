---
title: "Scripts"
description: "What objects do, written in Rust."
---

# Scripts

A script is a part that you write yourself. It belongs to an object, and the engine calls it at certain times.

## The first one

Click the button with the Rust sign in the project panel, or **Add a part**, **New script…** in the inspector. The editor writes the file and opens it in your own editor for code, which you choose in **Edit**, **Open scripts with**.

```rust
use astra_engine_client::prelude::*;

script! {
    /// Turns around the upright axis.
    pub struct Spin {
        /// How far it turns in a second.
        #[range(-360.0..=360.0)]
        #[unit("°")]
        speed: f32 = 90.0,
    }
}

impl Script for Spin {
    fn fixed_update(&mut self, me: &mut Me) {
        me.turn(Vec3::Y * self.speed * me.delta());
    }
}
```

Save it, and the editor takes over the change after some seconds. If there is a mistake, the console says where, and the editor goes on with the version before.

## Fields

The inspector shows every field with its description. `range` limits a number and `unit` is written behind it. The value after `=` is the default, which every object can change.

A field without a default is only for the script itself, and the inspector does not show it.

| Type | In the inspector |
|---|---|
| `f32` | A number |
| `i32`, `u32` | A whole number |
| `bool` | A switch |
| `String` | Text |
| `Vec3`, `Vec2` | Three numbers, or two |
| `Hue` | A colour |
| `RangeInclusive<f32>`, `<i32>` or `<u32>`, as in `1.0..=3.0` | From where to where. `me.random_in(self.pause.clone())` takes any number out of it |
| `Curve`, `Gradient` | [Points of a curve, or colours](#curves) |
| `Ease` | How something begins and ends, [to choose from](#later-again-and-again-and-little-by-little) |
| `Target` | Another object of the scene |
| `Pattern` | The file of an object, for `me.spawn_pattern(&self.monster, place)` |
| `ScenePath` | A scene of the project, for `me.open_scene(&self.next.0)` |
| `ModelPath`, and `SoundPath` with the [sound](sound.md) gem | A file of the project |
| Your own, from `choices!` | A list to choose from |
| `Vec` of any of these, but not of ranges | [As many as one wants](#lists-and-groups) |
| Your own, from `group!` | [Several settings together](#lists-and-groups) |

For a list to choose from, declare the values:

```rust
use astra_engine_client::prelude::*;

choices! {
    /// What a guard does.
    pub enum Duty {
        StandStill,
        WalkAbout,
    }
}

script! {
    /// Stands in the way.
    pub struct Guard {
        /// What it does first.
        duty: Duty = Duty::WalkAbout,
    }
}

impl Script for Guard {}
```

### Lists and groups

A `Vec` is a list. In the inspector, **+** adds one more, and the menu of each moves or removes it. A range and a unit are those of every item.

`group!` puts settings together that belong to each other. Every field in it needs a value:

```rust
use astra_engine_client::prelude::*;

group! {
    /// Something that can be in a chest.
    pub struct Loot {
        /// What it is.
        what: Pattern = Pattern::NONE,
        /// How often it is in there.
        #[range(0.0..=1.0)]
        chance: f32 = 0.5,
    }
}

script! {
    /// Throws out what is inside when somebody comes.
    pub struct Chest {
        /// What can be inside.
        loot: Vec<Loot> = vec![],
        /// Where it lands, seen from the chest.
        places: Vec<Vec3> = vec![Vec3::X, Vec3::Z],
    }
}

impl Script for Chest {
    fn on_trigger_enter(&mut self, me: &mut Me, _: Entity) {
        let here = me.position();
        for (loot, place) in self.loot.iter().zip(&self.places) {
            if me.chance(loot.chance) {
                me.spawn_pattern(&loot.what, here + *place);
            }
        }
    }
}
```

Groups can have lists in them, and lists groups.

### Curves

A `Curve` is a number that depends on another one, set by a few points. A `Gradient` does the same with colours, from 0 to 1:

```rust
use astra_engine_client::prelude::*;

script! {
    /// Hurts less from far away.
    pub struct Gun {
        /// How much it hurts after so many metres.
        harm: Curve = Curve::new(&[(0.0, 50.0), (10.0, 40.0), (30.0, 0.0)]),
        /// What it looks like from cold to hot.
        glow: Gradient = Gradient::new(&[(0.0, Hue::hex(0x333333)), (1.0, Hue::hex(0xFF4400))]),
        heat: f32,
    }
}

impl Gun {
    fn harm_to(&self, me: &Me, enemy: Entity) -> f32 {
        self.harm.at(me.distance_to(enemy))
    }
}

impl Script for Gun {
    fn update(&mut self, me: &mut Me) {
        self.heat = (self.heat - me.delta()).max(0.0);
        me.set("shape", "color", self.glow.at(self.heat));
    }
}
```

A curve goes softly through all points and never beyond them. Before the first and after the last it stays as it is there. The inspector shows the points as a list.

## Settings that look after themselves

A range keeps one number within its limits. For everything else there is `on_edit`. The editor calls it when somebody changes a setting of the script, or puts the script on an object. No game has to run:

```rust
use astra_engine_client::prelude::*;

choices! {
    /// How the light feels.
    pub enum Mood {
        Warm,
        Cold,
    }
}

script! {
    /// A light with a mood.
    pub struct Lantern {
        mood: Mood = Mood::Warm,
        /// How strong it is at least.
        least: f32 = 3.0,
        /// How strong it is at most.
        most: f32 = 5.0,
    }
}

impl Script for Lantern {
    fn on_edit(&mut self, object: &mut Edited) {
        // Never the wrong way around.
        self.most = self.most.max(self.least);
        // And the light shows the mood at once.
        let color = match self.mood {
            Mood::Warm => Hue::hex(0xFFD28C),
            Mood::Cold => Hue::hex(0x9CCBFF),
        };
        object.set("light", "color", color);
    }
}
```

- What it sets is in the inspector and is saved with the scene. One undo takes it back together with your change.
- `object` is the object itself: `has("light")` says whether it has a part, `setting` reads one of its settings, and `set` changes it. The keys are in [Parts](parts.md). Other objects are out of reach.
- Only settings are kept, and no fields without a value.
- It is not called when a scene is opened, when somebody changes another part of the object, or in the game. `me.set` in a running game calls `on_settings_changed`.

The lantern in `scenes/toys.ascene` of the example project works like this.

## Times

All of them are optional.

| Function | When |
|---|---|
| `awake` | Once, before the `start` of all scripts that came at the same time |
| `start` | Once, before all others |
| `update` | In every frame. For what is seen, and for keys that were just pressed |
| `late_update` | In every frame, after everything has moved. For cameras |
| `fixed_update` | In every tick, always after the same time. For everything that moves |
| `on_collision_enter`, `on_collision_stay`, `on_collision_exit` | It begins to touch something solid, goes on, or stops |
| `on_trigger_enter`, `on_trigger_stay`, `on_trigger_exit` | Something comes into a trigger, stays there, or leaves it |
| `on_bump` | It is a character and walks against something |
| `on_joint_break` | What held it to something else broke |
| `on_mouse_enter`, `on_mouse_over`, `on_mouse_exit` | The pointer comes over it, stays, or goes away. It needs a collider, as for the next ones |
| `on_mouse_down`, `on_mouse_drag`, `on_mouse_up` | The left button is pressed over it, held, and let go anywhere |
| `on_mouse_click` | The button is pressed and let go over it |
| `on_mouse_right_click`, `on_mouse_middle_click` | The same with the other buttons |
| `on_mouse_scroll` | The wheel turns over it, or a touchpad scrolls. More than 0 is away from the player |
| `on_visible` | Its shape comes into the picture or leaves it |
| `on_children_changed`, `on_parent_changed` | Something comes into it or goes, or it goes into something else |
| `on_settings_changed` | Somebody changes its settings while it runs |
| `on_edit` | Somebody changes its settings in the editor, [also while no game runs](#settings-that-look-after-themselves) |
| `on_focus` | The player goes to another window or comes back |
| `on_pause` | The editor holds the game, or it goes on |
| `on_quit` | The game ends, before the first script goes |
| `on_enable`, `on_disable` | Its updates go on after they [rested](#letting-a-script-rest), or begin to rest |
| `on_sketch` | In the editor, to [draw lines](#seeing-what-a-script-does), also while the game does not run |
| `on_destroy` | It goes away, or the game ends |

A function that a script does not have costs nothing.

## For those who know Unity

Most names are the same, only written in another way: `OnCollisionStay` is `on_collision_stay`. These are different:

| In Unity | Here |
|---|---|
| `enabled` | `me.set_running::<Self>(false)` and `me.is_running::<Self>()`, see [Letting a script rest](#letting-a-script-rest) |
| `OnEnable`, `OnDisable` | `on_enable`, `on_disable`, but only when it goes on or rests. At its beginning and end there are `start` and `on_destroy` |
| `Invoke`, `InvokeRepeating` | `me.after`, `me.every` |
| `CancelInvoke`, `StopCoroutine`, `IsInvoking` | `me.cancel(timer)`, `me.is_waiting(timer)` |
| `CancelInvoke()`, `StopAllCoroutines` | `me.cancel_all::<Self>()` |
| `StartCoroutine` | [`me.steps`](#one-thing-after-the-other), or only `me.over` for what takes a while and `me.after` for what comes later |
| `WaitForSeconds`, `WaitForSecondsRealtime`, `WaitUntil`, `yield return null` | `it.wait`, `it.wait_real`, `it.until`, `it.next_frame` in such steps |
| `print` | `me.print("text")` |
| `PlayerPrefs`, and saving with code of your own | [`save`, `saved`](#keeping-things-for-the-next-time), and [`save_game`](#saved-games) for the whole game |
| `SceneManager.LoadSceneAsync`, `DontDestroyOnLoad`, `LoadSceneMode.Additive` | `load_scene`, `keep`, `add_scene`: [From scene to scene](#from-scene-to-scene) |
| `tag`, `CompareTag`, `FindGameObjectsWithTag` | The part **Tags**, `has_tag`, `tagged`: [Finding others](#finding-others) |
| `GetComponent<Other>().Method()` | `me.other(object).ask(..)`, see [Scripts that talk to each other](#scripts-that-talk-to-each-other) |
| `GetComponentInParent`, `GetComponentsInChildren` | `bearer::<Other>()`, `all_inside::<Other>()` |
| `AddComponent`, `new GameObject()` | `add::<Other>()`, `create("Name", place)` |
| Pools of objects | Not needed: [making and removing](#making-new-things) is quick |
| `ScriptableObject` | The file of an object with a script of settings, and [`me.data`](#reading-without-making) |
| `AnimationCurve`, `Gradient` | [`Curve`, `Gradient`](#curves) |
| `Vector3.SmoothDamp`, `Mathf.SmoothDamp`, `DeltaAngle` | [`Spring`](#following-softly), `turn_between` |
| `Random.InitState`, `insideUnitSphere`, `Mathf.PerlinNoise` | `me.set_seed`, `me.dice().in_ball(1.0)`, `noise`: [Chance](#chance) |
| `Reset` | The values in `script!` are the defaults |
| `OnValidate` | [`on_edit`](#settings-that-look-after-themselves) in the editor, and `on_settings_changed` in the running game. Ranges are kept by themselves |
| `OnMouseUpAsButton` | `on_mouse_click` |
| `OnControllerColliderHit` | `on_bump` |
| `OnBecameVisible`, `OnBecameInvisible` | `on_visible` with true or false |
| `OnTransformChildrenChanged`, `OnTransformParentChanged` | `on_children_changed`, `on_parent_changed` |
| `OnApplicationFocus`, `OnApplicationPause`, `OnApplicationQuit` | `on_focus`, `on_pause`, `on_quit` |
| `OnDrawGizmos` | `on_sketch` |
| `OnDrawGizmosSelected` | `on_sketch` with `if me.is_selected()` |
| `OnGUI`, `OnRectTransformDimensionsChange` | The [interface](interface.md) is made of objects, which fit themselves to their place |
| `OnAnimatorIK`, `OnAnimatorMove` | `reach`, `look_with_head` and `animation_travel` of [animation](animation.md), from `fixed_update` |
| `OnParticleSystemStopped` | Listen to `EffectEnded` of the effects gem |
| `OnCollisionEnter2D` and the like | There is no physics in two dimensions |
| `OnPreRender`, `OnPostRender`, `OnRenderImage` and the like | A gem adds a pass to the render graph |

## What a script can do

`me` is the object and the way to everything else. [Its page](../api/ae-script/me.md) has all functions. Some of them:

```rust
use astra_engine_client::prelude::*;

script! {
    /// Leaves a copy of another object behind when somebody presses a key.
    pub struct Dropper {
        /// The name of the object that is copied.
        of: String = "Crate".into(),
    }
}

impl Script for Dropper {
    fn update(&mut self, me: &mut Me) {
        if me.key_pressed(KeyCode::KeyE) {
            let here = me.position();
            me.spawn(&self.of, here + Vec3::Y * 2.0);
        }
    }
}
```

- `me.other(entity)` is another object, with the same functions.
- `me.target(self.door)` is the object that was chosen for a field `door: Target = Target::NONE`. It stays right when that object gets another name.
- `me.find("Name")` looks for an object by its name. Do it in `start` and keep the result.
- `me.print("text")` writes a line into the console, with the name of the object.
- `me.get::<C>()` and `me.get_mut::<C>()` reach the components of the engine.

## Making new things

An object can have [a file of its own](editor.md#many-of-the-same). A script makes as many of it as it likes, in every scene:

```rust
use astra_engine_client::prelude::*;

script! {
    /// Lets monsters come out, one after the other.
    pub struct Nest {
        /// What comes out.
        monster: Pattern = Pattern::NONE,
        /// How long it takes until the next one.
        #[range(0.1..=60.0)]
        #[unit("s")]
        pause: f32 = 2.0,
    }
}

impl Script for Nest {
    fn start(&mut self, me: &mut Me) {
        me.every(self.pause, |nest: &mut Self, me| {
            let here = me.position();
            if let Some(monster) = me.spawn_pattern(&nest.monster, here) {
                me.other(monster).turn(Vec3::Y * 90.0);
            }
        });
    }
}
```

The file is read once, when the first one is made. Making and removing is quick: something of two objects with a shape, a light and a script takes 3 µs from its beginning to its end on an Apple M4, so 100 shots in a tick are no trouble, and nobody has to keep old ones to use them again.

`me.create("Name", place)` makes an object with nothing on it. `add::<Spin>()` puts a script on an object, and `add_part("light")` any other part:

```rust
use astra_engine_client::prelude::*;

/// A lamp from nothing.
fn make_lamp(me: &mut Me, place: Vec3) -> Entity {
    let lamp = me.create("Lamp", place);
    let mut other = me.other(lamp);
    other.add_part("light");
    other.set("light", "strength", 5.0);
    lamp
}
```

### Reading without making

`me.data::<Item>(&self.item)` gives the settings of the script `Item` in the file of an object, without making that object. A shop can show what a sword costs while there is no sword yet:

```rust
use astra_engine_client::prelude::*;

script! {
    /// Something that can be bought.
    pub struct Item {
        /// What it is called in the shop.
        title: String = "Sword".into(),
        /// What it costs.
        price: u32 = 10,
    }
}

impl Script for Item {}

script! {
    /// Sells things.
    pub struct Shop {
        /// What there is.
        goods: Vec<Pattern> = vec![],
    }
}

impl Script for Shop {
    fn start(&mut self, me: &mut Me) {
        for good in &self.goods {
            if let Some(item) = me.data::<Item>(good) {
                log::info!("{} for {}", item.title, item.price);
            }
        }
    }
}
```

This is also the way for values that many objects share, such as how strong all goblins are: an object with nothing but a script of settings, in a file of its own.

## Finding others

| Function | What it finds |
|---|---|
| `me.target(self.door)` | The object that was chosen in the inspector |
| `me.tagged("enemy")` | All with a word in their part **Tags** |
| `me.nearest_tagged("enemy", 20.0)` | The nearest of them |
| `me.all::<Monster>()`, `me.nearest::<Monster>(20.0)`, `me.all_near::<Monster>(20.0)` | Those with a script |
| `me.other(hit).bearer::<Monster>()` | Who has a script: what was hit, or what it is inside of |
| `me.child("Hand")`, `me.all_inside::<Lamp>()` | What is inside of it |
| `me.find("Name")` | The first with a name. It looks at all objects, so do it once |

The part **Tags** has any number of words, such as `enemy` and `can burn`. `has_tag`, `add_tag` and `remove_tag` ask for them and change them while the game runs.

## Later, again and again, and little by little

```rust
use astra_engine_client::prelude::*;

script! {
    /// Opens, waits, and closes again.
    pub struct Lift {
        /// How high it goes.
        #[unit("m")]
        height: f32 = 3.0,
        bottom: Vec3,
    }
}

impl Lift {
    fn rise(&mut self, me: &mut Me) {
        // `part` goes from 0 to 1 in two seconds, and `ease` lets it begin and end gently.
        me.over(2.0, |lift: &mut Self, me, part| {
            me.set_position(lift.bottom + Vec3::Y * lift.height * ease(part));
        });
    }
}

impl Script for Lift {
    fn start(&mut self, me: &mut Me) {
        self.bottom = me.position();
        me.after(1.0, Self::rise);
        me.every(0.5, |_: &mut Self, me| {
            let is_lit = me.chance(0.8);
            me.set("light", "strength", if is_lit { 3.0 } else { 0.2 });
        });
    }
}
```

`Ease` has other ways than gently, such as `Overshoot`, `Swing` and `Bounce`. As a field, `way: Ease = Ease::Bounce`, it is chosen in the inspector, and `self.way.at(part)` is used in place of `ease(part)`.

All three give a `Timer`, which `me.cancel(timer)` stops. They end by themselves when the object or its script goes. If you know Unity: they do what `Invoke` does.

`scenes/ways.ascene` of the example project shows all ways of `Ease` side by side, with colours from a `Gradient` and sizes from a `Curve`. While it plays, F5 saves the game and F9 goes back to that.

## Following softly

For something that follows a goal which moves itself, take a `Spring`. It is the same at any number of frames:

```rust
use astra_engine_client::prelude::*;

script! {
    /// Flies behind somebody.
    pub struct Companion {
        /// Who that is.
        friend: Target = Target::NONE,
        /// How long it takes to catch up.
        #[unit("s")]
        delay: f32 = 0.6,
        place: Spring<Vec3>,
    }
}

impl Script for Companion {
    fn start(&mut self, me: &mut Me) {
        self.place = Spring::new(me.position());
    }

    fn update(&mut self, me: &mut Me) {
        let Some(friend) = me.target(self.friend) else {
            return;
        };
        let goal = me.other(friend).position() + Vec3::new(1.0, 2.0, 0.0);
        // It shakes a little, as if there was wind.
        let wind = noise(goal * 0.5, 1) * 0.2;
        let place = self.place.follow(goal, self.delay, me.delta());
        me.set_position(place + Vec3::Y * wind);
    }
}
```

`follow` never goes too far. `swing(goal, 2.0, 0.2, me.delta())` swings around the goal, here twice in each second. Both work with `f32`, `Vec2` and `Vec3`, and adding something to `self.place.speed` is a push. `turn_between(from, to)` is the short way between two angles, and `pulse(me.time(), 0.5)` comes and goes between 0 and 1.

## Chance

`me.random_in(1.0..=2.0)`, `me.random_whole(1..=6)`, `me.chance(0.3)` and `me.pick(&list)` are for every day. `me.dice()` has more. A `Dice` of its own always goes the same way from the same seed, such as for a level that is made from its number:

```rust
use astra_engine_client::prelude::*;

/// What is in a chest: gold ten times as often as a sword.
fn treasure(level: u64) -> &'static str {
    let mut dice = Dice::new(level);
    let all = [("gold", 10.0), ("sword", 1.0)];
    dice.pick_by(&all, |(_, weight)| *weight).map_or("nothing", |(name, _)| name)
}

/// The way through a cave, always the same for the same level.
fn cave(level: u64) -> Vec<Vec3> {
    let mut dice = Dice::new(level);
    let mut places: Vec<Vec3> = (0..20).map(|_| dice.in_circle(50.0)).collect();
    dice.shuffle(&mut places);
    for place in &mut places {
        // Hills of twenty metres, up to three metres high.
        place.y = noise(*place / 20.0, level) * 3.0;
    }
    places
}
```

With `#[saved] dice: Dice` a saved game goes on with the same chance.

## One thing after the other

For something longer, such as a door that waits, opens, waits again and closes, write down the steps. They are ordinary Rust, with loops, conditions and variables. Every wait has `.await` behind it, and the game goes on in the meantime:

```rust
use astra_engine_client::prelude::*;

/// Somebody has the key.
#[derive(Clone)]
pub struct Unlocked;

script! {
    /// Waits for a key, and lets everybody through three times.
    pub struct Gate {
        /// How high it goes.
        #[unit("m")]
        height: f32 = 3.0,
        closed: Vec3,
    }
}

impl Gate {
    /// Steps can be split into functions.
    async fn go_to(it: Steps<Self>, height: f32) {
        let start = it.act(|_, me| me.position()).await;
        it.over(1.0, move |gate, me, part| {
            let end = gate.closed + Vec3::Y * height;
            me.set_position(start.lerp(end, ease(part)));
        })
        .await;
    }
}

impl Script for Gate {
    fn start(&mut self, me: &mut Me) {
        self.closed = me.position();
        me.steps(|it: Steps<Self>| async move {
            it.hear::<Unlocked>().await;
            let height = it.act(|gate, _| gate.height).await;
            for _ in 0..3 {
                Self::go_to(it.clone(), height).await;
                it.wait(5.0).await;
                Self::go_to(it.clone(), 0.0).await;
                it.wait(1.0).await;
            }
            it.act(|_, me| me.print("Now it stays closed.")).await;
        });
    }
}
```

| Step | What it waits for |
|---|---|
| `it.act(..)` | Nothing. It does something with the script and `me`, at once, and gives back what you return |
| `it.wait(2.0)` | Seconds of the game, which stand still while it is paused |
| `it.wait_real(2.0)` | Seconds of a clock, also in a pause. For menus |
| `it.until(..)` | Something is true. It is asked in every tick |
| `it.over(1.0, ..)` | It has called your function in every frame for that long, with a part from 0 to 1 |
| `it.hear::<Knock>()` | Somebody [sends](#scripts-that-talk-to-each-other) a `Knock` to the object or to all. It gives a copy, so the type needs `Clone` |
| `it.hear_within::<Knock>(3.0)` | The same, but after 3 seconds it gives up with `None` |
| `it.work(..)` | Another thread has calculated something long, such as a map |
| `it.next_tick()`, `it.next_frame()` | The next tick or frame |

- Between two steps the script is free, and others can use it. So steps reach the fields of the script only inside of `it.act` and the others, and never keep them.
- Write `move` before a function that uses a variable from the steps, such as `move |gate, me| ..`.
- They begin when the function that called `me.steps` is done. As the others, they give a `Timer`: `me.cancel(timer)` stops them, `me.is_waiting(timer)` says whether they still go on, and they end when the script goes.
- One script can have many at once. To wait for others, use `it.until(move |_, me| !me.is_waiting(timer))`.

Those that wait cost nothing, however many there are. 10,000 that ask with `until` in every tick take 0.7 ms on an Apple M4.

## Scripts that talk to each other

Any type of your own can be a message. Who sends it need not know who listens.

```rust
use ae_gem_physics::Physical;
use astra_engine_client::prelude::*;

/// Something hurts.
pub struct Damage(pub f32);

script! {
    /// Can be hurt.
    pub struct Health {
        /// How much it stands.
        #[range(1.0..=1000.0)]
        life: f32 = 100.0,
    }
}

impl Script for Health {
    fn start(&mut self, me: &mut Me) {
        me.listen(|health: &mut Self, me, damage: &Damage| {
            health.life -= damage.0;
            if health.life <= 0.0 {
                me.destroy();
            }
        });
    }
}

script! {
    /// Shoots at what is under the pointer.
    pub struct Gun {
        /// How much a shot hurts.
        #[range(0.0..=1000.0)]
        damage: f32 = 25.0,
    }
}

impl Script for Gun {
    fn update(&mut self, me: &mut Me) {
        if me.button_pressed(MouseButton::Left)
            && let Some(hit) = me.pointed(200.0)
        {
            me.send(hit.entity, Damage(self.damage));
        }
    }
}
```

`me.send_all(..)` tells everybody, such as that the game is won.

To get an answer at once, ask a script directly. `ask` gives nothing if the object has no such script:

```rust
use astra_engine_client::prelude::*;

script! {
    /// Opens for those who have enough coins.
    pub struct Shop {
        price: u32 = 5,
    }
}

impl Script for Shop {}

impl Shop {
    fn buy(&mut self, me: &mut Me, coins: u32) -> bool {
        let is_enough = coins >= self.price;
        me.print(if is_enough { "Thank you!" } else { "Come back later." });
        is_enough
    }
}

script! {
    /// Buys whatever it walks into.
    pub struct Buyer {
        coins: u32 = 10,
    }
}

impl Script for Buyer {
    fn on_trigger_enter(&mut self, me: &mut Me, other: Entity) {
        let coins = self.coins;
        let sold = me.other(other).ask(|shop: &mut Shop, me| shop.buy(me, coins));
        if sold == Some(true) {
            me.print("I have it.");
        }
    }
}
```

## More that is good to know

| For | Functions |
|---|---|
| Things that take a while | [`steps`](#one-thing-after-the-other), `after`, `every`, `over` |
| What the player does | [`pressed`, `held`, `released`](#what-the-player-does) for controls with names, `steer` to walk, `from_camera` to turn that as the camera sees it, and `key_pressed` or `button_pressed` for certain keys |
| Finding others | [`tagged("enemy")`, `all::<Coin>()`, `nearest::<Enemy>(20.0)`](#finding-others), `parent`, `children`, `child("Hand")` |
| Picking things up | `me.other(sword).set_parent(Some(hand))`, and `None` to let go |
| Looks | `hide`, `show`, and `set` for everything that the inspector shows. The keys are in [Parts](parts.md) |
| Turning parts off | `turn_off("light")`, `turn_on("light")`. A script that is turned off this way goes and begins anew. To keep what it knows, [let it rest](#letting-a-script-rest) |
| Moving | `move_towards`, `turn_towards`, `look_at`, `distance_to` |
| [Chance](#chance) | `random_in(1.0..=2.0)`, `random_whole(1..=6)`, `chance(0.3)`, `pick(&list)` |
| The game | `set_game_speed(0.0)` to pause, [`open_scene("scenes/cave.ascene")`, `restart_scene`](#from-scene-to-scene), `quit` |

`scenes/hunt.ascene` of the example project is a small game that uses most of this: find five coins, and do not get caught.

Gems have more functions: [physics](physics.md) for speeds, pushes, walking and rays, the [interface](interface.md) for texts, buttons and menus, [animation](animation.md) for characters that move, [sound](sound.md), [films](films.md), and [materials](materials.md).

## Seeing what a script does

`me.draw_line(from, to, Hue::hex(0xFFCC00), 0.0)` and `me.draw_ball(middle, radius, color, seconds)` draw lines in the editor. There are also `draw_box`, `draw_arrow` and `draw_path`. The last number is how many seconds they stay, and 0 is only for now.

Do it in `on_sketch`. Then the lines are over the game while it runs, and over the scene while you edit it:

```rust
use astra_engine_client::prelude::*;

script! {
    /// Watches what is around it.
    pub struct Watcher {
        /// How far it sees.
        #[unit("m")]
        sight: f32 = 6.0,
    }
}

impl Script for Watcher {
    fn on_sketch(&self, me: &Me) {
        me.draw_ball(me.position(), self.sight, Hue::hex(0xFFCC00), 0.0);
        if me.is_selected() {
            // More, but only for the one that is selected.
            me.draw_line(me.position(), me.position() + Vec3::Y * 3.0, Hue::hex(0xFFFFFF), 0.0);
        }
    }
}
```

Change `sight` in the inspector, and the ball grows with it.

- While you edit, the game does not run, so `start` was not called. Only what the inspector shows has its values.
- `on_sketch` can look at everything and change nothing. That is why it has `&self` and `&Me`.
- `me.is_selected()` is only true in the scene. In the running game it is always false.
- The lines are also seen through walls. The pencil above the scene and the game turns them off.
- Players of the finished game never see them, and their computers never run `on_sketch`.

## Letting a script rest

`me.set_running::<Self>(false)` lets a script rest, and `true` lets it go on. It keeps all that it knows. It works for other objects and other scripts too:

```rust
use astra_engine_client::prelude::*;

script! {
    /// Goes up all the time. A click lets it rest for three seconds.
    pub struct Balloon {
        #[unit("m/s")]
        speed: f32 = 0.5,
    }
}

impl Script for Balloon {
    fn fixed_update(&mut self, me: &mut Me) {
        me.walk(Vec3::Y * self.speed);
    }

    fn on_mouse_click(&mut self, me: &mut Me) {
        me.set_running::<Self>(false);
        me.after(3.0, |_: &mut Self, me| me.set_running::<Self>(true));
    }
}
```

| While it rests | |
|---|---|
| Waits | `update`, `late_update`, `fixed_update`, `crowd_update`, `on_sketch` |
| Goes on | Touches, the mouse, messages, timers and all other functions, so that it can wake itself |

For another object, say which script: `me.other(guard).set_running::<Guard>(false)`. It happens once the script that asks has done what it does now. The script that rests hears it with `on_disable`, and with `on_enable` when it goes on. A script that rests is not saved as resting in the scene.

`scenes/toys.ascene` of the example project has all of this: click a toy to hold it, turn the wheel over it to change its size, click it with the right button to undo that, pull the crate with the mouse, and walk against the wall. Select the crate before you press Play to see how far it can go.

## When a script fails

A script that takes something that is not there, such as `list[7]` of five things, stops the game. The console names the script, its function and the object. In the editor only the game stops, and nothing of the scene is lost.

That is right while you make a game. For the finished one, let only the script itself stop:

```rust
use astra_engine_client::prelude::*;

fn finished(app: &mut App) {
    app.insert_resource(Failing::Rests);
}
```

Then it does nothing any more, with all its timers, and everything else goes on. Others that `ask` it get `None`. A mistake in [steps](#one-thing-after-the-other) that is not inside of `act` only ends these steps.

## What the player does

Scripts ask for a control by its name, and not for a key:

```rust
use astra_engine_client::prelude::*;

script! {
    /// Walks and jumps.
    pub struct Walks {
        /// How fast.
        #[unit("m/s")]
        speed: f32 = 4.0,
    }
}

impl Script for Walks {
    fn update(&mut self, me: &mut Me) {
        let fast = if me.held("Run") { 2.0 } else { 1.0 };
        me.walk(me.steer() * self.speed * fast * me.delta());
        if me.pressed("Jump") {
            me.walk(Vec3::Y);
        }
    }
}
```

The panel **Controls** says what each is done with: keys, mouse buttons, and the buttons and sticks of any gamepad. A new project has `Ahead`, `Back`, `Left`, `Right`, `Jump`, `Run`, `Fire`, `Use` and `Menu`. Add your own there. They are in `controls.json` in the project, which belongs to the finished game too.

`me.steer()` is made of `Ahead`, `Back`, `Left` and `Right`. `me.strength("Ahead")` says how far something is pressed, as sticks and triggers can be pressed a little.

Players can choose for themselves. `me.ask_for_control("Jump")` waits for the next thing that they press, and keeps it for the next time. What had that key before gets the old one. Until then `me.asked_control()` has the name, for a text such as "Press a key". `me.control_names()` lists all of them for a menu, `me.control_text("Jump")` says what it is done with now, on the device that was used last, and `me.reset_controls()` goes back to those of the game.

## Looking around in the first person

`me.lock_pointer(true)` hides the pointer and holds it, and from then on the mouse only looks around. `me.look_input()` says how far, in degrees, and it knows the right stick of a gamepad too:

```rust
use astra_engine_client::prelude::*;

script! {
    /// Turns the camera with the mouse.
    pub struct Eyes {
        look: Vec3,
    }
}

impl Script for Eyes {
    fn start(&mut self, me: &mut Me) {
        me.lock_pointer(true);
    }

    fn update(&mut self, me: &mut Me) {
        self.look += me.look_input();
        self.look.y = self.look.y.clamp(-89.0, 89.0);
        let [right, up] = [self.look.x, self.look.y].map(f32::to_radians);
        me.set_rotation(Quat::from_rotation_y(-right) * Quat::from_rotation_x(up));
    }
}
```

Give the pointer back with `me.lock_pointer(false)` when a menu opens. While it is locked, what is pointed at is in the middle of the picture, so `me.pointed(200.0)` is what a shot would hit. In the editor, click into the game to begin, and Escape always gives the mouse back.

`scenes/range.ascene` of the example project is a whole one: walk, jump, and shoot at piles of boxes.

## Keeping things for the next time

`me.save("best", &points)` keeps a value until the game runs again, and `me.saved("best")` gives it back:

```rust
use astra_engine_client::prelude::*;

/// Shown when the game is over. True if nobody was better so far.
fn is_best(me: &mut Me, points: u32) -> bool {
    let best: u32 = me.saved("best").unwrap_or(0);
    if points > best {
        me.save("best", &points);
    }
    points > best
}
```

Numbers, texts and lists can be kept, and types of your own that have `Serialize` and `Deserialize` of the crate `serde`. `me.forget("best")` takes it away.

All values are in one file, `save.json`, in the folder that the system has for data of programs, under the name of the program. It is written in the background, at most once in a second, and once more at the end. In the editor it is `.astra/save.json` in the project, so playing there does not change what the finished game has kept. For a file of your own, use `app.insert_resource(Saves::at("path"))`.

## Saved games

`me.save_game("Slot 1", "Chapter 3")` saves the whole game, and `me.load_game("Slot 1")` goes on with it. The engine knows by itself which objects are gone, where the others are, which ones were made, how their parts are set, and all settings of the scripts. Only fields without a value need a word, `#[saved]`:

```rust
use astra_engine_client::prelude::*;

script! {
    /// Gives its gold once.
    pub struct Chest {
        /// How much is in it.
        gold: u32 = 10,
        #[saved]
        is_open: bool,
        // Not saved, as it is found again at each start.
        lid: Option<Entity>,
    }
}

impl Script for Chest {
    fn start(&mut self, me: &mut Me) {
        self.lid = me.child("Lid");
        if !me.is_resumed() {
            // Only in a new game, as a saved one has the mouse already.
            me.spawn("Mouse", me.position());
        }
    }

    fn on_mouse_click(&mut self, me: &mut Me) {
        if !self.is_open {
            self.is_open = true;
            me.save_game("Slot 1", "The chest is open");
        }
    }
}
```

- When a game is loaded, all scripts begin anew with their saved values, so `start` is called again. `me.is_resumed()` says that the object comes from a saved game.
- Steps and timers are not saved. Begin them in `start`, and let a saved field say how far they were.
- `#[saved]` works with numbers, texts, `Vec3`, lists, `Option`, `States`, types of `choices!` and `group!`, and your own with `Serialize` and `Deserialize`. An `Entity` is only a number of this one run: use a `Target`, or find it again.
- How fast something of the physics flies is not saved. It begins at rest.
- When you change a scene later, old saved games get the change, as only what is different from the scene is saved.

`me.remember("chapter", &3)` keeps a value in all scenes of this game, and `me.remembered("chapter")` gives it back. It is in saved games too. `me.save` is for what belongs to the player, such as how loud it is. A menu does the rest:

| For | Function |
|---|---|
| A list to choose from | `me.saved_games()`, the newest first, each with `name`, `about`, `scene` and `when()` |
| To take one away | `me.delete_game("Slot 1")` |
| To begin a new game | `me.new_game("scenes/first.ascene")`, which forgets what was remembered and kept |
| A sign that it was saved | Listen to `GameSaved` |

The files are in the folder `games` beside `save.json`. They are written in the background. On an Apple M4 the game stands still for 7 ms to save 10,000 objects that have changed among 20,000, and for 40 ms to load them.

## From scene to scene

`me.open_scene("scenes/cave.ascene")` shows another scene, and `me.restart_scene()` begins this one again. For large scenes, read them first while the game goes on. This door does it, and shows how far it is:

```rust
use astra_engine_client::prelude::*;

script! {
    /// Leads to another scene.
    pub struct Exit {
        /// Where it goes.
        next: ScenePath = ScenePath::NONE,
    }
}

impl Script for Exit {
    fn on_trigger_enter(&mut self, me: &mut Me, _: Entity) {
        let next = self.next.0.clone();
        me.steps(|it: Steps<Self>| async move {
            if it.load_scene(&next).await {
                it.act(move |_, me| me.open_scene(&next)).await;
            }
        });
    }

    fn update(&mut self, me: &mut Me) {
        // A number from 0 to 1, for a bar.
        if let Some(part) = me.scene_loaded(&self.next.0) {
            me.print(format!("{:.0} %", part * 100.0));
        }
    }
}
```

Without steps, `me.load_scene(path)` begins to read, and `me.open_scene(path)` then opens it as soon as it is there.

### What stays

When another scene opens, everything of the old one goes. `me.keep()` lets an object stay, with all that is inside of it, such as the hero or music:

```rust
use astra_engine_client::prelude::*;

script! {
    /// The hero, who goes through all scenes.
    pub struct Hero {
        coins: u32,
    }
}

impl Script for Hero {
    fn start(&mut self, me: &mut Me) {
        if !me.keep() {
            // One is here already, and this one goes.
            return;
        }
        me.listen(|_: &mut Self, me, _: &SceneOpened| {
            // Every scene has something with the tag "entrance".
            if let Some(entrance) = me.tagged("entrance").first() {
                let there = me.other(*entrance).position();
                me.set_position(there);
            }
        });
    }
}
```

If the hero stands in the first scene and somebody comes back there, there would be two. So of each name only the first one is kept: `keep` destroys the other, and says `false`.

### Several scenes at once

`me.add_scene("scenes/cellar.ascene", place)` puts a scene into the one that is there, with its middle at that place. It gives an object that stands for all of it: `me.other(cellar).destroy()` takes it away again. Read it with `load_scene` before, and nobody notices. In this way a large world can come and go in pieces around the player. The cameras and the sun of an added scene are left out.

## Many objects

Scripts are made for ease and are still quick: 10,000 that move something in every tick take about 1.4 ms on an Apple M4, and scripts that wait for a timer or a message cost almost nothing. So let things that need not be done all the time happen with `me.every(0.2, ..)`, such as looking for the player.

For thousands that do something in every tick, write `crowd_update` in place of `fixed_update`. All scripts of that kind then run at the same time, on all cores: 10,000 take 0.4 ms, and 50,000 take 1.8 ms.

```rust
use astra_engine_client::prelude::*;

script! {
    /// A player, from whom fish swim away.
    pub struct Diver {}
}
impl Script for Diver {}

script! {
    /// Swims with the others, and away from divers.
    pub struct Fish {
        /// How fast it swims.
        #[unit("m/s")]
        speed: f32 = 2.0,
        way: Vec3,
    }
}

impl Script for Fish {
    fn crowd_update(&mut self, me: &mut One) {
        // Not too near to each other.
        let mut away = Vec3::ZERO;
        me.each_near(1.0, |_, way| away -= way);
        if let Some(diver) = me.nearest::<Diver>(5.0) {
            away -= me.way_to(diver).unwrap_or_default();
        }
        self.way = (self.way + away * 0.1 + me.forward() * 0.1).normalize_or_zero();
        me.look_along(self.way);
        me.walk(self.way * self.speed * me.delta());
    }
}
```

Because all run at the same time, there are three rules, and the compiler sees to them:

- `One` can look at everything, but sees it as it was before this tick.
- It can change only itself: its place, its own fields, and its components with `me.put(..)`.
- Everything else waits until all have run: `me.later(|me| me.destroy())` gives the ordinary `me`, one after the other. This is for what is rare.

A script can have both functions, and timers and messages as well. The gem for physics has `PhysicalOne` with `go`, `velocity` and `ray` for crowds, and the one for navigation has `TravelsOne` with `go_to` and `go_after`.

## On a server

The same scripts and scenes run on a server, which has no window and no graphics card. There, take everything from `astra_engine` in place of `astra_engine_client`:

```rust
use ae_gem_physics::PhysicsGem;
use astra_engine::prelude::*;
use astra_engine::scene::SceneFileGem;

script! {
    /// Goes up and down.
    pub struct Lift {
        #[unit("m")]
        height: f32 = 4.0,
    }
}

impl Script for Lift {
    fn fixed_update(&mut self, me: &mut Me) {
        let share = (me.time() as f32 * 0.5).sin() * 0.5 + 0.5;
        me.set_position(me.position().with_y(share * self.height));
    }
}

fn server() -> App {
    let mut app = App::new();
    app.add_gem(SceneFileGem::open("scenes/town.ascene"))
        .add_gem(PhysicsGem)
        .add_script::<Lift>();
    app
}
```

A script that both sides use belongs in a crate that depends on `astra-engine` only. Some things are different on a server:

- It has ticks and no frames. `start`, `fixed_update`, `crowd_update`, touches, timers and messages run, and `update` and `late_update` do not. So rules belong in `fixed_update`, and what is only for the eye in `update`.
- Nobody presses anything there. `me.pressed("Jump")` is always false. What players do comes over the network, as [`ae-gem-replication`](../api/ae-gem-replication/index.md) describes.
- Sounds, the interface and animations are for clients only. Let the rules say with `me.send_all(..)` what has happened, and another script of the client play the sound for it.
- Scenes do not travel by themselves. Both sides open the same file, and the game says which things the server sends to the players.

## A game that uses all of it

`scenes/siege.ascene` in the example project is a small game: monsters come in waves, find their way round the walls, and are shot. Open it in the editor and press Play.

| Script | Shows |
|---|---|
| `monster.rs` | `crowd_update`, finding a way, and hurting others with `me.later` |
| `bolt.rs` | A ray in a crowd, for what flies fast |
| `defender.rs` | Controls with names, and a pattern that is made for each shot |
| `siege.rs` | A list of groups for the waves, texts, and a best result that is kept |

`crates/ae-editor/tests/siege.rs` plays it, also as a server would.
