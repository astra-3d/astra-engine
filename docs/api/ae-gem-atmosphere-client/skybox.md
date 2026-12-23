---
title: "Skybox"
description: "A picture around the world."
kind: "resource"
package: "ae-gem-atmosphere-client"
source: "gems/atmosphere/client/src/skybox.rs"
generated: true
---

# Skybox

```rust
use ae_gem_atmosphere_client::Skybox;
```

A picture around the world. Insert it as a resource to show it, replace it to show another
one, and remove it to have only the computed sky.

```rust
use ae_gem_atmosphere_client::{SkyImage, Skybox};
use astra_engine_client::prelude::*;

fn stars(mut commands: Commands) {
    let file = std::fs::read("stars.hdr").expect("the game has this file");
    let image = SkyImage::from_hdr(&file).expect("it is a picture");
    commands.insert_resource(Skybox::behind(image));
}
```

## Fields

### image

[`SkyImage`](skyimage.md)

The picture. A copy of it shares its memory.

### rotation

`Quat`

How the picture is turned.

### brightness

`f32`

All light of the picture is multiplied by this.

### place

[`SkyboxPlace`](skyboxplace.md)

Whether it replaces the sky.

## Functions

### behind

```rust
fn behind(image: SkyImage) -> Self
```

Shows a picture outside of the air.

**Parameters**

- `image`: [`SkyImage`](skyimage.md)

**Returns** `Self`

### instead

```rust
fn instead(image: SkyImage) -> Self
```

Shows a picture in place of the computed sky.

**Parameters**

- `image`: [`SkyImage`](skyimage.md)

**Returns** `Self`

## Traits

`Clone`, `Component`, `Debug`, `Resource`
