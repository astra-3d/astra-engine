---
title: "Garden"
description: "The plants of a world, in a folder."
kind: "struct"
package: "ae-gem-vegetation"
source: "gems/vegetation/shared/src/garden.rs"
generated: true
---

# Garden

```rust
use ae_gem_vegetation::Garden;
```

The plants of a world, in a folder. All copies of it are the same one.

## Functions

| Name | What it does |
|---|---|
| [`create`](#create) | Makes one without plants, in a folder that is empty or not there yet. |
| [`open`](#open) | Opens one. |
| [`folder`](#folder) | Where its files are. |
| [`is_same`](#is_same) | Whether this is a copy of another one. |
| [`kinds`](#kinds) | All kinds of plants, in the order in which people see them. |
| [`set_kinds`](#set_kinds) | Changes the kinds. |
| [`free_id`](#free_id) | A number for a new kind. |
| [`version`](#version) | Goes up with every plant that comes or goes while the program runs, and the second number with every change of a kind. |
| [`changes_since`](#changes_since) | The cells of a size in which plants have come or gone since a version. |
| [`is_unsaved`](#is_unsaved) | Whether something has changed that is not in the files yet. |
| [`save`](#save) | Writes what has changed. |

### create

```rust
fn create(folder: impl AsRef<Path>, kinds: Vec<PlantKind>) -> Result<Self>
```

Makes one without plants, in a folder that is empty or not there yet.

#### Errors

If there is one already, or the folder cannot be written.

**Parameters**

- `folder`: `impl AsRef<Path>`
- `kinds`: [`Vec<PlantKind>`](plantkind.md)

**Returns** `Result<Self>`

### open

```rust
fn open(folder: impl AsRef<Path>) -> Result<Self>
```

Opens one. Only the kinds are read now.

#### Errors

If it is not there, or damaged.

**Parameters**

- `folder`: `impl AsRef<Path>`

**Returns** `Result<Self>`

### folder

```rust
fn folder(&self) -> &Path
```

Where its files are.

**Returns** `&Path`

### is_same

```rust
fn is_same(&self, other: &Self) -> bool
```

Whether this is a copy of another one.

**Parameters**

- `other`: `&Self`

**Returns** `bool`

### kinds

```rust
fn kinds(&self) -> Arc<Vec<PlantKind>>
```

All kinds of plants, in the order in which people see them.

**Returns** [`Arc<Vec<PlantKind>>`](plantkind.md)

### set_kinds

```rust
fn set_kinds(&self, kinds: Vec<PlantKind>)
```

Changes the kinds. All plants of a kind follow its values.

**Parameters**

- `kinds`: [`Vec<PlantKind>`](plantkind.md)

### free_id

```rust
fn free_id(&self) -> Option<u8>
```

A number for a new kind. None if there are 256 already.

**Returns** `Option<u8>`

### version

```rust
fn version(&self) -> (u64, u64)
```

Goes up with every plant that comes or goes while the program runs, and the second number
with every change of a kind.

**Returns** `(u64, u64)`

### changes_since

```rust
fn changes_since(&self, version: u64, size: u8) -> BTreeSet<CellId>
```

The cells of a size in which plants have come or gone since a version.

**Parameters**

- `version`: `u64`
- `size`: `u8`

**Returns** [`BTreeSet<CellId>`](cellid.md)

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

Writes what has changed. A crash in the middle leaves each file as it was or as it should
be.

#### Errors

If a file cannot be written. What is not written stays unsaved.

**Returns** `Result<()>`

## Traits

`Clone`, `Debug`
