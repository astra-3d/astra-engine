---
title: "Saved"
description: "Something that is a file of text."
kind: "trait"
package: "ae-editor"
source: "crates/ae-editor/src/opened.rs"
generated: true
---

# Saved

```rust
use ae_editor::Saved;
```

Something that is a file of text.

## What it needs

### text

```rust
fn text(&self) -> String
```

The text of the file.

**Returns** `String`

### read

```rust
fn read(text: &str) -> Result<Self, String>
```

What is in a text.

#### Errors

Says what is wrong with it.

**Parameters**

- `text`: `&str`

**Returns** `Result<Self, String>`
