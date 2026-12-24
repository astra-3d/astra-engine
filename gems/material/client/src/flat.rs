//! Puts the graphs that are inside of a graph in the place of their nodes.
//!
//! After that there is one graph, so that nothing is worked out twice and what nobody asks for
//! falls away, just as if somebody had drawn all of it in one file.

use std::collections::{BTreeMap, HashMap, HashSet};

use crate::library::{DEEP, Item, Library, UV, file_of, name_of, width_of};
use crate::nodes::{Holds, MOVED, Role, Unlinked, node_kind};
use crate::{End, Graph, Link, Mistake, Node, Value};

/// Nodes of inner graphs have numbers from here on.
pub(crate) const INNER: u64 = 1 << 40;
/// So many nodes are more than anybody means to have.
const MOST: usize = 10_000;

/// A graph without others in it.
#[derive(Default)]
pub(crate) struct Flat {
    pub graph: Graph,
    /// Where nodes of inner graphs are from: the node of the outer graph, the file and the number
    /// there.
    origins: HashMap<u64, (u64, String, u64)>,
    /// The names of textures of inner graphs, by what they stand for.
    textures: BTreeMap<String, (String, Value)>,
    next: u64,
}

/// Where a graph is put.
struct Site<'a> {
    /// The node of the outermost graph.
    top: u64,
    file: &'a str,
    /// The values of the node, and those of the files between it and the graph.
    values: &'a BTreeMap<String, Value>,
    presets: BTreeMap<&'a str, &'a Value>,
    /// The inputs that have a link.
    linked: HashSet<&'a str>,
}

/// The ends that a graph has for those outside.
#[derive(Default)]
struct Ends {
    ins: HashMap<String, Vec<End>>,
    outs: HashMap<String, End>,
}

fn end(id: u64, key: &str) -> End {
    End(id, key.into())
}

impl Flat {
    /// Returns nothing if there are no graphs inside, and the graph can be used as it is.
    pub fn of(graph: &Graph, library: &Library) -> Result<Option<Self>, Mistake> {
        let has = |role| {
            let mut kinds = graph.nodes.iter().filter_map(|n| node_kind(&n.kind));
            kinds.any(|kind| kind.role == role)
        };
        let is_material = has(Role::Surface);
        if !has(Role::Part) && (is_material || !has(Role::Given)) {
            return Ok(None);
        }
        let mut flat = Self {
            next: INNER,
            ..Self::default()
        };
        let ends = flat.put(graph, library, None, 0)?;
        if !is_material {
            flat.show(graph, &ends, library);
        }
        Ok(Some(flat))
    }

    /// The mistake as somebody sees it who only has the outer graph.
    pub fn told(&self, mistake: Mistake) -> Mistake {
        match mistake.node.and_then(|id| self.origins.get(&id)) {
            Some((top, file, inner)) => Mistake {
                node: Some(*top),
                text: format!("{file}: node {inner}: {}", mistake.text),
            },
            None => mistake,
        }
    }

    /// The node of the outer graph that a node is from.
    pub fn top(&self, id: u64) -> u64 {
        self.origins.get(&id).map_or(id, |(top, ..)| *top)
    }

    /// Something to look at for a graph that is only made to be used by others: its first output.
    fn show(&mut self, graph: &Graph, ends: &Ends, library: &Library) {
        let given = graph.nodes.iter().filter(|n| n.kind == "output");
        let first = given.min_by(|a, b| a.at[1].total_cmp(&b.at[1]));
        let Some(from) = first.and_then(|n| ends.outs.get(name_of(n))) else {
            return;
        };
        let holds = self.graph.node(from.0).and_then(|node| {
            let form = library.form(node)?;
            let output = form.outputs.iter().find(|o| o.key == from.1)?;
            Some(output.holds)
        });
        let surface = self.add("surface", None);
        let to = if holds == Some(Holds::Look) {
            end(surface, "look")
        } else {
            let shown = self.add("shown", None);
            self.link(end(shown, "out"), end(surface, "color"));
            end(shown, "a")
        };
        self.link(from.clone(), to);
    }

    fn add(&mut self, kind: &str, from: Option<(u64, &str, u64)>) -> u64 {
        let id = self.next;
        self.next += 1;
        self.graph.nodes.push(Node {
            id,
            kind: kind.into(),
            ..Node::default()
        });
        if let Some((top, file, inner)) = from {
            self.origins.insert(id, (top, file.to_owned(), inner));
        }
        id
    }

    fn link(&mut self, from: End, to: End) {
        let via = Vec::new();
        self.graph.links.push(Link { from, to, via });
    }

