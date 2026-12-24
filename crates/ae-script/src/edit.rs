//! Scripts that look after their settings while a scene is edited.

use ae_scene::{Draft, Value};

use crate::{Field, Script};

/// The object whose script is set up in the editor, for [`Script::on_edit`].
pub struct Edited<'a>(&'a mut Draft);

impl Edited<'_> {
    /// Its name.
    pub fn name(&self) -> &str {
        &self.0.object().name
    }

    /// Whether it has a part, such as `"light"`.
    pub fn has(&self, part: &str) -> bool {
        self.0.object().part(part).is_some()
    }

    /// What one of its parts is set to. Nothing if there is no such part or setting, or if it is
    /// of another type.
    pub fn setting<F: Field>(&self, part: &str, key: &str) -> Option<F> {
        let settings = self.0.read(part)?;
        F::fits(&settings.holds(key)?).then(|| F::read(&settings, key))
    }

    /// Sets one of its parts, as the inspector does. Says whether there is such a setting.
    pub fn set(&mut self, part: &str, key: &str, value: impl Into<Value>) -> bool {
        self.0.set(part, key, value.into())
    }
}

/// Lets a script correct what it is set to.
pub(crate) fn edit<S: Script>(draft: &mut Draft) {
    let mut script = S::default();
    let Some(settings) = draft.read(S::NAME) else {
        return;
    };
    script.read(&settings);
    let (mut before, mut after) = (vec![], vec![]);
    script.write(&mut before);
    script.on_edit(&mut Edited(draft));
    script.write(&mut after);
    for (old, (key, new)) in before.into_iter().zip(after) {
        if old.1 != new {
            draft.set(S::NAME, key, new);
        }
    }
}
