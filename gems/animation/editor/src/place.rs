//! Which states of a graph are shown: those of a layer, or those inside of one of them.

use ae_gem_animation::{Does, Graph, Machine};

/// How deep one can go.
const DEEP: usize = 16;

/// A layer, and the states into which one has gone from there, by their numbers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Place {
    pub layer: usize,
    states: [u16; DEEP],
    depth: u8,
}

impl Place {
    pub fn layer(layer: usize) -> Self {
        Self {
            layer,
            ..Self::default()
        }
    }

    pub fn is_top(self) -> bool {
        self.depth == 0
    }

    /// The states on the way, from the outside inwards.
    pub fn states(&self) -> impl Iterator<Item = usize> + '_ {
        self.states[..usize::from(self.depth)]
            .iter()
            .map(|s| usize::from(*s))
    }

    /// Inside of a state.
    pub fn inside(mut self, state: usize) -> Self {
        let depth = usize::from(self.depth);
        if let (Some(place), Ok(state)) = (self.states.get_mut(depth), u16::try_from(state)) {
            *place = state;
            self.depth += 1;
        }
        self
    }

    /// Only so many states deep.
    pub fn cut(mut self, depth: usize) -> Self {
        for state in self.states.iter_mut().skip(depth) {
            *state = 0;
        }
        self.depth = self.depth.min(depth as u8);
        self
    }

    /// One further out, and the state in which this is.
    pub fn out(self) -> Option<(Self, usize)> {
        let depth = usize::from(self.depth.checked_sub(1)?);
        Some((self.cut(depth), usize::from(self.states[depth])))
    }

    /// The states here.
    pub fn of(self, graph: &Graph) -> Option<&Machine> {
        let mut machine = &graph.layers.get(self.layer)?.machine;
        for state in self.states() {
            machine = match &machine.states.get(state)?.does {
                Does::Inside(inner) => inner,
                _ => return None,
            };
        }
        Some(machine)
    }

    /// The states here, to change them.
    pub fn of_mut(self, graph: &mut Graph) -> Option<&mut Machine> {
        let mut machine = &mut graph.layers.get_mut(self.layer)?.machine;
        for state in self.states() {
            machine = match &mut machine.states.get_mut(state)?.does {
                Does::Inside(inner) => inner,
                _ => return None,
            };
        }
        Some(machine)
    }

    /// The nearest place that is there, from this one outwards.
    pub fn nearest(self, graph: &Graph) -> Self {
        let mut place = self;
        place.layer = place.layer.min(graph.layers.len().saturating_sub(1));
        while place.of(graph).is_none() {
            let Some((out, _)) = place.out() else { break };
            place = out;
        }
        place
    }

    /// The names of the states into which one has gone.
    pub fn names(self, graph: &Graph) -> Vec<String> {
        let depth = usize::from(self.depth);
        let all = (0..depth).filter_map(|depth| {
            let outer = self.cut(depth).of(graph)?;
            let state = usize::from(self.states[depth]);
            Some(outer.states.get(state)?.name.clone())
        });
        all.collect()
    }

    /// What is in front of the names of the states here while they run: `Air/`.
    pub fn path(self, graph: &Graph) -> String {
        let names = self.names(graph).into_iter();
        names.fold(String::new(), |path, name| path + &name + "/")
    }
}

/// Which state of a machine runs, by the whole name of the one that does.
pub fn running(machine: &Machine, path: &str, now: &str) -> Option<usize> {
    let own = now.strip_prefix(path)?;
    machine.states.iter().position(|state| {
        let rest = own.strip_prefix(state.name.as_str());
        rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_is_found_and_left_again() {
        let text = r#"{ "layers": [{ "states": [{ "name": "Go" }, { "name": "Air", "does": { "inside": {
            "states": [{ "name": "Fly" }, { "name": "Deep", "does": { "inside": { "states": [{ "name": "X" }] } } }]
        } } }] }] }"#;
        let graph = Graph::from_text(text).unwrap();
        let air = Place::layer(0).inside(1);
        let deep = air.inside(1);
        assert_eq!(deep.path(&graph), "Air/Deep/");
        assert_eq!(deep.of(&graph).unwrap().states[0].name, "X");
        assert_eq!(deep.out(), Some((air, 1)));
        assert_eq!(air.inside(0).nearest(&graph), air);
        assert_eq!(Place::layer(4).nearest(&graph), Place::layer(0));
        let top = Place::layer(0).of(&graph).unwrap();
        assert_eq!(running(top, "", "Air/Deep/X"), Some(1));
        assert_eq!(
            running(air.of(&graph).unwrap(), "Air/", "Air/Deep/X"),
            Some(1)
        );
        assert_eq!(running(top, "", "Airy"), None);
    }
}
