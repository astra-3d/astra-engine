//! What is set about the state that is selected, or about the layer if there is none.

use ae_editor::astra::reactive::untrack;
use ae_editor::astra::ui::Element;
use ae_editor::astra::widgets::{Dynamic, Flex, ScrollArea};
use ae_editor::kit::{self, icons};
use ae_gem_animation::{Does, Graph, GraphValue, Layer, Much, State, Test, Way};

use crate::edit;
use crate::fields::{bind, head, named, number, one_of, row, switch, text, title};
use crate::open::Open;
use crate::wires::{self, Arrow};

const FAR: [f64; 2] = [-10_000.0, 10_000.0];
const FIXED: &str = "A number";
const DOES: &[&str] = &[
    "Nothing",
    "One movement",
    "Mix by a value",
    "Mix by two values",
    "Choose by itself",
];

/// What the rows are made for. If only a number or a name changes, they stay.
#[derive(Clone, PartialEq)]
enum Shape {
    /// No graph is open.
    None,
    Layer(usize, usize, usize, String),
    State(usize, usize, String),
    Every(usize, String),
    Arrow(usize, Arrow, String),
}

fn shape(open: Open) -> Shape {
    let layer = open.layer.get();
    let chosen = open
        .chosen
        .with(|c| (c.len() == 1).then(|| c.first().copied()).flatten());
    let arrow = open.arrow.get();
    let names = open.values().join("\n");
    let motions = open
        .motions
        .with(|m| m.as_ref().map_or(0, |m| std::sync::Arc::as_ptr(m) as usize));
    open.graph.with(|g| {
        let Some(it) = g.layers.get(layer) else {
            return Shape::None;
        };
        let ways = |state: Option<usize>, to: Option<usize>| {
            let ways = ways_of(it, state, to).into_iter().map(|w| {
                let way = &it.ways[w];
                let tests: Vec<usize> = way.when.iter().map(edit::kind).collect();
                format!("{w} {} {tests:?} {}", way.to, way.after.is_some())
            });
            ways.collect::<Vec<_>>().join("\n")
        };
        match chosen {
            Some(wires::EVERY) => Shape::Every(layer, format!("{names}\n{}", ways(None, None))),
            Some(card) => {
                let state = wires::state(card).unwrap_or(0);
                let Some(at) = it.states.get(state) else {
                    return Shape::None;
                };
                let does = (does_index(&at.does), edit::motions_of(&at.does).len());
                let speed = matches!(at.speed, Much::Fixed(_));
                let all = format!(
                    "{motions} {does:?} {speed}\n{names}\n{}",
                    ways(Some(state), None)
                );
                Shape::State(layer, state, all)
            }
            None if arrow.is_some() => {
                let arrow = arrow.expect("it is there");
                Shape::Arrow(
                    layer,
                    arrow,
                    format!("{names}\n{}", ways(arrow.from, Some(arrow.to))),
                )
            }
            None => {
                let much = matches!(it.much, Much::Fixed(_));
                Shape::Layer(
                    layer,
                    g.values.len(),
                    g.layers.len(),
                    format!("{motions} {much}"),
                )
            }
        }
    })
}

/// The settings beside the graph.
pub fn side(open: Open) -> Element {
    let made = Dynamic::new(
        move || shape(open),
        move |shape| {
            let rows = untrack(|| match shape {
                Shape::None => Vec::new(),
                Shape::Layer(layer, values, layers, _) => {
                    layer_rows(open, *layer, *values, *layers)
                }
                Shape::State(layer, state, _) => state_rows(open, *layer, *state),
                Shape::Every(layer, _) => {
                    let mut rows = vec![title("Every state", [])];
                    rows.extend(way_rows(open, *layer, None, None));
                    rows
                }
                Shape::Arrow(layer, arrow, _) => {
                    let mut rows = vec![arrow_head(open, *layer, *arrow)];
                    rows.extend(way_rows(open, *layer, arrow.from, Some(arrow.to)));
                    rows
                }
            });
            Flex::column().with(rows)
        },
    );
    ScrollArea::new().with(made)
}

