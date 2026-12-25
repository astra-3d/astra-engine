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
| [`create`](#create) | Makes level land that is as large as wanted, in a folder that is empty or not there yet. |
| [`version`](#version) | Goes up with every change that is made to this land while the program runs, by any copy. |
| [`changes_since`](#changes_since) | The pages that have changed since a [`version`](land.md#version), as they are now. |
| [`changed`](#changed) | A page, if it was changed not long ago. |
| [`is_unsaved`](#is_unsaved) | Whether something has changed that is not in the files yet. |
| [`save`](#save) | Writes what has changed into the files. |
| [`open`](#open) | Opens land that was [cooked](index.md#cook) into this folder. |
| [`bounds`](#bounds) | The smallest rectangle with all sectors. |
| [`folder`](#folder) | The folder with its files. |
| [`is_same`](#is_same) | Whether another one is a copy of this, so that both have the same changes. |
| [`sectors`](#sectors) | How many sectors there are, of a bit more than a square kilometre each. |
| [`scale`](#scale) | What the numbers in its pages mean. |
| [`contains`](#contains) | Whether there is any land in a page. |
| [`read`](#read) | Reads a page, as it is after all changes. |
| [`export_size`](#export_size) | The pixels of a picture of a level, along x and z. |
| [`export`](#export) | Writes a picture that other programs can read: a PNG, or raw numbers if the path ends with `.raw` or `.r16`. |

### create

```rust
fn create(folder: impl AsRef<Path>, scale: Scale, area: Area) -> Result<Self>
```

Makes level land that is as large as wanted, in a folder that is empty or not there yet.

Only the index is written, with 8 bytes for each square kilometre. Pages get files once
something in them changes.

#### Errors

If the folder has something in it, or cannot be written.

**Parameters**

- `folder`: `impl AsRef<Path>`
- `scale`: [`Scale`](scale.md)
- `area`: [`Area`](area.md)

**Returns** `Result<Self>`

### version

```rust
fn version(&self) -> u64
```

Goes up with every change that is made to this land while the program runs, by any copy.

**Returns** `u64`

### changes_since

```rust
fn changes_since(&self, version: u64) -> Vec<(PageId, Arc<Page>)>
```

The pages that have changed since a [`version`](land.md#version), as they are now.

**Parameters**

- `version`: `u64`

**Returns** [`Vec<(PageId, Arc<Page>)>`](pageid.md)

### changed

```rust
fn changed(&self, page: PageId) -> Option<Arc<Page>>
```

A page, if it was changed not long ago.

**Parameters**

- `page`: [`PageId`](pageid.md)

**Returns** [`Option<Arc<Page>>`](page.md)

### is_unsaved

```rust
fn is_unsaved(&self) -> bool
```

Whether something has changed that is not in the files yet.

**Returns** `bool`

### save

```rust
fn save(&self) -> Result<()>
```

Writes what has changed into the files. A crash in the middle leaves every file either as
it was or as it should be.

#### Errors

If a file cannot be written. What is not written stays unsaved.

**Returns** `Result<()>`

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

### bounds

```rust
fn bounds(&self) -> Option<Area>
```

The smallest rectangle with all sectors. None if there are none.

**Returns** [`Option<Area>`](area.md)

### folder

```rust
fn folder(&self) -> &Path
```

The folder with its files.

**Returns** `&Path`

### is_same

```rust
fn is_same(&self, other: &Self) -> bool
```

Whether another one is a copy of this, so that both have the same changes.

**Parameters**

- `other`: `&Self`

**Returns** `bool`

### sectors

```rust
fn sectors(&self) -> usize
```

How many sectors there are, of a bit more than a square kilometre each.

**Returns** `usize`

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

Reads a page, as it is after all changes. This waits for the disk, so it has no place in a
tick or a frame.

#### Errors

If the page is not in the land, or its file is damaged.

**Parameters**

- `page`: [`PageId`](pageid.md)

**Returns** [`Result<Page>`](page.md)

### export_size

```rust
fn export_size(&self, picture: Picture, level: u8) -> Option<[usize; 2]>
```

The pixels of a picture of a level, along x and z. None if there is no land.

**Parameters**

- `picture`: [`Picture`](picture.md)
- `level`: `u8`

**Returns** `Option<[usize; 2]>`

### export

```rust
fn export(&self, picture: Picture, level: u8, path: impl AsRef<Path>) -> Result<()>
```

Writes a picture that other programs can read: a PNG, or raw numbers if the path ends with
`.raw` or `.r16`. At level 0 heights are 2 m apart, and each level up to 2 doubles that.
Places without land are at its height of nothing.

#### Errors

If something cannot be read or written. Then the file is not whole.

**Parameters**

- `picture`: [`Picture`](picture.md)
- `level`: `u8`
- `path`: `impl AsRef<Path>`

**Returns** `Result<()>`

## Traits

`Clone`, `Debug`
