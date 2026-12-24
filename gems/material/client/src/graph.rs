//! A graph as it is in its file.

use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Serialize};

/// What a material is made of: nodes, and links between them. A file that ends in `.amaterial`
/// has one as JSON.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Graph {
    /// Every node, those behind first.
    pub nodes: Vec<Node>,
    /// What goes where.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub links: Vec<Link>,
    /// Frames around nodes that belong together. They change nothing in the picture.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub groups: Vec<Group>,
    /// Texts for people.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<Note>,
}

/// Nodes in a frame with a name.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Group {
    /// What it says.
    pub name: String,
    /// The numbers of its nodes, each of which is in no other group.
    pub nodes: Vec<u64>,
}

/// A text beside the nodes.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Note {
    /// Its number, which no node and no other note has.
    pub id: u64,
    /// Where it is, and how large.
    pub at: [f32; 2],
    /// Width and height.
    pub size: [f32; 2],
    /// What it says.
    pub text: String,
}

/// One step of a [`Graph`].
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Node {
    /// Its number, which no other node of the graph has.
    pub id: u64,
    /// The key of a [`NodeKind`](crate::NodeKind), such as `multiply`.
    pub kind: String,
    /// Where it is shown.
    #[serde(default)]
    pub at: [f32; 2],
    /// Settings, and values of inputs without a link, by their keys. What is not here has its
    /// default.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub values: BTreeMap<String, Value>,
}

/// One end of a [`Link`]: a node, and the key of its input or output.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct End(pub u64, pub String);

/// Brings what a node gives to an input of another one.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Link {
    /// An output.
    pub from: End,
    /// An input. It can have only one link.
    pub to: End,
    /// Places that it is led through, so that it does not cross other things.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub via: Vec<[f32; 2]>,
}

/// A value in a file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Value {
    /// One number.
    Number(f32),
    /// Two to four numbers: a direction, a place or a colour.
    Numbers(Vec<f32>),
    /// A name, a choice or a file.
    Text(String),
}

/// Why a graph cannot be drawn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mistake {
    /// The node to look at, if it is about one.
    pub node: Option<u64>,
    /// What is wrong, for people.
    pub text: String,
}

impl Mistake {
    pub(crate) fn at(node: u64, text: impl Into<String>) -> Self {
        let node = Some(node);
        let text = text.into();
        Self { node, text }
    }
}

impl fmt::Display for Mistake {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.node {
            Some(node) => write!(f, "node {node}: {}", self.text),
            None => f.write_str(&self.text),
        }
    }
}

impl std::error::Error for Mistake {}

impl Graph {
    /// Reads the text of a file.
    ///
    /// # Errors
    ///
    /// Fails if it is not a graph. Whether it can be drawn is found out by
    /// [`compile`](crate::compile).
    pub fn from_json(text: &str) -> Result<Self, Mistake> {
        serde_json::from_str(text).map_err(|error| Mistake {
            node: None,
            text: format!("this is not a material: {error}"),
        })
    }

    /// The text for a file.
    pub fn to_json(&self) -> String {
        let mut text = serde_json::to_string_pretty(self).expect("nothing in it can fail");
        text.push('\n');
        text
    }

    /// The node with this number.
    pub fn node(&self, id: u64) -> Option<&Node> {
        self.nodes.iter().find(|node| node.id == id)
    }

    /// A number that is still free.
    pub fn free(&self) -> u64 {
        let nodes = self.nodes.iter().map(|node| node.id);
        let all = nodes.chain(self.notes.iter().map(|note| note.id));
        all.max().unwrap_or(0) + 1
    }

    /// Adds a node and returns its number.
    pub fn add(&mut self, kind: &str) -> u64 {
        let id = self.free();
        self.nodes.push(Node {
            id,
            kind: kind.into(),
            ..Node::default()
        });
        id
    }

    /// Sets a value of a node. Nothing happens without the node.
    pub fn set(&mut self, node: u64, key: &str, value: Value) {
        if let Some(node) = self.nodes.iter_mut().find(|n| n.id == node) {
            node.values.insert(key.into(), value);
        }
    }

    /// Links an output to an input, in place of what was there.
    pub fn link(&mut self, from: (u64, &str), to: (u64, &str)) {
        let end = |(node, key): (u64, &str)| End(node, key.into());
        let (from, to) = (end(from), end(to));
        self.links.retain(|link| link.to != to);
        let via = Vec::new();
        self.links.push(Link { from, to, via });
    }
}
