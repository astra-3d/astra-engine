//! Changes of a graph.

use std::collections::{BTreeMap, BTreeSet};

use ae_gem_material_client::{
    End, Graph, Group, Holds, Library, Link, Node, Role, Value, node_kind,
};

/// A name that nothing in the graph has yet.
fn free_name(graph: &Graph, wish: &str) -> String {
    let is_taken = |name: &str| {
        let mut names = graph.nodes.iter().filter_map(|n| name_of(n));
        names.any(|own| own == name)
    };
    let mut all = (1..).map(|i| match i {
        1 => wish.to_owned(),
        i => format!("{wish} {i}"),
    });
    all.find(|name| !is_taken(name)).unwrap_or_default()
}

/// The name of a node for a value that materials can set.
pub fn name_of(node: &Node) -> Option<&str> {
    match node.values.get("name") {
        Some(Value::Text(name)) => Some(name),
        _ => None,
    }
}

fn is_parameter(node: &Node) -> bool {
    let kind = node_kind(&node.kind);
    kind.is_some_and(|kind| matches!(kind.role, Role::Parameter | Role::Taken | Role::Given))
}

/// Adds a node of a kind, with a name if it needs one.
pub fn add(graph: &mut Graph, kind: &str, at: [f32; 2]) -> u64 {
    let id = graph.add(kind);
    if graph.node(id).is_some_and(is_parameter) {
        let wish = match kind {
            "input" => "Input",
            "output" => "Output",
            "own-color" => "Colour",
            "own-texture" => "Texture",
            _ => "Number",
        };
        let name = free_name(graph, wish);
        graph.set(id, "name", Value::Text(name));
    }
    if let Some(node) = graph.nodes.iter_mut().find(|n| n.id == id) {
        node.at = at;
    }
    id
}

/// Moves nodes and notes, and the bends of links between them.
pub fn shift(graph: &mut Graph, ids: &BTreeSet<u64>, by: [f32; 2]) {
    let go = |at: &mut [f32; 2]| *at = [at[0] + by[0], at[1] + by[1]];
    let nodes = graph.nodes.iter_mut().filter(|n| ids.contains(&n.id));
    nodes.for_each(|node| go(&mut node.at));
    let notes = graph.notes.iter_mut().filter(|n| ids.contains(&n.id));
    notes.for_each(|note| go(&mut note.at));
    for link in &mut graph.links {
        if ids.contains(&link.from.0) && ids.contains(&link.to.0) {
            link.via.iter_mut().for_each(go);
        }
    }
}

/// Takes nodes and notes away, with everything that leads to them.
pub fn remove(graph: &mut Graph, ids: &BTreeSet<u64>) {
    graph.nodes.retain(|n| !ids.contains(&n.id));
    graph.notes.retain(|n| !ids.contains(&n.id));
    let stays = |link: &Link| !ids.contains(&link.from.0) && !ids.contains(&link.to.0);
    graph.links.retain(stays);
    for group in &mut graph.groups {
        group.nodes.retain(|id| !ids.contains(id));
    }
    graph.groups.retain(|group| !group.nodes.is_empty());
}

