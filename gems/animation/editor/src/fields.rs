//! Fields that show something of the graph and change it.

use std::rc::Rc;

use ae_editor::astra::reactive::{Signal, effect, signal, untrack};
use ae_editor::astra::ui::Element;
use ae_editor::astra::widgets::{NumberField, TextField, Toggle};
use ae_editor::kit;
pub use ae_editor::kit::{HIGH, head, named, row, title};
use ae_gem_animation::Graph;

use crate::open::Open;

/// A signal that is always what the graph says, and changes it when it is set. None if the graph
/// has nothing like it. `key` says what is changed, so that dragging is one step to undo.
pub fn bind<T: Clone + PartialEq + 'static>(
    open: Open,
    key: String,
    read: impl Fn(&Graph) -> Option<T> + 'static,
    write: impl Fn(&mut Graph, T) + 'static,
) -> Option<Signal<T>> {
    let now = Rc::new(move || open.graph.with(|g| read(g)));
    let value = signal(untrack(|| now())?);
    let seen = Rc::clone(&now);
    effect(move || {
        if let Some(now) = seen() {
            untrack(|| value.set_if_changed(now));
        }
    });
    effect(move || {
        let new = value.get();
        untrack(|| {
            if now().is_some_and(|now| now != new) {
                open.edit(&key, |g| write(g, new));
            }
        });
    });
    Some(value)
}

/// A number.
pub fn number(
    open: Open,
    name: String,
    [low, high]: [f64; 2],
    read: impl Fn(&Graph) -> Option<f32> + 'static,
    write: impl Fn(&mut Graph, f32) + 'static,
) -> Option<Element> {
    let value = bind(
        open,
        name.clone(),
        move |g| read(g).map(f64::from),
        move |g, v: f64| write(g, v as f32),
    )?;
    let field = NumberField::new(name, value, low..=high);
    Some(field.precision(2).unlabelled().into())
}

/// On or off.
pub fn switch(
    open: Open,
    name: String,
    read: impl Fn(&Graph) -> Option<bool> + 'static,
    write: impl Fn(&mut Graph, bool) + 'static,
) -> Option<Element> {
    let value = bind(open, String::new(), read, write)?;
    Some(Toggle::new(value).named(name).into())
}

/// A name or another text.
pub fn text(
    open: Open,
    name: String,
    read: impl Fn(&Graph) -> Option<String> + 'static,
    write: impl Fn(&mut Graph, String) + 'static,
) -> Option<Element> {
    let value = bind(open, name.clone(), read, write)?;
    Some(TextField::new(value).named(name).into())
}

/// One of several names. If the graph has another one, it is in the list too.
pub fn one_of(
    open: Open,
    name: &'static str,
    mut names: Vec<String>,
    read: impl Fn(&Graph) -> Option<String> + 'static,
    write: impl Fn(&mut Graph, String) + 'static,
) -> Option<Element> {
    let now = untrack(|| open.graph.with(|g| read(g)))?;
    if !names.contains(&now) {
        names.push(now);
    }
    let all: Rc<[String]> = names.into();
    let known = Rc::clone(&all);
    let index = bind(
        open,
        String::new(),
        move |g| read(g).and_then(|n| known.iter().position(|k| *k == n)),
        {
            let all = Rc::clone(&all);
            move |g, i: usize| {
                if let Some(name) = all.get(i) {
                    write(g, name.clone());
                }
            }
        },
    )?;
    let shown: Vec<&str> = all
        .iter()
        .map(|n| if n.is_empty() { "None" } else { n })
        .collect();
    Some(kit::choice(name, &shown, index))
}
