---
title: "Mix"
description: "Sounds that get louder and quieter together, as players set them."
kind: "enum"
package: "ae-gem-audio-client"
source: "gems/audio/client/src/sound.rs"
generated: true
---

# Mix

```rust
use ae_gem_audio_client::Mix;
```

Sounds that get louder and quieter together, as players set them.

## Variants

### Effects

Steps, shots, and everything else that happens in the world. They wait while the game is
paused.

### Voices

What people say. It waits while the game is paused.

### Music

Music. It goes on while the game is paused.

### Interface

The clicks of menus. They are heard while the game is paused.

## Constants

### ALL

```rust
const ALL: [Self; 4] = _;
```

All of them.

## Traits

`Clone`, `Copy`, `Debug`, `Default`, `Eq`, `Hash`, `PartialEq`
