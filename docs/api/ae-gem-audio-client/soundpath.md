---
title: "SoundPath"
description: "A sound of the project that is chosen in the editor, as a field of a script."
kind: "struct"
package: "ae-gem-audio-client"
source: "gems/audio/client/src/sound.rs"
generated: true
---

# SoundPath

```rust
use ae_gem_audio_client::SoundPath;
```

A sound of the project that is chosen in the editor, as a field of a script. Nothing is heard
until then.

```rust
use ae_gem_audio_client::{Audible, SoundPath};
use astra_engine_client::prelude::*;

script! {
    /// Makes a sound when somebody runs into it.
    struct Bell {
        /// What is heard.
        sound: SoundPath = SoundPath::NONE,
    }
}
impl Script for Bell {
    fn on_collision_enter(&mut self, me: &mut Me, _: &Collision) {
        me.play_sound(&self.sound);
    }
}
```

## Fields

### 0

`String`

## Constants

### NONE

```rust
const NONE: Self = _;
```

None, until one is chosen.

## Traits

`Clone`, `Debug`, `Default`, `Eq`, `Field`, `From`, `PartialEq`