/// Puts nodes and notes of a graph, and the links between them, into another one or into itself.
/// Only one surface can be there, so another one stays behind. Returns their numbers.
pub fn copy(graph: &mut Graph, from: &Graph, ids: &BTreeSet<u64>, by: [f32; 2]) -> BTreeSet<u64> {
    let is_surface = |node: &Node| node_kind(&node.kind).is_some_and(|k| k.role == Role::Surface);
    let has_surface = graph.nodes.iter().any(is_surface);
    let place = |at: [f32; 2]| [at[0] + by[0], at[1] + by[1]];
    let mut new = BTreeMap::new();
    for node in from.nodes.iter().filter(|n| ids.contains(&n.id)) {
        if has_surface && is_surface(node) {
            continue;
        }
        let id = graph.free();
        new.insert(node.id, id);
        let mut node = Node {
            id,
            at: place(node.at),
            ..node.clone()
        };
        // Under one name there can be only one value.
        let same = name_of(&node).and_then(|name| {
            let mut others = graph.nodes.iter().filter(|n| is_parameter(n));
            others.find(|n| name_of(n) == Some(name)).cloned()
        });
        if let Some(same) = same.filter(|_| is_parameter(&node)) {
            if same.kind == node.kind {
                node.values = same.values;
            } else {
                let name = free_name(graph, name_of(&node).unwrap_or_default());
                node.values.insert("name".into(), Value::Text(name));
            }
        }
        graph.nodes.push(node);
    }
    for note in from.notes.iter().filter(|n| ids.contains(&n.id)) {
        let id = graph.free();
        new.insert(note.id, id);
        let mut note = note.clone();
        (note.id, note.at) = (id, place(note.at));
        graph.notes.push(note);
    }
    for link in &from.links {
        if let (Some(a), Some(b)) = (new.get(&link.from.0), new.get(&link.to.0)) {
            graph.links.push(Link {
                from: End(*a, link.from.1.clone()),
                to: End(*b, link.to.1.clone()),
                via: link.via.iter().copied().map(place).collect(),
            });
        }
    }
    for group in &from.groups {
        let nodes: Vec<u64> = group
            .nodes
            .iter()
            .filter_map(|id| new.get(id).copied())
            .collect();
        if nodes.len() == group.nodes.len() {
            let name = group.name.clone();
            graph.groups.push(Group { name, nodes });
        }
    }
    new.into_values().collect()
}

/// Puts nodes into a frame with a name, and out of those where they were.
pub fn group(graph: &mut Graph, ids: &BTreeSet<u64>, name: &str) {
    ungroup_only(graph, ids);
    let nodes: Vec<u64> = graph.nodes.iter().map(|n| n.id).collect();
    let nodes: Vec<u64> = nodes.into_iter().filter(|id| ids.contains(id)).collect();
    if !nodes.is_empty() {
        let name = name.to_owned();
        graph.groups.push(Group { name, nodes });
    }
}

fn ungroup_only(graph: &mut Graph, ids: &BTreeSet<u64>) {
    for group in &mut graph.groups {
        group.nodes.retain(|id| !ids.contains(id));
    }
    graph.groups.retain(|group| !group.nodes.is_empty());
}

/// Takes the frames away in which one of these nodes is.
pub fn ungroup(graph: &mut Graph, ids: &BTreeSet<u64>) {
    let stays = |group: &Group| !group.nodes.iter().any(|id| ids.contains(id));
    graph.groups.retain(stays);
}

/// Sets a value of a node, or takes it away so that the default is back. Nodes with the same name
/// are the same parameter, so all of them get it.
pub fn set(graph: &mut Graph, id: u64, key: &str, value: Option<Value>) {
    let Some(node) = graph.node(id).cloned() else {
        return;
    };
    let name = name_of(&node).filter(|_| is_parameter(&node));
    let (same_name, taken) = match (key, &value) {
        // It becomes the same as another one with that name.
        ("name", Some(Value::Text(new))) => {
            let others = graph
                .nodes
                .iter()
                .filter(|n| n.id != id && n.kind == node.kind);
            let same = others
                .into_iter()
                .find(|n| name_of(n) == Some(new))
                .cloned();
            (None, same)
        }
        _ => (name, None),
    };
    for node in &mut graph.nodes {
        let is_same = node.id == id
            || (is_parameter(node) && same_name.is_some() && name_of(node) == same_name);
        if !is_same {
            continue;
        }
        if let Some(taken) = &taken {
            node.values = taken.values.clone();
        } else if let Some(value) = &value {
            node.values.insert(key.to_owned(), value.clone());
        } else {
            node.values.remove(key);
        }
    }
}

/// So many nodes in a row are followed to find out how many numbers go through a link.
const DEEP: usize = 32;

/// How many numbers come out of a node, or nothing if it is a texture or a whole look.
fn wide(graph: &Graph, library: &Library, from: &End, deep: usize) -> Option<u8> {
    let node = graph.node(from.0)?;
    let form = library.form(node)?;
    let output = form.outputs.iter().find(|o| o.key == from.1)?;
    match output.holds {
        Holds::Wide(wide) => Some(wide),
        Holds::Texture | Holds::Look => None,
        Holds::Fit if deep == 0 => Some(1),
        Holds::Fit => {
            let own = form.inputs.iter().filter(|i| i.holds == Holds::Fit);
            let wides = own.map(|input| {
                let mut links = graph.links.iter();
                let link = links.find(|l| l.to.0 == node.id && l.to.1 == input.key);
                match (link, node.values.get(&input.key)) {
                    (Some(link), _) => wide(graph, library, &link.from, deep - 1).unwrap_or(1),
                    (None, Some(Value::Numbers(all))) => all.len().clamp(1, 4) as u8,
                    _ => 1,
                }
            });
            Some(wides.max().unwrap_or(1))
        }
    }
}