fn layer_of(g: &Graph, layer: usize) -> Option<&Layer> {
    g.layers.get(layer)
}

fn layer_rows(open: Open, layer: usize, values: usize, layers: usize) -> Vec<Element> {
    let mut remove = Vec::new();
    if layers > 1 {
        remove.push(kit::button(icons::TRASH, "Remove the layer", move |_| {
            open.edit("", |g| {
                g.layers.remove(layer);
            });
        }));
    }
    let name = move || {
        let joint = open
            .graph
            .with(|g| layer_of(g, layer).map(|l| l.joint.clone()));
        (layer_name(layer, &joint.unwrap_or_default()), kit::TITLE)
    };
    let mut rows = vec![head(name, remove)];
    if layer > 0 {
        let joints = open.motions.with(|m| {
            let joints = m.iter().flat_map(|m| &m.joints).map(|j| j.name.clone());
            [String::new()].into_iter().chain(joints).collect()
        });
        rows.extend(named(
            "Moves",
            one_of(
                open,
                "The joint that the layer moves",
                joints,
                move |g| Some(layer_of(g, layer)?.joint.clone()),
                move |g, joint| g.layers[layer].joint = joint,
            ),
        ));
        rows.extend(much_rows(
            open,
            "Counts",
            "How much the layer counts",
            move |g| Some(&layer_of(g, layer)?.much),
            move |g| &mut g.layers[layer].much,
        ));
        let motions = [String::new()]
            .into_iter()
            .chain(open.motion_names())
            .collect();
        rows.extend(named(
            "Is added to",
            one_of(
                open,
                "The movement that the layer is added to",
                motions,
                move |g| Some(layer_of(g, layer)?.added_to.clone()),
                move |g, motion| g.layers[layer].added_to = motion,
            ),
        ));
    }
    rows.push(title(
        "Values",
        [kit::button(icons::PLUS, "Add a value", move |_| {
            open.edit("", |g| {
                let name = edit::free_name("value", |n| g.values.iter().any(|v| v.name == n));
                g.values.push(GraphValue { name, first: 0.0 });
            });
        })],
    ));
    for i in 0..values {
        let name = text(
            open,
            format!("Name of value {}", i + 1),
            move |g| Some(g.values.get(i)?.name.clone()),
            move |g, name| _ = edit::rename_value(g, i, &name),
        );
        let first = number(
            open,
            format!("Value {} in the beginning", i + 1),
            FAR,
            move |g| Some(g.values.get(i)?.first),
            move |g, first| g.values[i].first = first,
        );
        let remove = kit::button(icons::CROSS, "Remove the value", move |_| {
            let is_used = open.graph.get_untracked();
            let Some(name) = is_used.values.get(i).map(|v| v.name.clone()) else {
                return;
            };
            if edit::is_used(&is_used, &name) {
                open.desk.tell(format!("{name} is still used in the graph"));
            } else {
                open.edit("", |g| _ = g.values.remove(i));
            }
        });
        if let (Some(name), Some(first)) = (name, first) {
            rows.push(row("", vec![(1.6, name), (1.0, first), (-26.0, remove)]));
        }
    }
    rows
}

/// What a layer is called: the whole body, or the joint that it moves.
pub fn layer_name(layer: usize, joint: &str) -> String {
    match (layer, joint) {
        (0, "") => "Whole body".into(),
        (_, "") => format!("Layer {}", layer + 1),
        (_, joint) => joint.trim_start_matches("DEF-").to_owned(),
    }
}

