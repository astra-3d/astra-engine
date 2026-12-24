//! Changes of a graph.

use std::collections::{BTreeMap, BTreeSet};

use ae_gem_material_client::{End, Graph, Group, Link, Node, Role, Value, node_kind};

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
}