/// Takes nodes out into a graph of its own. What leads into them becomes its inputs, and what
/// leads out its outputs. In their place comes a node with the other file. What materials can set
/// stays outside, and is an input too.
///
/// # Errors
///
/// Says why it cannot be done. Nothing has changed then.
pub fn take_out(
    graph: &mut Graph,
    library: &Library,
    ids: &BTreeSet<u64>,
    file: &str,
) -> Result<(Graph, u64), &'static str> {
    let moves = |node: &&Node| {
        ids.contains(&node.id)
            && node.kind != "surface"
            && node_kind(&node.kind).is_some_and(|k| k.role != Role::Parameter)
    };
    let inner: BTreeSet<u64> = graph.nodes.iter().filter(moves).map(|n| n.id).collect();
    if inner.is_empty() {
        return Err("Select the nodes that become a file of their own.");
    }
    let own = || graph.nodes.iter().filter(|n| inner.contains(&n.id));
    let mut part = Graph {
        nodes: own().cloned().collect(),
        ..Graph::default()
    };
    let name_at = |end: &End, is_input: bool| {
        let node = graph.node(end.0);
        // A value of the material keeps its name.
        if let Some(name) = node.filter(|n| is_parameter(n)).and_then(name_of) {
            return name.to_owned();
        }
        let form = node.and_then(|node| library.form(node));
        let ports = form.map(|f| if is_input { f.inputs } else { f.outputs });
        let mut ports = ports.unwrap_or_default().into_iter();
        let port = ports.find(|p| p.key == end.1);
        port.map_or_else(|| "Value".into(), |port| port.name)
    };
    let [left, top, right] = own().fold([f32::MAX, f32::MAX, f32::MIN], |b, n| {
        [b[0].min(n.at[0]), b[1].min(n.at[1]), b[2].max(n.at[0])]
    });
    let id = graph.free();
    // The ends outside, each once, with the name that it has inside and its node there.
    let mut into: Vec<(End, String, u64)> = Vec::new();
    let mut out: Vec<(End, String)> = Vec::new();
    let mut links = Vec::new();
    for link in &graph.links {
        match (inner.contains(&link.from.0), inner.contains(&link.to.0)) {
            (true, true) => part.links.push(link.clone()),
            (false, false) => links.push(link.clone()),
            (false, true) => {
                let known = into.iter().find(|(from, ..)| *from == link.from);
                let node = if let Some((.., node)) = known {
                    *node
                } else {
                    let source = graph.node(link.from.0);
                    let is_value = source.is_some_and(is_parameter);
                    let end = if is_value { &link.from } else { &link.to };
                    let name = free_name(&part, &name_at(end, !is_value));
                    let node = Node {
                        id: part.free(),
                        at: [left - 260.0, top + into.len() as f32 * 90.0],
                        ..match (wide(graph, library, &link.from, DEEP), source) {
                            (Some(wide), _) => Node {
                                kind: "input".into(),
                                values: BTreeMap::from([(
                                    "value".into(),
                                    Value::Numbers(vec![0.0; usize::from(wide)]),
                                )]),
                                ..Node::default()
                            },
                            // The file could set it too, so it has the same node.
                            (None, Some(source)) if source.kind == "own-texture" => source.clone(),
                            _ => {
                                return Err(
                                    "A whole look cannot lead into a part. Select the nodes that it comes from too.",
                                );
                            }
                        }
                    };
                    let node_id = node.id;
                    part.nodes.push(node);
                    part.set(node_id, "name", Value::Text(name.clone()));
                    into.push((link.from.clone(), name, node_id));
                    node_id
                };
                part.links.push(Link {
                    from: End(node, "out".into()),
                    to: link.to.clone(),
                    via: Vec::new(),
                });
            }
            (true, false) => {
                let known = out.iter().find(|(from, _)| *from == link.from);
                let name = if let Some((_, name)) = known {
                    name.clone()
                } else {
                    if wide(graph, library, &link.from, DEEP).is_none() {
                        return Err("Only numbers and colours can lead out of a part.");
                    }
                    let name = free_name(&part, &name_at(&link.from, false));
                    let node = part.free();
                    part.nodes.push(Node {
                        id: node,
                        kind: "output".into(),
                        at: [right + 260.0, top + out.len() as f32 * 90.0],
                        ..Node::default()
                    });
                    part.set(node, "name", Value::Text(name.clone()));
                    part.links.push(Link {
                        from: link.from.clone(),
                        to: End(node, "a".into()),
                        via: Vec::new(),
                    });
                    out.push((link.from.clone(), name.clone()));
                    name
                };
                links.push(Link {
                    from: End(id, name),
                    ..link.clone()
                });
            }
        }
    }
    if out.is_empty() {
        return Err("Nothing leads out of these nodes, so nobody could use them.");
    }
    links.extend(into.into_iter().map(|(from, name, _)| Link {
        from,
        to: End(id, name),
        via: Vec::new(),
    }));
    remove(graph, &inner);
    graph.links = links;
    graph.nodes.push(Node {
        id,
        kind: "part".into(),
        values: BTreeMap::from([("file".into(), Value::Text(file.to_owned()))]),
        at: [((left + right) * 0.5).round(), top],
    });
    Ok((part, id))
}

