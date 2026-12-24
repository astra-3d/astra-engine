//! What one can try in the preview: how fast the character goes, and the values of the graph.

use ae_editor::astra::reactive::{Signal, effect, signal, untrack};
use ae_editor::astra::ui::Element;
use ae_editor::astra::widgets::{Dynamic, Flex, Slider, Toggle};
use ae_editor::kit::{self, icons};

use crate::edit::{self, Use};
use crate::fields::row;
use crate::open::Open;

/// The fields below the preview.
pub fn tries(open: Open) -> Element {
    let fields = Dynamic::new(
        move || {
            open.graph.with(|g| {
                let all = g.values.iter();
                all.map(|v| (v.name.clone(), edit::use_of(g, &v.name)))
                    .collect::<Vec<_>>()
            })
        },
        move |values| {
            let slider = |name: &'static str, value: Signal<f64>, range, unit| {
                let slider = Slider::new(name, value, range).precision(1).unit(unit);
                row("", vec![(1.0, slider.into())])
            };
            let mut rows = vec![
                slider("Goes", open.speed, 0.0..=10.0, " m/s"),
                slider("Turns", open.turn, -180.0..=180.0, "°/s"),
            ];
            rows.extend(values.iter().map(|(name, of)| value(open, name, *of)));
            Flex::column().with(rows)
        },
    );
    fields.into()
}

fn value(open: Open, name: &str, of: Use) -> Element {
    let first = open.graph.with(|g| {
        let value = g.values.iter().find(|v| v.name == name);
        value.map_or(0.0, |v| v.first)
    });
    let tried = open.tries.with(|t| t.get(name).copied());
    let now = tried.unwrap_or(first);
    let set = {
        let name = name.to_owned();
        move |value: f32| {
            untrack(|| {
                if open.tries.with(|t| t.get(&name) != Some(&value)) {
                    open.tries.update(|t| _ = t.insert(name.clone(), value));
                }
            });
        }
    };
    match of {
        Use::Fired => {
            let fire = name.to_owned();
            let button = kit::button(icons::PLAY, "Fire it", move |_| open.fire(&fire));
            row(name, vec![(-26.0, button)])
        }
        Use::Switch => {
            let on = signal(now != 0.0);
            effect(move || set(f32::from(u8::from(on.get()))));
            row(
                name,
                vec![(-44.0, Toggle::new(on).named(format!("Try {name}")).into())],
            )
        }
        Use::Number => {
            let number = signal(f64::from(now));
            effect(move || set(number.get() as f32));
            let field = ae_editor::astra::widgets::NumberField::new(
                format!("Try {name}"),
                number,
                -10_000.0..=10_000.0,
            );
            row(name, vec![(1.0, field.precision(2).unlabelled().into())])
        }
    }
}
