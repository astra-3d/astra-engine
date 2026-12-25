---
title: "Look"
description: "How the light of the scene becomes a picture."
kind: "resource"
package: "ae-render"
source: "crates/ae-render/src/tone.rs"
generated: true
---

# Look

```rust
use astra_engine_client::render::Look;
```

How the light of the scene becomes a picture.

## Fields

### exposure

`f32`

All light is multiplied by this. With 1, a white surface that faces a sun of
brightness 1 is white.

### tone

[`Tone`](tone.md)

How light is treated that is too bright for a screen.

### edges

[`Edges`](edges.md)

How the stairs of edges are smoothed. With [`Tone::Plain`](tone.md#plain) they stay.

### glow

`f32`

How much of the light a lens scatters, so that bright things have a soft glow. 0.05 is a
good camera, 0.2 is a dream, and 0 is nothing and costs nothing. There is none with
[`Tone::Plain`](tone.md#plain).

## Traits

`Clone`, `Component`, `Copy`, `Debug`, `Default`, `PartialEq`, `Resource`