/// A graph that shows what comes out of one node, as light of its own so that nothing changes it.
pub fn only(graph: &Graph, library: &Library, id: u64) -> Option<Graph> {
    let form = library.form(graph.node(id)?)?;
    let output = form.outputs.first()?;
    let mut graph = graph.clone();
    let is_end = |node: &Node| node_kind(&node.kind).is_some_and(|k| k.role == Role::Surface);
    let end = graph.nodes.iter().find(|n| is_end(n)).map(|n| n.id);
    let end = end.unwrap_or_else(|| graph.add("surface"));
    let clear = graph.node(end)?.values.get("see-through").cloned();
    graph.links.retain(|link| link.to.0 != end);
    let surface = graph.nodes.iter_mut().find(|n| n.id == end)?;
    surface.values = clear
        .map(|v| ("see-through".into(), v))
        .into_iter()
        .collect();
    let key = output.key.as_str();
    if output.holds == Holds::Look {
        graph.link((id, key), (end, "look"));
        return Some(graph);
    }
    graph.set(end, "color", Value::Numbers(vec![0.0; 3]));
    graph.set(end, "roughness", Value::Number(1.0));
    let shown = graph.add("shown");
    if output.holds == Holds::Texture {
        let sample = graph.add("sample");
        graph.link((id, key), (sample, "texture"));
        graph.link((sample, "color"), (shown, "a"));
    } else {
        graph.link((id, key), (shown, "a"));
    }
    graph.link((shown, "out"), (end, "light"));
    Some(graph)
}

/// How nodes are put in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Order {
    /// Their left sides on one line.
    Left,
    Right,
    Top,
    Bottom,
    /// The same room between them, from left to right.
    Across,
    /// The same from top to bottom.
    Down,
    /// Each to the right of what leads to it.
    Columns,
}

/// Room between nodes in columns.
const ROOM: [f32; 2] = [72.0, 24.0];