/// A number, or the name of a value.
fn much_rows(
    open: Open,
    name: &str,
    long: &'static str,
    read: impl Fn(&Graph) -> Option<&Much> + Copy + 'static,
    write: impl Fn(&mut Graph) -> &mut Much + Copy + 'static,
) -> Option<Element> {
    let names = [FIXED.to_owned()]
        .into_iter()
        .chain(open.values())
        .collect();
    let by = one_of(
        open,
        long,
        names,
        move |g| {
            Some(match read(g)? {
                Much::Fixed(_) => FIXED.to_owned(),
                Much::Value(name) => name.clone(),
            })
        },
        move |g, name| {
            *write(g) = if name == FIXED {
                Much::default()
            } else {
                Much::Value(name)
            }
        },
    )?;
    let fixed = number(
        open,
        format!("{long}, as a number"),
        [-100.0, 100.0],
        move |g| match read(g)? {
            Much::Fixed(number) => Some(*number),
            Much::Value(_) => None,
        },
        move |g, number| *write(g) = Much::Fixed(number),
    );
    let mut fields = vec![(1.2, by)];
    fields.extend(fixed.map(|f| (1.0, f)));
    Some(row(name, fields))
}

fn does_index(does: &Does) -> usize {
    match does {
        Does::Nothing => 0,
        Does::Motion(_) => 1,
        Does::Line { .. } => 2,
        Does::Plane { .. } => 3,
        Does::Choose { .. } => 4,
    }
}

/// Another kind of movement, which keeps as much as it can.
fn turn_into(does: &Does, index: usize, any: &str) -> Does {
    let names: Vec<String> = edit::motions_of(does)
        .into_iter()
        .map(str::to_owned)
        .collect();
    let first = names.first().cloned().unwrap_or_else(|| any.to_owned());
    let names = if names.is_empty() {
        vec![first.clone()]
    } else {
        names
    };
    // Any number can be chosen from, but not mixed.
    let mixed = names.iter().take(ae_gem_animation::MOST_MIXED).cloned();
    let mixed = mixed.collect::<Vec<_>>();
    let by = match does {
        Does::Line { by, .. } => by.clone(),
        Does::Plane { by, .. } => by[1].clone(),
        _ => "speed".into(),
    };
    match index {
        0 => Does::Nothing,
        1 => Does::Motion(first),
        2 => Does::Line {
            by,
            motions: match does {
                Does::Plane { motions, .. } => {
                    motions.iter().map(|(at, m)| (at[1], m.clone())).collect()
                }
                _ => (0u8..).map(f32::from).zip(mixed).collect(),
            },
        },
        4 => Does::Choose { motions: names },
        _ => Does::Plane {
            by: ["aside".into(), "ahead".into()],
            motions: match does {
                Does::Line { motions, .. } => motions
                    .iter()
                    .map(|(at, m)| ([0.0, *at], m.clone()))
                    .collect(),
                _ => (0u8..).map(|i| [0.0, f32::from(i)]).zip(mixed).collect(),
            },
        },
    }
}