    fn put(
        &mut self,
        graph: &Graph,
        library: &Library,
        site: Option<&Site<'_>>,
        deep: usize,
    ) -> Result<Ends, Mistake> {
        // Mistakes are told with the outer node, and the place inside.
        let wrong = |node: u64, text: String| match site {
            Some(site) => Mistake::at(site.top, format!("{}: node {node}: {text}", site.file)),
            None => Mistake::at(node, text),
        };
        let mut ends = Ends::default();
        // For nodes that are something else now: where their links go to and come from.
        let mut ins: HashMap<(u64, &str), Vec<End>> = HashMap::new();
        let mut outs: HashMap<(u64, String), End> = HashMap::new();
        let mut parts: HashMap<u64, Ends> = HashMap::new();
        let mut ids: HashMap<u64, u64> = HashMap::new();
        let mut given: Vec<(u64, &str, &Node)> = Vec::new();
        let linked: HashSet<(u64, &str)> = (graph.links.iter())
            .map(|l| (l.to.0, l.to.1.as_str()))
            .collect();
        let has_own_uv = graph.nodes.iter().any(|node| {
            let kind = node_kind(&node.kind);
            let is_input = kind.is_some_and(|k| matches!(k.role, Role::Parameter | Role::Taken));
            is_input && name_of(node) == UV
        });
        // Without a link, it stays what the mesh has.
        let has_uv = !has_own_uv && site.is_some_and(|site| site.linked.contains(UV));
        // By their numbers, so that a new node does not move what others have in the shader.
        let mut nodes: Vec<&Node> = graph.nodes.iter().collect();
        nodes.sort_by_key(|node| node.id);
        for node in nodes {
            let Some(kind) = node_kind(&node.kind) else {
                let text = format!("there is no kind of node called \"{}\"", node.kind);
                return Err(wrong(node.id, text));
            };
            if self.graph.nodes.len() >= MOST {
                return Err(wrong(node.id, "there are too many nodes".into()));
            }
            let (name, inner) = (name_of(node), node.id);
            let id = match site {
                None => node.id,
                Some(_) => {
                    self.next += 1;
                    self.next - 1
                }
            };
            if ids.insert(node.id, id).is_some() {
                return Err(wrong(node.id, "two nodes have this number".into()));
            }
            if let Some(site) = site {
                self.origins
                    .insert(id, (site.top, site.file.to_owned(), inner));
            }
            let mut new = Node { id, ..node.clone() };
            match (kind.role, site) {
                (Role::Part, _) => {
                    let Some(file) = file_of(node) else {
                        return Err(wrong(node.id, "it needs a file".into()));
                    };
                    if deep >= DEEP {
                        let text = format!("{file} is inside of itself, or too deep");
                        return Err(wrong(node.id, text));
                    }
                    let (inside, presets) =
                        library.graph(file).map_err(|m| wrong(node.id, m.text))?;
                    let own = graph.links.iter().filter(|l| l.to.0 == node.id);
                    let mut own: HashSet<&str> = own.map(|l| l.to.1.as_str()).collect();
                    let passes_uv = has_uv && !own.contains(UV);
                    if passes_uv {
                        own.insert(UV);
                    }
                    let place = Site {
                        top: site.map_or(node.id, |site| site.top),
                        file,
                        values: &node.values,
                        presets,
                        linked: own,
                    };
                    let mut made = self.put(inside, library, Some(&place), deep + 1)?;
                    if passes_uv && let Some(all) = made.ins.remove(UV) {
                        ends.ins.entry(UV.into()).or_default().extend(all);
                    }
                    parts.insert(node.id, made);
                    continue;
                }
                (Role::Given, _) => {
                    if name.is_empty() {
                        return Err(wrong(node.id, "it needs a name".into()));
                    }
                    given.push((id, name, node));
                    continue;
                }
                (Role::Parameter | Role::Taken, Some(site)) => {
                    if name.is_empty() {
                        return Err(wrong(node.id, "it needs a name".into()));
                    }
                    if name == "file" {
                        let text = "inside of another graph, nothing can be called \"file\"";
                        return Err(wrong(node.id, text.into()));
                    }
                    let holds = match kind.role {
                        Role::Taken => Holds::Wide(width_of(node)),
                        _ => kind.outputs[0].holds,
                    };
                    let values = site.values.get(name);
                    let value = values.or(site.presets.get(name).copied());
                    let value = value.or(node.values.get("value")).cloned();
                    let is_linked = site.linked.contains(name);
                    let Holds::Wide(wide) = holds else {
                        if is_linked {
                            new.kind = "as-texture".into();
                            new.values.remove("value");
                            ends.ins.entry(name.into()).or_default().push(end(id, "a"));
                        } else {
                            let value = value.unwrap_or(Value::Text(String::new()));
                            let name = self.texture(site.file, name, &value, node);
                            new.values.insert("name".into(), Value::Text(name));
                            new.values.insert("value".into(), value);
                        }
                        self.graph.nodes.push(new);
                        continue;
                    };
                    new.kind = format!("as-{wide}");
                    let none = if kind.key == "own-color" { 1.0 } else { 0.0 };
                    let value = value.unwrap_or(Value::Number(none));
                    new.values = BTreeMap::from([
                        ("name".to_owned(), Value::Text(name.to_owned())),
                        ("a".to_owned(), value),
                    ]);
                    ends.ins.entry(name.into()).or_default().push(end(id, "a"));
                }
                (Role::Surface, Some(site)) => {
                    new.kind = "look".into();
                    ends.outs.insert("look".into(), end(id, "out"));
                    let moved = self.add("as-3", Some((site.top, site.file, inner)));
                    ins.insert((node.id, MOVED), vec![end(moved, "a")]);
                    ends.outs.insert(MOVED.into(), end(moved, "out"));
                }
                _ if has_uv && kind.key == UV => {
                    new.kind = "as-2".into();
                    ends.ins.entry(UV.into()).or_default().push(end(id, "a"));
                }
                _ if has_uv => {
                    let is_uv = |unlinked| unlinked == Unlinked::Code("at.uv");
                    let own = kind.inputs.iter().filter(|input| is_uv(input.unlinked));
                    let mut keys: Vec<String> = own.map(|input| input.key.to_owned()).collect();
                    if let Some(Ok(Item::Code(code))) = file_of(node).map(|f| library.item(f)) {
                        let own = code.inputs().into_iter();
                        let own = own.filter(|input| is_uv(input.unlinked));
                        keys.extend(own.map(|input| input.key.to_owned()));
                    }
                    keys.retain(|key| !linked.contains(&(inner, key.as_str())));
                    let all = ends.ins.entry(UV.into()).or_default();
                    all.extend(keys.iter().map(|key| end(id, key)));
                }
                _ => {}
            }
            self.graph.nodes.push(new);
        }
        for (id, made) in &mut parts {
            outs.extend(made.outs.drain().map(|(key, from)| ((*id, key), from)));
        }
        let from_of = |from: &End| -> Result<End, Mistake> {
            if let Some(end) = outs.get(&(from.0, from.1.clone())) {
                return Ok(end.clone());
            }
            if parts.contains_key(&from.0) {
                return Err(wrong(
                    from.0,
                    format!("it has nothing called \"{}\"", from.1),
                ));
            }
            let Some(id) = ids.get(&from.0) else {
                let text = "a link leads to a node that is not there";
                return Err(wrong(from.0, text.into()));
            };
            Ok(end(*id, &from.1))
        };
        for (id, name, node) in given {
            let link = graph.links.iter().find(|l| l.to.0 == node.id);
            let from = if let Some(link) = link {
                from_of(&link.from)?
            } else {
                let value = node.values.get("a").cloned().unwrap_or(Value::Number(0.0));
                let wide = match &value {
                    Value::Numbers(all) => all.len().clamp(1, 4),
                    _ => 1,
                };
                self.graph.nodes.push(Node {
                    id,
                    kind: format!("as-{wide}"),
                    values: BTreeMap::from([("a".to_owned(), value)]),
                    ..Node::default()
                });
                end(id, "out")
            };
            ends.outs.insert(name.to_owned(), from);
        }
        for link in &graph.links {
            let (id, key) = (link.to.0, link.to.1.as_str());
            if graph.node(id).is_some_and(|node| node.kind == "output") {
                continue;
            }
            let from = from_of(&link.from)?;
            let to = if let Some(made) = parts.get(&id) {
                match made.ins.get(key) {
                    Some(all) => all.clone(),
                    // Nothing in it needs coordinates, which is no mistake.
                    None if key == UV => continue,
                    None => return Err(wrong(id, format!("it has nothing called \"{key}\""))),
                }
            } else if let Some(all) = ins.get(&(id, key)) {
                all.clone()
            } else if let Some(id) = ids.get(&id) {
                vec![end(*id, key)]
            } else {
                let text = "a link leads to a node that is not there";
                return Err(wrong(id, text.into()));
            };
            for to in to {
                self.link(from.clone(), to);
            }
        }
        Ok(ends)
    }

    /// A name for a texture of an inner graph, which the material can set too. The same texture of
    /// the same file has the same one.
    fn texture(&mut self, file: &str, name: &str, value: &Value, node: &Node) -> String {
        let stem = file.rsplit('/').next().unwrap_or(file);
        let stem = stem.split('.').next().unwrap_or(stem);
        // What it holds decides about the texture as well.
        let holds = matches!(node.values.get("holds"), Some(Value::Text(t)) if t == "numbers");
        let is_it = (format!("{file} {name} {holds}"), value.clone());
        for i in 1.. {
            let wish = match i {
                1 => format!("{stem}: {name}"),
                i => format!("{stem}: {name} {i}"),
            };
            let known = self.textures.entry(wish.clone());
            if *known.or_insert_with(|| is_it.clone()) == is_it {
                return wish;
            }
        }
        unreachable!("there is always another number")
    }
}
