//! From a graph to WGSL.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::fmt::Write;

use astra_engine_client::render::SURFACE_WGSL;
use astra_engine_client::render::wgpu::naga;

use crate::nodes::{Holds, Input, NodeKind, Role, Unlinked, node_kind};
use crate::{End, Graph, Mistake, Node, Value};

/// What a graph becomes.
#[derive(Clone, Debug, PartialEq)]
pub struct Compiled {
    /// The function `surface` and what it calls. It is what a
    /// [`Kind`](astra_engine_client::render::Kind) needs.
    pub wgsl: String,
    /// What a material can set.
    pub parameters: Vec<Parameter>,
    /// How many words of 32 bits a material takes, for its parameters and what is
    /// [`fixed`](Self::fixed).
    pub words: u32,
    /// Words that are the same in every material. There are none after [`compile`], which puts
    /// numbers of the graph into the shader.
    pub fixed: Vec<(u32, f32)>,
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
const FRAME_WGSL: &str = include_str!("frame.wgsl");

const LIBRARY: &str = include_str!("library.wgsl");

/// Checks a graph and writes its shader.
///
/// # Errors
///
/// Tells the first mistake that keeps it from being drawn.
pub fn compile(graph: &Graph) -> Result<Compiled, Mistake> {
    write(graph, false)
}

/// The same for somebody who edits it. Its numbers are words of the material too, so that another
/// number needs no other shader. That is slower to draw.
pub(crate) fn compile_live(graph: &Graph) -> Result<Compiled, Mistake> {
    write(graph, true)
}

fn write(graph: &Graph, is_live: bool) -> Result<Compiled, Mistake> {
    let mut nodes = HashMap::with_capacity(graph.nodes.len());
    let mut ends = Vec::new();
    for node in &graph.nodes {
        let Some(kind) = node_kind(&node.kind) else {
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
        parameters: Vec::new(),
        words: 0,
        live: is_live.then(Live::default),
    };
    let mut order = writer.order(end)?;
    // Parameters first, by their numbers, and they need nothing before them. So a new node does
    // not move the words of older ones, which the last shader still reads for a moment.
    order.sort_by_key(|id| match writer.nodes[id].1.role {
        Role::Parameter => (0, *id),
        _ => (1, 0),
    });
    writer.place_fixed();
    for id in order {
        writer.node(id)?;
    }
    writer.finish(end)
}

/// Where the numbers of a graph are among the words of a material.
#[derive(Default)]
struct Live {
    /// The first word of each number or direction, by node and key.
    places: HashMap<(u64, &'static str), u32>,
    end: u32,
    fixed: Vec<(u32, f32)>,
}

/// The parameters have room to grow before the numbers have to move.
const ROOM: u32 = 32;

/// A finished output: WGSL that can be used many times, and what it is.
#[derive(Clone, Debug)]
struct Made {
    code: String,
    holds: Holds,
}

struct Writer<'a> {
    nodes: HashMap<u64, (&'a Node, &'static NodeKind)>,
    links: HashMap<&'a End, &'a End>,
    body: String,
    /// The variable that holds something, by its WGSL, so that nothing is worked out twice.
    known: HashMap<String, String>,
    done: HashMap<(u64, &'static str), Made>,
    /// The outputs that have a link.
    used: HashSet<(u64, &'a str)>,
    needs: BTreeSet<&'static str>,
    parameters: Vec<Parameter>,
    words: u32,
    /// Only while somebody edits it.
    live: Option<Live>,
}

impl Writer<'_> {
    /// Every number that the graph can have gets words, by the numbers of the nodes. So neither
    /// links nor new nodes move them while the last shader still reads them.
    fn place_fixed(&mut self) {
        let Some(live) = &mut self.live else { return };
        let mut nodes: Vec<_> = self
            .nodes
            .iter()
            .map(|(id, (_, kind))| (*id, *kind))
            .collect();
        nodes.sort_unstable_by_key(|(id, _)| *id);
        let own = nodes
            .iter()
            .filter(|(_, kind)| kind.role == Role::Parameter);
        live.end = (own.count() as u32 * 3).next_multiple_of(ROOM);
        for (id, kind) in nodes {
            let own = (kind.role == Role::Fixed).then_some("value");
            for key in own.into_iter().chain(kind.inputs.iter().map(|i| i.key)) {
                live.places.insert((id, key), live.end);
                live.end += 4;
            }
        }
    }

    /// The WGSL of numbers of the graph.
    fn fixed(&mut self, id: u64, key: &'static str, numbers: &[f32]) -> String {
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

    fn node(&mut self, id: u64) -> Result<(), Mistake> {
        let (node, kind) = self.nodes[&id];
        self.needs.extend(kind.needs);
        match kind.role {
            Role::Surface => return Ok(()),
            Role::Fixed => {
                let output = kind.outputs[0];
                let Holds::Wide(wide) = output.holds else {
                    return Err(Mistake::at(id, "it cannot have a fixed value"));
                };
                let numbers = numbers(node, "value", wide, &[0.0])?;
                let code = self.fixed(id, "value", &numbers);
                self.keep(id, output.key, code, output.holds);
                return Ok(());
            }
            Role::Parameter => return self.parameter(node, kind),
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
        for input in kind.inputs {
            let holds = if input.holds == Holds::Fit {
                Holds::Wide(wide)
            } else {
                input.holds
            };
            all.push((input.key, self.input(node, input, holds)?));
        }
        let fill = |code: &str, it: &str| {
            let mut code = code.replace("over(", &format!("over{wide}("));
            for (key, value) in &all {
                code = code.replace(&format!("{{{key}}}"), value);
            }
            code.replace("{it}", it)
        };
        let it = if kind.body.is_empty() {
            String::new()
        } else {
            self.variable(fill(kind.body, ""))
        };
        for output in kind.outputs {
            let holds = if output.holds == Holds::Fit {
                Holds::Wide(wide)
            } else {
                output.holds
            };
            // Only what somebody asks for.
            if self.used.contains(&(id, output.key)) {
                self.keep(id, output.key, fill(output.code, &it), holds);
            }
        }
        Ok(())
    }

    fn parameter(&mut self, node: &Node, kind: &'static NodeKind) -> Result<(), Mistake> {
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
        // Two nodes with one name are the same parameter.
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
        self.keep(node.id, output.key, code, output.holds);
        Ok(())
    }

    /// Remembers an output, in a variable.
    fn keep(&mut self, id: u64, key: &'static str, code: String, holds: Holds) {
        let code = self.variable(code);
        self.done.insert((id, key), Made { code, holds });
    }

    fn variable(&mut self, code: String) -> String {
        if let Some(known) = self.known.get(&code) {
            return known.clone();
        }
        let name = format!("v{}", self.known.len());
        _ = writeln!(self.body, "    let {name} = {code};");
        self.known.insert(code, name.clone());
        name
    }

    fn made(&self, node: &Node, input: &Input) -> Option<&Made> {
        let from = self.links.get(&End(node.id, input.key.into()))?;
        // Shorter lives fit in place of 'static here.
        let done: &HashMap<(u64, &str), Made> = &self.done;
        done.get(&(from.0, from.1.as_str()))
    }

    fn width(&self, node: &Node, input: &Input) -> Result<u8, Mistake> {
        if let Some(made) = self.made(node, input) {
            return match made.holds {
                Holds::Wide(wide) => Ok(wide),
                _ => Err(Mistake::at(
                    node.id,
                    format!("\"{}\" needs numbers and not a texture", input.name),
                )),
            };
        }
        Ok(match node.values.get(input.key) {
            Some(Value::Numbers(all)) => all.len().clamp(1, 4) as u8,
            _ => 1,
        })
    }

    /// The WGSL of an input that has to hold this.
    fn input(&mut self, node: &Node, input: &Input, holds: Holds) -> Result<String, Mistake> {
        if let Some(made) = self.made(node, input) {
            return match (made.holds, holds) {
                (a, b) if a == b => Ok(made.code.clone()),
                (Holds::Wide(1), Holds::Wide(wide)) => Ok(format!("vec{wide}f({})", made.code)),
                (Holds::Wide(a), Holds::Wide(b)) => Err(Mistake::at(
                    node.id,
                    format!("\"{}\" needs {b} numbers and gets {a}", input.name),
                )),
                _ => Err(Mistake::at(
                    node.id,
                    format!("numbers and textures are mixed up at \"{}\"", input.name),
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

    fn finish(mut self, end: u64) -> Result<Compiled, Mistake> {
        let (node, kind) = self.nodes[&end];
        let mut wgsl = String::new();
        for part in LIBRARY.split("//# ").skip(1) {
            let (name, code) = part.split_once('\n').unwrap_or((part, ""));
            if self.needs.contains(name.trim()) {
                wgsl += code;
            }
        }
        wgsl += "fn surface(at: Pixel) -> Surface {\n";
        wgsl += &self.body;
        wgsl += "    var out: Surface;\n";
        for input in kind.inputs {
            let value = self.input(node, input, input.holds)?;
            _ = writeln!(wgsl, "    out.{} = {value};", input.key);
        }
        wgsl += "    return out;\n}\n";
        check(&wgsl)?;
        let (end, fixed) = self
            .live
            .map_or((0, Vec::new()), |live| (live.end, live.fixed));
        Ok(Compiled {
            wgsl,
            parameters: self.parameters,
            words: self.words.max(end),
            fixed,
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

fn literal(numbers: &[f32]) -> String {
    // The debug form always has a point or an exponent.
    let all: Vec<_> = numbers.iter().map(|n| format!("{n:?}f")).collect();
    match &all[..] {
        [one] => one.clone(),
        _ => format!("vec{}f({})", all.len(), all.join(", ")),
    }
}
