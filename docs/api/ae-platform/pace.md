---
title: "Pace"
description: "Turns the times between the starts of frames into the times between their pictures."
kind: "struct"
package: "ae-platform"
source: "crates/ae-platform/src/pace.rs"
generated: true
---

# Pace

```rust
use astra_engine_client::platform::Pace;
```

Turns the times between the starts of frames into the times between their pictures.

A screen shows its pictures at even distances, but the program starts them unevenly: it
waits for the screen in one frame and not in the next. If things moved by the measured
times, they would tremble. So each frame gets the usual length, which is the median of the
last ones, and a small part of what is missing from the real time. Over many frames both
clocks stay together.

The window of a game has one. It is public for other programs that show a running game.

## Functions

### step

```rust
fn step(&mut self, elapsed: Duration) -> Duration
```

The time step for a frame that starts this long after the one before it.

**Parameters**

- `elapsed`: `Duration`

**Returns** `Duration`

## Traits

`Debug`, `Default`