fn state_rows(open: Open, layer: usize, state: usize) -> Vec<Element> {
    let read = move |g: &Graph| -> Option<State> { layer_of(g, layer)?.states.get(state).cloned() };
    let of = move |g: &Graph| -> Option<Does> {
        Some(layer_of(g, layer)?.states.get(state)?.does.clone())
    };
    let Some(now) = open.graph.with(|g| read(g)) else {
        return Vec::new();
    };
    let mut buttons = Vec::new();
    if state > 0 {
        buttons.push(kit::button(
            icons::MARK,
            "Begin with this state",
            move |_| crate::canvas::begin_with(open, state),
        ));
    }
    buttons.push(kit::button(icons::TRASH, "Remove the state", move |_| {
        open.edit("", |g| {
            edit::remove_states(&mut g.layers[layer], &[state].into())
        });
    }));
    let name = move || {
        let name = open
            .graph
            .with(|g| Some(layer_of(g, layer)?.states.get(state)?.name.clone()));
        (name.unwrap_or_default(), kit::TITLE)
    };
    let mut rows = vec![head(name, buttons)];
    rows.extend(named(
        "Name",
        text(
            open,
            "Name of the state".into(),
            move |g| Some(layer_of(g, layer)?.states.get(state)?.name.clone()),
            move |g, name| _ = edit::rename_state(&mut g.layers[layer], state, &name),
        ),
    ));
    let does = bind(
        open,
        String::new(),
        move |g| of(g).map(|d| does_index(&d)),
        move |g, index: usize| {
            let any = open.motion_names().into_iter().next().unwrap_or_default();
            let does = &mut g.layers[layer].states[state].does;
            *does = turn_into(does, index, &any);
        },
    );
    rows.extend(does.map(|d| {
        row(
            "Does",
            vec![(1.0, kit::choice("What the state does", DOES, d))],
        )
    }));
    rows.extend(mix_rows(open, layer, state, &now.does));
    if !matches!(now.does, Does::Nothing) {
        rows.extend(much_rows(
            open,
            "Speed",
            "How fast the state is",
            move |g| Some(&layer_of(g, layer)?.states.get(state)?.speed),
            move |g| &mut g.layers[layer].states[state].speed,
        ));
        type Of = fn(&mut State) -> &mut bool;
        let switches: [(&str, &str, Of); 3] = [
            ("Once", "It stops at the end", |s| &mut s.once),
            ("Fits feet", "It is as fast as the feet have to be", |s| {
                &mut s.fits
            }),
            ("Travels", "The root moves the character", |s| {
                &mut s.travels
            }),
        ];
        // One that chooses knows all of this by itself.
        let count = if matches!(now.does, Does::Choose { .. }) {
            0
        } else {
            3
        };
        for (name, long, of) in switches.into_iter().take(count) {
            let field = switch(
                open,
                long.into(),
                move |g| Some(*of(&mut read(g)?)),
                move |g, on| *of(&mut g.layers[layer].states[state]) = on,
            );
            rows.extend(field.map(|f| row(name, vec![(-44.0, f)])));
        }
    }
    rows.extend(way_rows(open, layer, Some(state), None));
    rows
}

/// The movements of a state.
fn mix_rows(open: Open, layer: usize, state: usize, does: &Does) -> Vec<Element> {
    let names = open.motion_names();
    let get = move |g: &Graph| Some(layer_of(g, layer)?.states.get(state)?.does.clone());
    let motion = move |i: usize| {
        one_of(
            open,
            "Movement",
            names.clone(),
            move |g| edit::motions_of(&get(g)?).get(i).map(|m| (*m).to_owned()),
            move |g, name| match &mut g.layers[layer].states[state].does {
                Does::Nothing => {}
                Does::Motion(motion) => *motion = name,
                Does::Line { motions, .. } => motions[i].1 = name,
                Does::Plane { motions, .. } => motions[i].1 = name,
                Does::Choose { motions } => motions[i] = name,
            },
        )
    };
    let axes = match does {
        Does::Nothing => return Vec::new(),
        Does::Motion(_) => return named("Movement", motion(0)).into_iter().collect(),
        Does::Line { .. } => 1,
        Does::Plane { .. } => 2,
        Does::Choose { .. } => 0,
    };
    let mut rows = Vec::new();
    for axis in 0..axes {
        let by = one_of(
            open,
            if axis == 0 {
                "The value that mixes"
            } else {
                "The other value that mixes"
            },
            open.values(),
            move |g| match get(g)? {
                Does::Line { by, .. } => Some(by),
                Does::Plane { by, .. } => Some(by[axis].clone()),
                _ => None,
            },
            move |g, name| match &mut g.layers[layer].states[state].does {
                Does::Line { by, .. } => *by = name,
                Does::Plane { by, .. } => by[axis] = name,
                _ => {}
            },
        );
        rows.extend(named(if axis == 0 { "By" } else { "And by" }, by));
    }
    let count = edit::motions_of(does).len();
    for i in 0..count {
        let mut fields = Vec::new();
        for axis in 0..axes {
            let at = number(
                open,
                format!("Place {} of movement {}", axis + 1, i + 1),
                FAR,
                move |g| match get(g)? {
                    Does::Line { motions, .. } => Some(motions.get(i)?.0),
                    Does::Plane { motions, .. } => Some(motions.get(i)?.0[axis]),
                    _ => None,
                },
                move |g, at| match &mut g.layers[layer].states[state].does {
                    Does::Line { motions, .. } => motions[i].0 = at,
                    Does::Plane { motions, .. } => motions[i].0[axis] = at,
                    _ => {}
                },
            );
            fields.extend(at.map(|f| (-62.0, f)));
        }
        fields.extend(motion(i).map(|f| (1.0, f)));
        if count > 1 {
            let remove = kit::button(icons::CROSS, "Remove the movement", move |_| {
                open.edit("", |g| match &mut g.layers[layer].states[state].does {
                    Does::Line { motions, .. } => _ = motions.remove(i),
                    Does::Plane { motions, .. } => _ = motions.remove(i),
                    Does::Choose { motions } => _ = motions.remove(i),
                    _ => {}
                });
            });
            fields.push((-26.0, remove));
        }
        rows.push(row("", fields));
    }
    let all = open.motion_names();
    let add = kit::button(icons::PLUS, "Add a movement", move |_| {
        open.edit("", |g| match &mut g.layers[layer].states[state].does {
            Does::Line { motions, .. } => {
                let last = motions.last().cloned().unwrap_or_default();
                motions.push((last.0 + 1.0, last.1));
            }
            Does::Plane { motions, .. } => {
                let last = motions.last().cloned().unwrap_or_default();
                motions.push(([last.0[0], last.0[1] + 1.0], last.1));
            }
            Does::Choose { motions } => {
                // The next one that is not there yet, as most of a file are wanted.
                let after = all.iter().skip_while(|m| Some(*m) != motions.last());
                let next = after.chain(&all).find(|m| !motions.contains(m));
                motions.extend(next.or(motions.last()).cloned());
            }
            _ => {}
        });
    });
    if count < ae_gem_animation::MOST_MIXED || axes == 0 {
        rows.push(row("", vec![(-26.0, add)]));
    }
    rows
}

