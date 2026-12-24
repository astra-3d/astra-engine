---
title: "Speaker"
description: "Something that makes a sound, such as a fire, a radio or an engine."
kind: "component"
package: "ae-gem-audio-client"
source: "gems/audio/client/src/sound.rs"
generated: true
---

# Speaker

```rust
use ae_gem_audio_client::Speaker;
```

Something that makes a sound, such as a fire, a radio or an engine. The sound ends with it.

An entity that gets it also gets `Playing`.

## Fields

### file

`Option<Arc<Path>>`

The file. Nothing is heard without one.

### volume

`f32`

How loud it is. 1 is as in the file.

### speed

`f32`

How fast it is played. 2 is twice as fast, and higher.

### is_loop

`bool`

It begins again at its end.

### starts

`bool`

It begins as soon as it is there, and not only when a script says so.

### from

`f32`

How many seconds of the file are over when it begins.

### mix

[`Mix`](mix.md)

The group to which it belongs.

### range

`Option<[f32; 2]>`

Up to where it is as loud as it can be, and from where on it is not heard, in metres.
Nothing if it is heard everywhere.

## Traits

`Clone`, `Component`, `Debug`, `PartialEq`