/// Where nodes go, by where they are and how large: `[x, y, width, height]`.
pub fn ordered(
    graph: &Graph,
    all: &BTreeMap<u64, [f32; 4]>,
    order: Order,
) -> BTreeMap<u64, [f32; 2]> {
    let mut new: BTreeMap<u64, [f32; 2]> = all.iter().map(|(id, r)| (*id, [r[0], r[1]])).collect();
    let low = |i: usize| all.values().map(|r| r[i]).fold(f32::MAX, f32::min);
    let high = |i: usize| {
        all.values()
            .map(|r| r[i] + r[i + 2])
            .fold(f32::MIN, f32::max)
    };
    match order {
        Order::Left => new.values_mut().for_each(|at| at[0] = low(0)),
        Order::Top => new.values_mut().for_each(|at| at[1] = low(1)),
        Order::Right => (new.iter_mut()).for_each(|(id, at)| at[0] = high(0) - all[id][2]),
        Order::Bottom => (new.iter_mut()).for_each(|(id, at)| at[1] = high(1) - all[id][3]),
        Order::Across | Order::Down => {
            let i = usize::from(order == Order::Down);
            let mut row: Vec<u64> = all.keys().copied().collect();
            row.sort_by(|a, b| all[a][i].total_cmp(&all[b][i]));
            let taken: f32 = all.values().map(|r| r[i + 2]).sum();
            let gaps = row.len().saturating_sub(1).max(1) as f32;
            let gap = ((high(i) - low(i) - taken) / gaps).max(ROOM[1]);
            let mut next = low(i);
            for id in row {
                if let Some(at) = new.get_mut(&id) {
                    at[i] = next.round();
                }
                next += all[&id][i + 2] + gap;
            }
        }
        Order::Columns => {
            // The column of a node, counted from the right, is how many follow it at most.
            let mut columns: BTreeMap<u64, usize> = all.keys().map(|id| (*id, 0)).collect();
            // A graph that leads back to itself ends here too.
            for _ in 0..all.len() {
                let mut is_done = true;
                for link in &graph.links {
                    let Some(to) = columns.get(&link.to.0).copied() else {
                        continue;
                    };
                    if let Some(from) = columns.get_mut(&link.from.0)
                        && *from <= to
                    {
                        *from = to + 1;
                        is_done = false;
                    }
                }
                if is_done {
                    break;
                }
            }
            let mut rows: BTreeMap<usize, Vec<u64>> = BTreeMap::new();
            for (id, column) in columns {
                rows.entry(column).or_default().push(id);
            }
            let mut x = low(0);
            for mut own in rows.into_values().rev() {
                own.sort_by(|a, b| all[a][1].total_cmp(&all[b][1]));
                let wide = own.iter().map(|id| all[id][2]).fold(0.0, f32::max);
                let mut y = low(1);
                for id in own {
                    new.insert(id, [x.round(), y.round()]);
                    y += all[&id][3] + ROOM[1];
                }
                x += wide + ROOM[0];
            }
        }
    }
    new
}