/// The name of an arrow, with a button for another way.
fn arrow_head(open: Open, layer: usize, arrow: Arrow) -> Element {
    let says = move || {
        let name =
            |g: &Graph, state: usize| Some(layer_of(g, layer)?.states.get(state)?.name.clone());
        let text = open.graph.with(|g| {
            let from = match arrow.from {
                Some(from) => name(g, from)?,
                None => "Every state".into(),
            };
            Some(format!("{from} to {}", name(g, arrow.to)?))
        });
        (text.unwrap_or_default(), kit::TITLE)
    };
    let add = kit::button(icons::PLUS, "Add another way", move |_| {
        open.edit("", |g| wires::connect(&mut g.layers[layer], arrow));
    });
    head(says, [add])
}

/// The ways that begin in a state, or in every one. With `to` only those that lead there.
fn ways_of(layer: &Layer, state: Option<usize>, to: Option<usize>) -> Vec<usize> {
    let name = state.and_then(|s| layer.states.get(s)).map(|s| &s.name);
    let begins = |way: &Way| match name {
        Some(name) => way.from.contains(name),
        None => way.from.is_empty(),
    };
    let to = to.and_then(|t| layer.states.get(t)).map(|s| &s.name);
    let ways = layer.ways.iter().enumerate();
    ways.filter(|(_, w)| begins(w) && to.is_none_or(|to| *to == w.to))
        .map(|(i, _)| i)
        .collect()
}

