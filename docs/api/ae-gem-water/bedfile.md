---
title: "BedFile"
description: "A bed on disk, for worlds whose bed does not fit into memory."
kind: "struct"
package: "ae-gem-water"
source: "gems/water/shared/src/bed/file.rs"
generated: true
---

# BedFile

```rust
use ae_gem_water::BedFile;
```

A bed on disk, for worlds whose bed does not fit into memory. [`Bed::open`](bed.md#open) is enough for
all others.

## Functions

| Name | What it does |
|---|---|
| [`open`](#open) | Reads what a file has, but no pages. |
| [`empty`](#empty) | A bed that has no pages yet. |
| [`sectors`](#sectors) | All sectors with a page, in no order. |
| [`read`](#read) | Reads the page of a sector. |

### open

```rust
fn open(path: impl AsRef<Path>) -> Result<Self>
```

Reads what a file has, but no pages.

#### Errors

If it cannot be read, or if it is damaged or of another version.

**Parameters**

- `path`: `impl AsRef<Path>`

**Returns** `Result<Self>`

### empty

```rust
fn empty(&self) -> Bed
```

A bed that has no pages yet. Put in those that [`read`](bedfile.md#read) gives.

**Returns** [`Bed`](bed.md)

### sectors

```rust
fn sectors(&self) -> impl Iterator<Item = Sector>
```

All sectors with a page, in no order.

**Returns** [`impl Iterator<Item = Sector>`](../ae-world/sector.md)

### read

```rust
fn read(&self, sector: Sector) -> Result<Option<Page>>
```

Reads the page of a sector. None if it has none and is like all outside. This waits for
the disk, so it has no place in a tick or a frame.

#### Errors

If the file cannot be read or is damaged.

**Parameters**

- `sector`: [`Sector`](../ae-world/sector.md)

**Returns** [`Result<Option<Page>>`](page.md)

## Traits

`Clone`, `Debug`
