//! From a graph to WGSL.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::fmt::Write;

use astra_engine_client::render::wgpu::naga;
use astra_engine_client::render::{Extras, SURFACE_WGSL};

use crate::code::Code;
use crate::flat::{Flat, INNER};
use crate::library::{Item, Library, Quality, file_of, name_of, own_name, width_of};
use crate::nodes::{
    Corner, Holds, Input, LAND_NODE, MOVED, NodeKind, Output, PAINT_NODE, Role, Unlinked, node_kind,
};
use crate::{End, Graph, Mistake, Node, Value};

/// What a graph becomes.
#[derive(Clone, Debug, PartialEq)]
pub struct Compiled {
    /// The function `surface` and what it calls. It is what a
    /// [`Kind`](astra_engine_client::render::Kind) needs.
    pub wgsl: String,
    /// What a material can set.
    pub parameters: Vec<Parameter>,
    /// The word that says where the paint of a thing is, if the graph looks at paint.
    pub paint: Option<u32>,
    /// The four kinds of paint as the graph calls them, or nothing if it does not look at paint.
    pub paint_layers: Vec<Layer>,
    /// The eight layers of land as the graph calls them, or nothing if it does not look at land.
    pub land_layers: Vec<Layer>,
    /// How many words of 32 bits a material takes, for its parameters and what is
    /// [`fixed`](Self::fixed).
    pub words: u32,
    /// Words that are the same in every material. There are none after [`compile`], which puts
    /// numbers of the graph into the shader.
    pub fixed: Vec<(u32, f32)>,
    /// There are holes where the opacity is below 0.5.
    pub holes: bool,
    /// It is seen from behind as well.
    pub both_sides: bool,
    /// Things behind it are seen.
    pub see_through: bool,
    /// How many metres it moves corners at most.
    pub reach: f32,
    /// It lies on other things.
    pub decal: bool,
    /// What its surface has besides the usual.
    pub extras: Extras,
}

/// Something that a brush can put on a thing or on land, as a material calls it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Layer {
    /// What people call it, such as "Moss". Without a name in the graph it is "First" and so on.
    pub name: String,
    /// Whether the material shows it, or has a name for it.
    pub is_used: bool,
}

/// Something that each material of a kind can set.
#[derive(Clone, Debug, PartialEq)]
pub struct Parameter {
    /// What people call it.
    pub name: String,
    /// The node that it is from.
    pub node: u64,
    /// Its first word.
    pub at: u32,
    /// What it holds without being set.
    pub default: Preset,
}

/// What a [`Parameter`] is.
#[derive(Clone, Debug, PartialEq)]
pub enum Preset {
    /// A number.
    Number(f32),
    /// Linear red, green and blue.
    Color([f32; 3]),
    /// A picture.
    Texture {
        /// Its file, or nothing for white.
        file: String,
        /// Its numbers are no colours, such as roughness.
        is_data: bool,
    },
}

/// Stands in for what the renderer has, to check a graph without a renderer.
pub(crate) const FRAME_WGSL: &str = include_str!("frame.wgsl");

pub(crate) const LIBRARY: &str = include_str!("library.wgsl");

/// Checks a graph and writes its shader. One that uses other files needs [`Library::compile`].
///
/// # Errors
///
/// Tells the first mistake that keeps it from being drawn.
pub fn compile(graph: &Graph) -> Result<Compiled, Mistake> {
    write(graph, &Library::default(), false)
}

/// The same for somebody who edits it. Its numbers are words of the material too, so that another
/// number needs no other shader. That is slower to draw.
pub(crate) fn compile_live(graph: &Graph, library: &Library) -> Result<Compiled, Mistake> {
    write(graph, library, true)
}

/// A file with WGSL as it is in this shader.
struct Called<'a> {
    code: &'a Code,
    /// Before its names, as other files can have the same.
    prefix: String,
    inputs: Vec<Input<'a>>,
    outputs: Vec<Output<'a>>,
    body: String,
}

