---
title: "Land"
description: "Land in a folder."
kind: "struct"
package: "ae-gem-terrain"
source: "gems/terrain/shared/src/files.rs"
generated: true
---

# Land

```rust
use ae_gem_terrain::Land;
```

Land in a folder.

## Functions

| Name | What it does |
|---|---|
| [`open`](#open) | Opens land that was [cooked](index.md#cook) into this folder. |
| [`scale`](#scale) | What the numbers in its pages mean. |
| [`contains`](#contains) | Whether there is any land in a page. |
| [`read`](#read) | Reads a page. |

### open

```rust
fn open(folder: impl Into<PathBuf>) -> Result<Self>
```

Opens land that was [cooked](index.md#cook) into this folder. Reads only the index.

#### Errors

If there is none, or if its index is damaged or of another version.

**Parameters**

- `folder`: `impl Into<PathBuf>`

**Returns** `Result<Self>`

### scale

```rust
fn scale(&self) -> Scale
```

What the numbers in its pages mean.

**Returns** [`Scale`](scale.md)

### contains

```rust
fn contains(&self, page: PageId) -> bool
```

Whether there is any land in a page.

**Parameters**

- `page`: [`PageId`](pageid.md)

**Returns** `bool`

### read

```rust
fn read(&self, page: PageId) -> Result<Page>
```

Reads a page. This waits for the disk, so it has no place in a tick or a frame.

#### Errors

If the page does not exist, or its file is damaged.

**Parameters**

- `page`: [`PageId`](pageid.md)

**Returns** [`Result<Page>`](page.md)

## Traits

`Clone`, `Debug`
