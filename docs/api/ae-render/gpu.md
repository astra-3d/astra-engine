---
title: "Gpu"
description: "The GPU instance, adapter, device and queue."
kind: "resource"
package: "ae-render"
source: "crates/ae-render/src/gpu.rs"
generated: true
---

# Gpu

```rust
use astra_engine_client::prelude::*;
```

The GPU instance, adapter, device and queue. One per process: everything that draws
shares it, including Astra in the editor.

## Fields

### instance

`Instance`

The wgpu instance.

### adapter

`Adapter`

The physical device in use.

### device

`Device`

The logical device.

### queue

`Queue`

The device's queue.

## Constants

### FEATURES

```rust
const FEATURES: Features = _;
```

The features that the renderer needs of a device. For a program that opens the device
itself and hands it over with [`shared`](gpu.md#shared), as the editor does.

## Functions

| Name | What it does |
|---|---|
| [`headless`](#headless) | A device without a window, for tests and tools. |
| [`shared`](#shared) | Uses a device that something else opened, with all limits of its adapter. |
| [`read`](#read) | Waits for all submitted work and copies a buffer that has the usage `MAP_READ`. |
| [`for_test`](#for_test) | The device for tests that draw, or `None` with a message on a machine without a GPU. |
| [`is_software`](#is_software) | Whether the CPU does the work of the GPU, as on servers and in CI. |
| [`summary`](#summary) | The adapter in words, for logs and benchmark reports. |
| [`shader`](#shader) | Compiles a shader made of parts. |
| [`try_shader`](#try_shader) | The same with one more part that was made while the program runs, and with what is wrong as a text. |

### headless

```rust
fn headless() -> Result<Self, GpuError>
```

A device without a window, for tests and tools. `WGPU_BACKEND` chooses the backend.

#### Errors

Fails if there is no suitable GPU, not even a software one.

**Returns** [`Result<Self, GpuError>`](gpuerror.md)

### shared

```rust
fn shared(
    instance: Instance,
    adapter: Adapter,
    device: Device,
    queue: Queue,
) -> Result<Self, GpuError>
```

Uses a device that something else opened, with all limits of its adapter.

#### Errors

If the adapter or the device lacks something that the renderer needs.

**Parameters**

- `instance`: `Instance`
- `adapter`: `Adapter`
- `device`: `Device`
- `queue`: `Queue`

**Returns** [`Result<Self, GpuError>`](gpuerror.md)

### read

```rust
fn read(&self, buffer: &Buffer) -> Vec<u8>
```

Waits for all submitted work and copies a buffer that has the usage `MAP_READ`. It
stalls, so it is for tests and tools and not for frames.

#### Panics

If the buffer cannot be mapped or the device is lost.

**Parameters**

- `buffer`: `&Buffer`

**Returns** `Vec<u8>`

### for_test

```rust
fn for_test() -> Option<Self>
```

The device for tests that draw, or `None` with a message on a machine without a
GPU.

#### Panics

If there is no GPU although `AE_REQUIRE_GPU` is set, so that CI cannot skip unnoticed.

**Returns** `Option<Self>`

### is_software

```rust
fn is_software(&self) -> bool
```

Whether the CPU does the work of the GPU, as on servers and in CI.

**Returns** `bool`

### summary

```rust
fn summary(&self) -> String
```

The adapter in words, for logs and benchmark reports.

**Returns** `String`

### shader

```rust
fn shader(&self, label: &str, parts: &[Wgsl]) -> ShaderModule
```

Compiles a shader made of parts.

#### Panics

If it has mistakes, naming the files and lines. wgpu's own message leaves those out.

**Parameters**

- `label`: `&str`
- `parts`: [`&[Wgsl]`](wgsl.md)

**Returns** `ShaderModule`

### try_shader

```rust
fn try_shader(
    &self,
    label: &str,
    parts: &[Wgsl],
    last: &str,
) -> Result<ShaderModule, String>
```

The same with one more part that was made while the program runs, and with what is wrong
as a text.

**Parameters**

- `label`: `&str`
- `parts`: [`&[Wgsl]`](wgsl.md)
- `last`: `&str`

**Returns** `Result<ShaderModule, String>`

## Traits

`Clone`, `Component`, `Debug`, `Resource`
