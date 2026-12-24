---
title: "Volumes"
description: "How loud everything is, and how much is heard at the same time."
kind: "resource"
package: "ae-gem-audio-client"
source: "gems/audio/client/src/voices.rs"
generated: true
---

# Volumes

```rust
use ae_gem_audio_client::Volumes;
```

How loud everything is, and how much is heard at the same time.

## Fields

### all

`f32`

Of everything. 1 is as usual.

### groups

`[f32; 4]`

Of each group, in the order of [`Mix::ALL`](mix.md#all).

### most

`usize`

The most voices that are heard at once. Only the loudest are, and the others go on
unheard, so a crowd costs no more than this.

## Traits

`Clone`, `Component`, `Debug`, `Default`, `PartialEq`, `Resource`