/// The kind that a node with a file has.
fn kind_of<'a>(called: &'a [(&'a str, Called<'a>)], node: &Node) -> Option<NodeKind<'a>> {
    let file = file_of(node)?;
    let (_, called) = called.iter().find(|(name, _)| *name == file)?;
    Some(NodeKind {
        key: "code",
        name: &called.code.name,
        group: "",
        about: "",
        inputs: &called.inputs,
        outputs: &called.outputs,
        body: &called.body,
        jumps: "",
        smooth: "",
        corner: if called.code.is_for_corners {
            Corner::Same
        } else {
            Corner::Never
        },
        needs: &called.code.needs,
        role: Role::Plain,
    })
}

pub(crate) fn write(graph: &Graph, library: &Library, is_live: bool) -> Result<Compiled, Mistake> {
    let Some(flat) = Flat::of(graph, library)? else {
        return write_flat(graph, library, is_live);
    };
    let made = write_flat(&flat.graph, library, is_live);
    let mut made = made.map_err(|mistake| flat.told(mistake))?;
    for parameter in &mut made.parameters {
        parameter.node = flat.top(parameter.node);
    }
    Ok(made)
}

fn write_flat(graph: &Graph, library: &Library, is_live: bool) -> Result<Compiled, Mistake> {
    let mut called: Vec<(&str, Called<'_>)> = Vec::new();
    for node in graph.nodes.iter().filter(|node| node.kind == "code") {
        let Some(file) = file_of(node) else {
            return Err(Mistake::at(node.id, "it needs a file"));
        };
        if called.iter().any(|(known, _)| *known == file) {
            continue;
        }
        let item = library.item(file);
        let Item::Code(code) = item.map_err(|m| Mistake::at(node.id, m.text))? else {
            return Err(Mistake::at(node.id, format!("{file} is no WGSL")));
        };
        let prefix = format!("own{}_", called.len());
        let own = Called {
            code,
            inputs: code.inputs(),
            outputs: code.outputs(),
            body: code.call(&prefix),
            prefix,
        };
        called.push((file, own));
    }
    let own_kinds: Vec<Option<NodeKind<'_>>> = graph
        .nodes
        .iter()
        .map(|node| kind_of(&called, node))
        .collect();
    let mut nodes = HashMap::with_capacity(graph.nodes.len());
    let mut ends = Vec::new();
    for (node, own) in graph.nodes.iter().zip(&own_kinds) {
        let kind: Option<&NodeKind<'_>> = own.as_ref().or(node_kind(&node.kind));
        let Some(kind) = kind else {
            let text = format!("there is no kind of node called \"{}\"", node.kind);
            return Err(Mistake::at(node.id, text));
        };
        if nodes.insert(node.id, (node, kind)).is_some() {
            return Err(Mistake::at(node.id, "two nodes have this number"));
        }
        if kind.role == Role::Surface {
            ends.push(node.id);
        }
    }
    let mut links = HashMap::with_capacity(graph.links.len());
    for link in &graph.links {
        for (end, is_input) in [(&link.from, false), (&link.to, true)] {
            let Some((_, kind)) = nodes.get(&end.0) else {
                return Err(Mistake::at(
                    end.0,
                    "a link leads to a node that is not there",
                ));
            };
            let found = if is_input {
                kind.inputs.iter().any(|input| input.key == end.1)
            } else {
                kind.outputs.iter().any(|output| output.key == end.1)
            };
            if !found {
                let text = format!("it has nothing called \"{}\"", end.1);
                return Err(Mistake::at(end.0, text));
            }
        }
        if links.insert(&link.to, &link.from).is_some() {
            return Err(Mistake::at(link.to.0, "two links lead to the same input"));
        }
    }
    let end = match ends[..] {
        [end] => end,
        [] => {
            return Err(Mistake {
                node: None,
                text: "it needs a node \"Surface\"".into(),
            });
        }
        [_, second, ..] => {
            return Err(Mistake::at(
                second,
                "only one node \"Surface\" can be there",
            ));
        }
    };
    let nodes_end = nodes[&end].0;
    let mut writer = Writer {
        nodes,
        links,
        body: String::new(),
        known: HashMap::new(),
        done: HashMap::new(),
        used: graph
            .links
            .iter()
            .map(|l| (l.from.0, l.from.1.as_str()))
            .collect(),
        needs: BTreeSet::new(),
        files: BTreeSet::new(),
        parameters: Vec::new(),
        paint: None,
        words: 0,
        live: is_live.then(Live::default),
        is_corner: false,
        is_clear: says_yes(nodes_end, "see-through")?,
        quality: library.quality,
        extras: Extras {
            mirrors: says_yes(nodes_end, "mirrors")?,
            ..Extras::default()
        },
    };
    writer.place_fixed();
    let mut wgsl = writer.function(end)?;
    let moves = writer.links.contains_key(&End(end, MOVED.into()));
    if moves {
        writer.is_corner = true;
        writer.body.clear();
        writer.known.clear();
        writer.done.clear();
        wgsl += &writer.function(end)?;
    }
    // Only the files that something leads to.
    let mut own = String::new();
    for (file, called) in &called {
        if writer.files.contains(file) {
            own += &called.code.text(&called.prefix);
        }
    }
    writer.finish(end, &(own + &wgsl), moves)
}

/// Where the numbers of a graph are among the words of a material.
#[derive(Default)]
struct Live<'a> {
    /// The first word of each number or direction, by node and key.
    places: HashMap<(u64, &'a str), u32>,
    end: u32,
    fixed: Vec<(u32, f32)>,
}

/// How far corners move at most if the graph does not tell, in metres.
pub const REACH: f32 = 0.5;

/// The parameters have room to grow before the numbers have to move.
const ROOM: u32 = 32;

/// A finished output: WGSL that can be used many times, and what it is.
#[derive(Clone, Debug)]
struct Made {
    code: String,
    /// The same without jumps from pixel to pixel, if it has some.
    smooth: Option<String>,
    holds: Holds,
}

struct Writer<'a> {
    nodes: HashMap<u64, (&'a Node, &'a NodeKind<'a>)>,
    links: HashMap<&'a End, &'a End>,
    body: String,
    /// The variable that holds something, by its WGSL, so that nothing is worked out twice.
    known: HashMap<String, String>,
    done: HashMap<(u64, &'a str), Made>,
    /// The outputs that have a link.
    used: HashSet<(u64, &'a str)>,
    needs: BTreeSet<&'static str>,
    /// The files with WGSL that something uses.
    files: BTreeSet<&'a str>,
    parameters: Vec<Parameter>,
    paint: Option<u32>,
    words: u32,
    /// Only while somebody edits it.
    live: Option<Live<'a>>,
    /// It writes the function that moves corners, and not the one for pixels.
    is_corner: bool,
    /// The surface is see-through.
    is_clear: bool,
    quality: Quality,
    extras: Extras,
}

impl<'a> Writer<'a> {
    /// Every number that the graph can have gets words, by the numbers of the nodes. So neither
    /// links nor new nodes move them while the last shader still reads them.
    fn place_fixed(&mut self) {
        let Some(live) = &mut self.live else { return };
        let mut nodes: Vec<_> = self
            .nodes
            .iter()
            .map(|(id, (_, kind))| (*id, *kind))
            .collect();
        nodes.sort_unstable_by_key(|(id, _)| (*id < INNER, *id));
        let own = nodes
            .iter()
            .filter(|(_, kind)| matches!(kind.role, Role::Parameter | Role::Paint));
        live.end = (own.count() as u32 * 3).next_multiple_of(ROOM);
        for (id, kind) in nodes {
            let own = matches!(kind.role, Role::Fixed | Role::Taken).then_some("value");
            for key in own.into_iter().chain(kind.inputs.iter().map(|i| i.key)) {
                live.places.insert((id, key), live.end);
                live.end += 4;
            }
        }
    }

    /// The WGSL of numbers of the graph.
    fn fixed(&mut self, id: u64, key: &'a str, numbers: &[f32]) -> String {
        let place = self.live.as_mut().and_then(|live| {
            let at = *live.places.get(&(id, key))?;
            live.fixed.extend((at..).zip(numbers.iter().copied()));
            Some(at)
        });
        let Some(at) = place else {
            return literal(numbers);
        };
        let one = |i: usize| format!("own_number(at.material, {}u)", at + i as u32);
        match numbers.len() {
            1 => one(0),
            wide => {
                let all: Vec<_> = (0..wide).map(one).collect();
                format!("vec{wide}f({})", all.join(", "))
            }
        }
    }

    /// All nodes that lead to this one, each after those that it needs. Without calling itself,
    /// so that a long graph cannot use up the stack.
    fn order(&self, end: u64) -> Result<Vec<u64>, Mistake> {
        let mut order = Vec::new();
        let mut is_open = HashMap::from([(end, true)]);
        let mut path = vec![(end, 0)];
        while let Some((id, next)) = path.last_mut() {
            let (id, kind) = (*id, self.nodes[id].1);
            let Some(input) = kind.inputs.get(*next) else {
                is_open.insert(id, false);
                order.push(id);
                path.pop();
                continue;
            };
            *next += 1;
            if id == end && (input.key == MOVED) != self.is_corner {
                continue;
            }
            if self.chosen(id)?.is_some_and(|key| key != input.key) {
                continue;
            }
            let to = End(id, input.key.into());
            if let Some(from) = self.links.get(&to) {
                match is_open.get(&from.0) {
                    Some(true) => return Err(Mistake::at(id, "it needs its own result")),
                    Some(false) => {}
                    None => {
                        is_open.insert(from.0, true);
                        path.push((from.0, 0));
                    }
                }
            }
        }
        Ok(order)
    }

    /// The only input that a node with a choice takes.
    fn chosen(&self, id: u64) -> Result<Option<&'static str>, Mistake> {
        let (node, kind) = self.nodes[&id];
        Ok(match kind.role {
            Role::Switch => Some(if says_yes(node, "on")? { "yes" } else { "no" }),
            Role::Quality => Some(match self.quality {
                Quality::Low => "low",
                Quality::Medium => "medium",
                Quality::High => "high",
            }),
            _ => None,
        })
    }

    fn node(&mut self, id: u64) -> Result<(), Mistake> {
        let (node, kind) = self.nodes[&id];
        if self.is_corner && kind.corner == Corner::Never {
            let text = "it needs pixels, so it cannot say how corners are moved";
            return Err(Mistake::at(id, text));
        }
        if !self.is_clear && kind.needs.contains(&"behind") {
            let text = "it only works if the node \"Surface\" is see-through";
            return Err(Mistake::at(id, text));
        }
        self.needs.extend(kind.needs);
        if node.kind == "code" {
            self.files.extend(file_of(node));
        }
        match kind.role {
            // The others are gone, unless nothing leads to them.
            Role::Surface | Role::Given | Role::Part | Role::Code => return Ok(()),
            Role::Look => {
                let name = format!("look{id}");
                let look = self.look(node, kind, &name)?;
                self.body += &look;
                self.keep(id, kind.outputs[0].key, name, None, Holds::Look);
                return Ok(());
            }
            Role::Fixed | Role::Taken => {
                let mut output = kind.outputs[0];
                if kind.role == Role::Taken {
                    output.holds = Holds::Wide(width_of(node));
                }
                let Holds::Wide(wide) = output.holds else {
                    return Err(Mistake::at(id, "it cannot have a fixed value"));
                };
                let numbers = numbers(node, "value", wide, &[0.0])?;
                let code = self.fixed(id, "value", &numbers);
                self.keep(id, output.key, code, None, output.holds);
                return Ok(());
            }
            Role::Parameter => return self.parameter(node, kind),
            Role::Paint => {
                let at = *self.paint.get_or_insert_with(|| {
                    self.words += 1;
                    self.words - 1
                });
                let it = self.variable(format!("painted(at, own_texture(at.material, {at}u))"));
                for output in kind.outputs {
                    if self.used.contains(&(id, output.key)) {
                        let code = output.code.replace("{it}", &it);
                        self.keep(id, output.key, code, None, output.holds);
                    }
                }
                return Ok(());
            }
            Role::Switch | Role::Quality => {
                let key = self.chosen(id)?;
                let input = kind.inputs.iter().find(|input| Some(input.key) == key);
                let input = input.expect("it has an input for each choice");
                let (code, smooth, holds) = if let Some(made) = self.made(node, input) {
                    (made.code.clone(), made.smooth.clone(), made.holds)
                } else {
                    let holds = Holds::Wide(self.width(node, input)?);
                    (self.input(node, input, holds)?, None, holds)
                };
                self.keep(id, kind.outputs[0].key, code, smooth, holds);
                return Ok(());
            }
            Role::Plain => {}
        }
        // As wide as the widest that comes in.
        let mut wide = 1;
        for input in kind.inputs {
            if input.holds == Holds::Fit {
                wide = wide.max(self.width(node, input)?);
            }
        }
        let mut all = Vec::with_capacity(kind.inputs.len());
        let mut jumps = false;
        let mut calm = Vec::with_capacity(kind.inputs.len());
        for input in kind.inputs {
            let holds = if input.holds == Holds::Fit {
                Holds::Wide(wide)
            } else {
                input.holds
            };
            let code = self.input(node, input, holds)?;
            let made = self.made(node, input);
            let smooth = made.and_then(|made| {
                let smooth = made.smooth.clone()?;
                Some(widened(smooth, made.holds, holds))
            });
            jumps |= smooth.is_some();
            calm.push((input.key, smooth.unwrap_or_else(|| code.clone())));
            all.push((input.key, code));
        }
        let uv = calm.iter().find(|(key, _)| *key == "uv");
        let uv = uv.map_or(String::new(), |(_, code)| code.clone());
        let corner = self.is_corner.then_some(kind.corner);
        let fill = |code: &str, it: &str, all: &[(&str, String)]| {
            let mut code = code.replace("over(", &format!("over{wide}("));
            code = code.replace("{wide}", &wide.to_string());
            if let Some(Corner::Calls(from, to)) = corner {
                code = code.replace(from, to);
            }
            code = code.replace("{smooth}", &uv);
            for (key, value) in all {
                code = code.replace(&format!("{{{key}}}"), value);
            }
            code.replace("{it}", it)
        };
        let body = if jumps && !kind.jumps.is_empty() {
            kind.jumps
        } else {
            kind.body
        };
        let it = if body.is_empty() {
            String::new()
        } else {
            self.variable(fill(body, "", &all))
        };
        // Without the jumps of what comes in. A colour of a texture is not used for coordinates in
        // a way that this would matter.
        let is_calm = jumps && kind.inputs.iter().all(|i| i.holds != Holds::Texture);
        let calm_it = if is_calm && !body.is_empty() {
            self.variable(fill(body, "", &calm))
        } else {
            String::new()
        };
        for output in kind.outputs {
            let holds = if output.holds == Holds::Fit {
                Holds::Wide(wide)
            } else {
                output.holds
            };
            // Only what somebody asks for.
            if self.used.contains(&(id, output.key)) {
                let smooth = if !kind.smooth.is_empty() && holds == Holds::Wide(2) {
                    Some(fill(kind.smooth, "", &calm))
                } else {
                    is_calm.then(|| fill(output.code, &calm_it, &calm))
                };
                self.keep(id, output.key, fill(output.code, &it, &all), smooth, holds);
            }
        }
        Ok(())
    }

    fn parameter(&mut self, node: &Node, kind: &NodeKind<'a>) -> Result<(), Mistake> {
        let output = kind.outputs[0];
        let name = match node.values.get("name") {
            Some(Value::Text(name)) if !name.trim().is_empty() => name.trim().to_owned(),
            _ => return Err(Mistake::at(node.id, "it needs a name")),
        };
        let (default, call) = match output.holds {
            Holds::Texture => {
                let file = match node.values.get("value") {
                    Some(Value::Text(file)) => file.clone(),
                    None => String::new(),
                    Some(_) => return Err(Mistake::at(node.id, "its value has to be a file")),
                };
                let is_data = match node.values.get("holds") {
                    None => false,
                    Some(Value::Text(text)) if text == "color" => false,
                    Some(Value::Text(text)) if text == "numbers" => true,
                    Some(_) => {
                        let text = "it holds \"color\" or \"numbers\"";
                        return Err(Mistake::at(node.id, text));
                    }
                };
                (Preset::Texture { file, is_data }, "own_texture")
            }
            Holds::Wide(1) => {
                let number = numbers(node, "value", 1, &[0.0])?[0];
                (Preset::Number(number), "own_number")
            }
            _ => {
                let color = numbers(node, "value", 3, &[1.0])?;
                let color = std::array::from_fn(|i| color[i]);
                (Preset::Color(color), "own_color")
            }
        };
        let known = self.parameters.iter().find(|p| p.name == name);
        let at = if let Some(known) = known {
            if known.default != default {
                let text = format!("another \"{name}\" is not the same as this one");
                return Err(Mistake::at(node.id, text));
            }
            known.at
        } else {
            let at = self.words;
            self.words += if matches!(default, Preset::Color(_)) {
                3
            } else {
                1
            };
            self.parameters.push(Parameter {
                name,
                node: node.id,
                at,
                default,
            });
            at
        };
        let code = format!("{call}(at.material, {at}u)");
        self.keep(node.id, output.key, code, None, output.holds);
        Ok(())
    }

    /// Remembers an output, in a variable.
    fn keep(&mut self, id: u64, key: &'a str, code: String, smooth: Option<String>, holds: Holds) {
        let code = self.variable(code);
        let smooth = smooth.map(|smooth| self.variable(smooth));
        let made = Made {
            code,
            smooth,
            holds,
        };
        self.done.insert((id, key), made);
    }

    fn variable(&mut self, code: String) -> String {
        let is_name = |code: &str| {
            let number = code.strip_prefix('v');
            number.is_some_and(|n| n.bytes().all(|b| b.is_ascii_digit()))
        };
        if is_name(&code) {
            return code;
        }
        if let Some(known) = self.known.get(&code) {
            return known.clone();
        }
        let name = format!("v{}", self.known.len());
        _ = writeln!(self.body, "    let {name} = {code};");
        self.known.insert(code, name.clone());
        name
    }

    fn made(&self, node: &Node, input: &Input<'_>) -> Option<&Made> {
        let from = self.links.get(&End(node.id, input.key.into()))?;
        // Shorter lives fit in place of 'static here.
        let done: &HashMap<(u64, &str), Made> = &self.done;
        done.get(&(from.0, from.1.as_str()))
    }

    fn width(&self, node: &Node, input: &Input<'_>) -> Result<u8, Mistake> {
        if let Some(made) = self.made(node, input) {
            return match made.holds {
                Holds::Wide(wide) => Ok(wide),
                _ => Err(Mistake::at(
                    node.id,
                    format!("\"{}\" needs numbers and nothing else", input.name),
                )),
            };
        }
        Ok(match node.values.get(input.key) {
            Some(Value::Numbers(all)) => all.len().clamp(1, 4) as u8,
            _ => 1,
        })
    }

    /// The WGSL of an input that has to hold this.
    fn input(&mut self, node: &Node, input: &Input<'a>, holds: Holds) -> Result<String, Mistake> {
        if let Some(made) = self.made(node, input) {
            return match (made.holds, holds) {
                (a, b) if a == b => Ok(made.code.clone()),
                (Holds::Wide(1), Holds::Wide(_)) => {
                    Ok(widened(made.code.clone(), made.holds, holds))
                }
                // Coordinates lie on a plane of a room, so nodes such as "Split" take them too.
                (Holds::Wide(2), Holds::Wide(3))
                    if input.holds == Holds::Wide(3)
                        && node_kind(&node.kind).is_some_and(|k| k.role == Role::Plain) =>
                {
                    Ok(format!("vec3f({}, 0.0)", made.code))
                }
                (Holds::Wide(a), Holds::Wide(b)) => Err(Mistake::at(
                    node.id,
                    format!("\"{}\" needs {b} numbers and gets {a}", name(node, input)),
                )),
                _ => Err(Mistake::at(
                    node.id,
                    format!("what comes in does not fit at \"{}\"", name(node, input)),
                )),
            };
        }
        let Holds::Wide(wide) = holds else {
            let text = format!("\"{}\" needs a link", input.name);
            return Err(Mistake::at(node.id, text));
        };
        let own = node.values.contains_key(input.key);
        let default = match input.unlinked {
            Unlinked::Code(code) if !own => return Ok(code.into()),
            Unlinked::Nothing => {
                let text = format!("\"{}\" needs a link", input.name);
                return Err(Mistake::at(node.id, text));
            }
            Unlinked::Code(_) => vec![0.0],
            Unlinked::Number(number) => vec![number],
            Unlinked::Numbers(all) => all.to_vec(),
        };
        let numbers = numbers(node, input.key, wide, &default)?;
        Ok(self.fixed(node.id, input.key, &numbers))
    }

    /// Writes `surface` or, for corners, `moved`.
    fn function(&mut self, end: u64) -> Result<String, Mistake> {
        let mut order = self.order(end)?;
        // Parameters first, by their numbers, and they need nothing before them. So a new node
        // does not move the words of older ones, which the last shader still reads for a moment.
        order.sort_by_key(|id| match self.nodes[id].1.role {
            Role::Parameter | Role::Paint => (0, *id < INNER, *id),
            _ => (1, false, 0),
        });
        for id in order {
            self.node(id)?;
        }
        let (node, kind) = self.nodes[&end];
        if self.is_corner {
            let moved = kind.inputs.iter().find(|input| input.key == MOVED);
            let moved = moved.expect("a surface can be moved");
            let value = self.input(node, moved, moved.holds)?;
            let body = &self.body;
            return Ok(format!(
                "fn moved(at: Pixel) -> vec3f {{\n{body}    return {value};\n}}\n"
            ));
        }
        let look = self.look(node, kind, "out")?;
        let body = &self.body;
        Ok(format!(
            "fn surface(at: Pixel) -> Surface {{\n{body}{look}    return out;\n}}\n"
        ))
    }

    /// The lines that make a variable with everything that a surface looks like.
    fn look(&mut self, node: &Node, kind: &NodeKind<'a>, name: &str) -> Result<String, Mistake> {
        let base = kind.inputs.iter().find(|input| input.holds == Holds::Look);
        let base = base.filter(|input| self.made(node, input).is_some());
        let mut text = match base {
            Some(base) => {
                let value = self.input(node, base, Holds::Look)?;
                format!("    var {name} = {value};\n")
            }
            None => format!("    var {name}: Surface;\n"),
        };
        for input in kind.inputs {
            if input.holds == Holds::Look || input.key == MOVED {
                continue;
            }
            // What has no link is already in what it begins with.
            if base.is_some() && self.made(node, input).is_none() {
                continue;
            }
            let extra = match input.key {
                "coat" => Some(&mut self.extras.coat),
                "fuzz" => Some(&mut self.extras.fuzz),
                "stretch" => Some(&mut self.extras.stretch),
                "inside" => Some(&mut self.extras.inside),
                _ => None,
            };
            if let Some(extra) = extra {
                let own = numbers(node, input.key, 3, &[0.0])?;
                let is_linked = self.links.contains_key(&End(node.id, input.key.into()));
                *extra |= is_linked || own.iter().any(|number| *number > 0.0);
            }
            let value = self.input(node, input, input.holds)?;
            _ = writeln!(text, "    {name}.{} = {value};", input.key);
        }
        Ok(text)
    }

    /// The names and the use of the outputs of all nodes of a kind, or nothing if none of them
    /// leads to the surface.
    fn layers(&self, key: &str) -> Vec<Layer> {
        let mut nodes: Vec<_> = (self.nodes.iter())
            .filter(|(_, (node, _))| node.kind == key)
            .collect();
        // The names of the outer graph go before those of graphs in it.
        nodes.sort_unstable_by_key(|(id, _)| **id);
        let is_used = |key: &str| {
            nodes
                .iter()
                .any(|(id, _)| self.done.contains_key(&(**id, key)))
        };
        let outputs = node_kind(key).map_or(&[][..], |kind| kind.outputs);
        let all: Vec<_> = (outputs.iter())
            .map(|output| {
                let mut names = nodes.iter();
                let name = names.find_map(|(_, (node, _))| own_name(node, output.key));
                Layer {
                    name: name.unwrap_or(output.name).to_owned(),
                    is_used: name.is_some() || is_used(output.key),
                }
            })
            .collect();
        if outputs.iter().any(|output| is_used(output.key)) {
            all
        } else {
            Vec::new()
        }
    }

    fn finish(self, end: u64, functions: &str, moves: bool) -> Result<Compiled, Mistake> {
        let (node, _) = self.nodes[&end];
        let mut wgsl = String::new();
        for part in LIBRARY.split("//# ").skip(1) {
            let (name, code) = part.split_once('\n').unwrap_or((part, ""));
            if self.needs.contains(name.trim()) {
                wgsl += code;
            }
        }
        wgsl += functions;
        check(&wgsl)?;
        let reach = numbers(node, "reach", 1, &[REACH])?[0];
        if moves && reach <= 0.0 {
            return Err(Mistake::at(
                end,
                "corners can only move if \"reach\" is above 0",
            ));
        }
        let [paint_layers, land_layers] = [PAINT_NODE, LAND_NODE].map(|key| self.layers(key));
        let (end, fixed) = self
            .live
            .map_or((0, Vec::new()), |live| (live.end, live.fixed));
        Ok(Compiled {
            wgsl,
            parameters: self.parameters,
            paint: self.paint,
            paint_layers,
            land_layers,
            words: self.words.max(end),
            fixed,
            holes: says_yes(node, "holes")?,
            both_sides: says_yes(node, "both-sides")?,
            see_through: self.is_clear,
            reach: if moves { reach } else { 0.0 },
            decal: says_yes(node, "decal")?,
            extras: self.extras,
        })
    }
}

/// What the shader compiler says, before a device sees it.
fn check(wgsl: &str) -> Result<(), Mistake> {
    let all = format!("{}\n{FRAME_WGSL}{wgsl}", SURFACE_WGSL.source);
    let mistake = |text: String| Mistake {
        node: None,
        text: format!("the shader is wrong: {text}"),
    };
    let module = naga::front::wgsl::parse_str(&all);
    let module = module.map_err(|error| mistake(error.emit_to_string(&all)))?;
    let flags = naga::valid::ValidationFlags::all();
    let mut validator = naga::valid::Validator::new(flags, naga::valid::Capabilities::all());
    let result = validator.validate(&module);
    result.map_err(|error| mistake(error.emit_to_string(&all)))?;
    Ok(())
}

/// The numbers of a value in the file, or the default. A single one is meant for every part.
fn numbers(node: &Node, key: &str, wide: u8, default: &[f32]) -> Result<Vec<f32>, Mistake> {
    let all = match node.values.get(key) {
        Some(Value::Number(number)) => std::slice::from_ref(number),
        Some(Value::Numbers(all)) => all.as_slice(),
        Some(Value::Text(_)) => {
            let text = format!("\"{key}\" has to be a number");
            return Err(Mistake::at(node.id, text));
        }
        None => default,
    };
    if !all.iter().all(|number| number.is_finite()) {
        return Err(Mistake::at(node.id, format!("\"{key}\" is not a number")));
    }
    let wide = usize::from(wide);
    match all {
        [one] => Ok(vec![*one; wide]),
        _ if all.len() == wide => Ok(all.to_vec()),
        _ => {
            let text = format!("\"{key}\" needs {wide} numbers and has {}", all.len());
            Err(Mistake::at(node.id, text))
        }
    }
}

/// What people call an input. Between graphs, that is its name in the inner one.
fn name<'a>(node: &'a Node, input: &Input<'a>) -> &'a str {
    if input.name.is_empty() {
        name_of(node)
    } else {
        input.name
    }
}

/// One number in the place of several.
fn widened(code: String, from: Holds, to: Holds) -> String {
    match (from, to) {
        (Holds::Wide(1), Holds::Wide(wide)) if wide > 1 => format!("vec{wide}f({code})"),
        _ => code,
    }
}

/// Whether a value of the surface says "yes".
fn says_yes(node: &Node, key: &str) -> Result<bool, Mistake> {
    match node.values.get(key) {
        None => Ok(false),
        Some(Value::Text(text)) if text == "no" => Ok(false),
        Some(Value::Text(text)) if text == "yes" => Ok(true),
        Some(_) => Err(Mistake::at(
            node.id,
            format!("\"{key}\" is \"yes\" or \"no\""),
        )),
    }
}

fn literal(numbers: &[f32]) -> String {
    // The debug form always has a point or an exponent.
    let all: Vec<_> = numbers.iter().map(|n| format!("{n:?}f")).collect();
    match &all[..] {
        [one] => one.clone(),
        _ => format!("vec{}f({})", all.len(), all.join(", ")),
    }
}