fn way_rows(open: Open, layer: usize, state: Option<usize>, to: Option<usize>) -> Vec<Element> {
    let graph = open.graph.get();
    let Some(it) = layer_of(&graph, layer) else {
        return Vec::new();
    };
    let ways = ways_of(it, state, to);
    let mut rows = Vec::new();
    for (nth, &w) in ways.iter().enumerate() {
        let way = &it.ways[w];
        let from = state.and_then(|s| way.from.iter().position(|f| *f == it.states[s].name));
        let mut buttons = Vec::new();
        if let Some(&before) = nth.checked_sub(1).and_then(|n| ways.get(n)) {
            // The first one that can be gone is taken.
            buttons.push(kit::button(
                icons::UP,
                "Ask this way before the one above",
                move |_| {
                    open.edit("", |g| {
                        let ways = &mut g.layers[layer].ways;
                        let above = ways.remove(before);
                        ways.insert(w, above);
                    });
                },
            ));
        }
        buttons.push(kit::button(icons::PLUS, "Add a condition", move |_| {
            open.edit("", |g| {
                let value = g.values.first().map_or("speed", |v| &v.name).to_owned();
                g.layers[layer].ways[w].when.push(Test::Above(value, 0.5));
            });
        }));
        buttons.push(kit::button(icons::TRASH, "Remove the way", move |_| {
            open.edit("", |g| edit::cut(&mut g.layers[layer], w, from));
        }));
        rows.push(title(format!("To {}", way.to), buttons));
        rows.extend(test_rows(open, layer, w, way.when.len()));
        let is_late = way.after.is_some();
        let late = switch(
            open,
            "The way waits for the movement".into(),
            move |g| Some(layer_of(g, layer)?.ways.get(w)?.after.is_some()),
            move |g, on| g.layers[layer].ways[w].after = on.then_some(1.0),
        );
        let mut fields: Vec<_> = late.map(|f| (-44.0, f)).into_iter().collect();
        if is_late {
            let after = number(
                open,
                format!("How much is done before way {}", w + 1),
                [0.0, 100.0],
                move |g| layer_of(g, layer)?.ways.get(w)?.after,
                move |g, after| g.layers[layer].ways[w].after = Some(after),
            );
            fields.extend(after.map(|f| (1.0, f)));
        }
        rows.push(row("After", fields));
        rows.extend(named(
            "Fades",
            number(
                open,
                format!("Seconds of way {}", w + 1),
                [0.0, 10.0],
                move |g| Some(layer_of(g, layer)?.ways.get(w)?.fade),
                move |g, fade| g.layers[layer].ways[w].fade = fade,
            ),
        ));
    }
    if rows.is_empty() {
        rows.push(head(
            || {
                (
                    "Drag from the dot at its edge to another state".into(),
                    kit::LABEL,
                )
            },
            [],
        ));
    }
    rows
}

/// The conditions of a way.
fn test_rows(open: Open, layer: usize, way: usize, count: usize) -> Vec<Element> {
    let get = move |g: &Graph, i: usize| layer_of(g, layer)?.ways.get(way)?.when.get(i).cloned();
    let mut rows = Vec::new();
    for i in 0..count {
        let value = one_of(
            open,
            "The value that is asked",
            open.values(),
            move |g| get(g, i).map(|mut t| std::mem::take(edit::value_of(&mut t))),
            move |g, name| *edit::value_of(&mut g.layers[layer].ways[way].when[i]) = name,
        );
        let kind = bind(
            open,
            String::new(),
            move |g| get(g, i).map(|t| edit::kind(&t)),
            move |g, kind: usize| {
                let test = &mut g.layers[layer].ways[way].when[i];
                let limit = edit::limit(test).unwrap_or(0.5);
                let name = std::mem::take(edit::value_of(test));
                *test = edit::test(kind, name, limit);
            },
        );
        let limit = number(
            open,
            format!("Limit {} of way {}", i + 1, way + 1),
            FAR,
            move |g| get(g, i).and_then(|t| edit::limit(&t)),
            move |g, limit| {
                let test = &mut g.layers[layer].ways[way].when[i];
                let name = std::mem::take(edit::value_of(test));
                *test = edit::test(edit::kind(test), name, limit);
            },
        );
        let mut fields = Vec::new();
        fields.extend(value.map(|f| (1.1, f)));
        fields.extend(kind.map(|k| (1.2, kit::choice("What is asked", edit::TESTS, k))));
        fields.extend(limit.map(|f| (-58.0, f)));
        let remove = kit::button(icons::CROSS, "Remove the condition", move |_| {
            open.edit("", |g| _ = g.layers[layer].ways[way].when.remove(i));
        });
        fields.push((-26.0, remove));
        rows.push(row("", fields));
    }
    rows
}
