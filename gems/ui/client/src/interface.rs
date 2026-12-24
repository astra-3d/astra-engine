//! What scripts can do with the interface.

use astra_engine_client::prelude::*;
use astra_engine_client::scene::{self, Value};

use crate::field;
use crate::parts::{
    BAR, BUTTON, Bar, Button, FIELD, Field, SWITCH, Scrolled, Slider, Switch, TEXT, Text,
};
use crate::touch::{self, Touched};

/// The interface for [`Me`]. What does not fit an object does nothing.
pub trait Interface {
    /// Changes what a text, a button, a switch or a field says: `me.write(format!("Score: {score}"))`.
    /// Doing it in each frame costs nothing as long as it says the same.
    fn write(&mut self, text: impl Into<String>);
    /// What it says.
    fn written(&self) -> &str;
    /// How much a bar shows, or what a slider is set to. A switch has 1 for on and 0 for off.
    fn value(&self) -> f32;
    /// Changes how much a bar shows, or what a slider or a switch is set to. No script is told,
    /// as only the player does that.
    fn set_value(&mut self, value: f32);
    /// Lets a button be clicked, or a field be written into, or not. It is pale while it is off.
    fn set_enabled(&mut self, enabled: bool);
    /// Lets the player go on from this button, slider or switch with the arrow keys and Enter, or
    /// with a gamepad. Do it when a menu opens. A click ends it.
    ///
    /// Into a field, the player can write at once. As long as that goes on, no keys are for the
    /// game.
    fn focus(&mut self);
    /// Whether it has the focus, so that the player writes into it or the keys choose it.
    fn has_focus(&mut self) -> bool;
    /// Takes the focus away again.
    fn unfocus(&mut self);
    /// Scrolls a panel: 0 is its beginning, and 1 its end. For a list to which something was just
    /// added, that is the end with it.
    fn scroll_to(&mut self, part: f32);
}

fn set<C: Component<Mutability = astra_engine_client::ecs::component::Mutable>>(
    me: &mut Me<'_>,
    (part, key): (&str, &str),
    value: Value,
    change: impl FnOnce(&mut C),
) -> bool {
    if me.get::<C>().is_none() {
        return false;
    }
    let entity = me.entity();
    // What was not made from a scene has no settings.
    if !scene::set(me.world(), entity, part, key, value)
        && let Some(mut own) = me.get_mut::<C>()
    {
        change(&mut own);
    }
    true
}

impl Interface for Me<'_> {
    fn write(&mut self, text: impl Into<String>) {
        let text = text.into();
        if self.written() == text {
            return;
        }
        let value = || Value::Text(text.clone());
        if self.get::<Field>().is_some() {
            let entity = self.entity();
            return field::set(self.world(), entity, &text);
        }
        let own = |now: &mut String| now.clone_from(&text);
        _ = set::<Text>(self, (TEXT, "text"), value(), |t| own(&mut t.text))
            || set::<Button>(self, (BUTTON, "text"), value(), |t| own(&mut t.text))
            || set::<Switch>(self, (SWITCH, "text"), value(), |t| own(&mut t.text));
    }

    fn written(&self) -> &str {
        let text = self.get::<Text>().map(|t| t.text.as_str());
        let button = || self.get::<Button>().map(|t| t.text.as_str());
        let switch = || self.get::<Switch>().map(|t| t.text.as_str());
        let field = || self.get::<Field>().map(|t| t.text.as_str());
        let own = text.or_else(button).or_else(switch).or_else(field);
        own.unwrap_or_default()
    }

    fn value(&self) -> f32 {
        let bar = self.get::<Bar>().map(|b| b.value);
        let slider = || self.get::<Slider>().map(|s| s.value);
        let switch = || self.get::<Switch>().map(|s| f32::from(u8::from(s.is_on)));
        bar.or_else(slider).or_else(switch).unwrap_or_default()
    }

    fn set_value(&mut self, value: f32) {
        if !value.is_finite() || self.value() == value {
            return;
        }
        let entity = self.entity();
        if set::<Bar>(self, (BAR, "value"), Value::Number(value.max(0.0)), |b| {
            b.value = value
        }) || touch::set_slider(self.world(), entity, value)
        {
            return;
        }
        if self.get::<Switch>().is_some() {
            touch::set_switch(self.world(), entity, value != 0.0);
        }
    }

    fn set_enabled(&mut self, enabled: bool) {
        let is_off = !enabled;
        _ = set::<Button>(self, (BUTTON, "off"), Value::Switch(is_off), |b| {
            b.is_off = is_off
        }) || set::<Field>(self, (FIELD, "off"), Value::Switch(is_off), |f| {
            f.is_off = is_off
        });
    }

    fn focus(&mut self) {
        let entity = self.entity();
        if let Some(mut touched) = self.world().get_resource_mut::<Touched>() {
            touched.focus = Some(entity);
        }
    }

    fn has_focus(&mut self) -> bool {
        let entity = self.entity();
        self.resource::<Touched>()
            .is_some_and(|t| t.focus == Some(entity))
    }

    fn unfocus(&mut self) {
        if self.has_focus() {
            self.world().resource_mut::<Touched>().focus = None;
        }
    }

    fn scroll_to(&mut self, part: f32) {
        if let Some(mut scrolled) = self.get_mut::<Scrolled>()
            && part.is_finite()
        {
            scrolled.part = Some(part.clamp(0.0, 1.0));
        }
    }
}