/// Puts nodes at places. The bends of links between them are gone.
pub fn put(graph: &mut Graph, places: &BTreeMap<u64, [f32; 2]>) {
    for node in &mut graph.nodes {
        node.at = places.get(&node.id).copied().unwrap_or(node.at);
    }
    for link in &mut graph.links {
        if places.contains_key(&link.from.0) && places.contains_key(&link.to.0) {
            link.via.clear();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_parameters_have_names_of_their_own() {
        let mut graph = Graph::default();
        let all = [(); 2].map(|()| add(&mut graph, "own-color", [0.0; 2]));
        let names = all.map(|id| name_of(graph.node(id).unwrap()).unwrap().to_owned());
        assert_eq!(names, ["Colour", "Colour 2"]);
    }

    #[test]
    fn nodes_with_one_name_stay_the_same() {
        let mut graph = Graph::default();
        let a = add(&mut graph, "own-number", [0.0; 2]);
        set(&mut graph, a, "value", Some(2.0.into()));
        let copied = {
            let from = graph.clone();
            copy(&mut graph, &from, &[a].into(), [10.0, 0.0])
        };
        let b = *copied.first().unwrap();
        assert_eq!(graph.node(b).unwrap().at, [10.0, 0.0]);
        set(&mut graph, b, "value", Some(3.0.into()));
        assert_eq!(graph.node(a).unwrap().values, graph.node(b).unwrap().values);
        // With another name it is one of its own, and with the old one the same again.
        set(&mut graph, b, "name", Some("Other".into()));
        set(&mut graph, b, "value", Some(4.0.into()));
        let value = |graph: &Graph, id| graph.node(id).unwrap().values["value"].clone();
        assert_eq!(value(&graph, a), 3.0.into());
        set(&mut graph, b, "name", Some("Number".into()));
        assert_eq!(value(&graph, b), 3.0.into());
    }

    #[test]
    fn copies_have_links_and_frames_and_no_second_surface() {
        let mut graph = Graph::default();
        let surface = add(&mut graph, "surface", [0.0; 2]);
        let [a, b] = [(); 2].map(|()| add(&mut graph, "add", [0.0; 2]));
        graph.link((a, "out"), (b, "a"));
        graph.link((b, "out"), (surface, "color"));
        group(&mut graph, &[a, b].into(), "Both");
        let from = graph.clone();
        let new = copy(&mut graph, &from, &[surface, a, b].into(), [0.0; 2]);
        assert_eq!(new.len(), 2);
        assert_eq!((graph.nodes.len(), graph.links.len()), (5, 3));
        assert_eq!(graph.groups.len(), 2);
        remove(&mut graph, &new);
        assert_eq!(graph, from);
        ungroup(&mut graph, &[a].into());
        assert!(graph.groups.is_empty());
    }

    #[test]
    fn nodes_become_a_file_and_look_the_same() {
        let mut graph = Graph::default();
        let surface = add(&mut graph, "surface", [600.0, 0.0]);
        let own = add(&mut graph, "own-color", [0.0; 2]);
        let picture = add(&mut graph, "own-texture", [0.0, 200.0]);
        let sample = add(&mut graph, "sample", [200.0, 200.0]);
        let times = add(&mut graph, "multiply", [400.0, 0.0]);
        graph.link((picture, "out"), (sample, "texture"));
        graph.link((sample, "color"), (times, "a"));
        graph.link((own, "out"), (times, "b"));
        graph.link((times, "out"), (surface, "color"));
        graph.link((sample, "alpha"), (surface, "roughness"));
        let mut library = Library::default();
        let before = library.compile(&graph).unwrap();

        // With everything selected, what materials set and the surface stay where they are.
        let all = graph.nodes.iter().map(|n| n.id).collect();
        let (part, node) = take_out(&mut graph, &library, &all, "nodes/part.amaterial").unwrap();
        assert_eq!(graph.nodes.len(), 4);
        library.put("nodes/part.amaterial", &part.to_json());
        let form = library.form(graph.node(node).unwrap()).unwrap();
        assert_eq!((form.inputs.len(), form.outputs.len()), (3, 2), "{form:?}");
        let after = library.compile(&graph).unwrap();
        let names = |made: &ae_gem_material_client::Compiled| {
            let names = made.parameters.iter().map(|p| p.name.clone());
            names.collect::<BTreeSet<_>>()
        };
        assert_eq!(names(&before), names(&after));
        assert!(after.wgsl.contains("look_up(") && after.wgsl.contains(" * "));

        // Without anything that uses them, there is no part.
        let own = [own].into();
        assert!(take_out(&mut graph, &library, &own, "x.amaterial").is_err());
    }

    #[test]
    fn one_node_can_be_seen_alone() {
        let library = Library::default();
        let mut graph = Graph::default();
        let surface = add(&mut graph, "surface", [0.0; 2]);
        for kind in ["noise", "own-texture", "look", "uv", "own-color"] {
            let id = add(&mut graph, kind, [0.0; 2]);
            let alone = only(&graph, &library, id).unwrap();
            library.compile(&alone).unwrap();
        }
        assert!(only(&graph, &library, surface).is_none());
    }

    #[test]
    fn nodes_are_put_in_order() {
        let mut graph = Graph::default();
        let [a, b, c] = [(); 3].map(|()| add(&mut graph, "add", [0.0; 2]));
        graph.link((a, "out"), (b, "a"));
        graph.link((b, "out"), (c, "a"));
        graph.link((a, "out"), (c, "b"));
        let all = BTreeMap::from([
            (a, [50.0, 10.0, 100.0, 40.0]),
            (b, [0.0, 0.0, 80.0, 40.0]),
            (c, [20.0, 90.0, 60.0, 50.0]),
        ]);
        let xs = |order| ordered(&graph, &all, order).into_values().map(|at| at[0]);
        assert!(xs(Order::Left).eq([0.0; 3]));
        assert!(xs(Order::Right).eq([50.0, 70.0, 90.0]));
        assert!(xs(Order::Columns).eq([0.0, 172.0, 324.0]));
        let down = ordered(&graph, &all, Order::Down);
        assert_eq!([down[&b][1], down[&a][1]], [0.0, 64.0]);
    }
}
