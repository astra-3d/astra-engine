---
name: ae-performance
description: Performance rules, measurements and benchmarks of Astra Engine. Use when working on code that runs every tick or frame, adding a benchmark, choosing between designs for speed, or before stating any performance number.
---

# Performance

Targets are in "Performance" in `PROJECT.md`; what has been measured is in `docs/architecture.md`.

## Measure first

- Write the benchmark and record the baseline before changing anything.
- Report the number, benchmark, machine and build profile. Only release builds count.
- Use the median and repeat a surprising result. Shared CI machines are for counting (allocations, bytes, draws), not timing.
- If a measurement contradicts a target or a document, say so and correct the document. Do not quietly move a target.
- Not measured means "expected to", not "is".
- Keep a benchmark run around a minute. Use `harness = false` and a plain `main` as in `crates/ae-app/benches/tick.rs`.

## Rules for a tick

- **Cost follows change.** Use `Changed<T>`, events and scheduled wake-ups before scanning everything.
- **No allocation in a steady tick.** Reuse buffers through `Local` or a resource. `crates/ae-app/tests/allocations.rs` shows the test. Warm up for 1,000 ticks: Bevy allocates its first block of freed entity ids late.
- **Systems run in turn.** Parallelism is regions side by side and `par_iter` inside a heavy system. A thread hand-over costs around 10 µs, so small work gets slower.
- **Never block** a tick on files, the network or a lock that background work holds.
- **Look at time per gem** with `ae-gem-diagnostics` before optimising. Time for commands and run conditions is missing there; compare the sum with the tick.

## When the answer is not clear

If two designs both look reasonable, or the choice is hard to undo, use `ae-brainstorm`. Measure what can be measured first, since reviewers cannot run code.
