---
title: "ae-gem-diagnostics"
description: "A gem that logs how long ticks and gems take."
source: "gems/diagnostics/shared"
generated: true
---

# ae-gem-diagnostics

A gem that logs how long ticks and gems take.

```text
INFO ae_gem_diagnostics: ticks=100 average=1.2ms longest=3.4ms dropped=0
INFO ae_gem_diagnostics: gem=my-game-shared 0.1.0 average=1.1ms
```

## Network

Nothing here replicates or persists.

## Structs

| Name | What it is |
|---|---|
| [`DiagnosticsGem`](diagnosticsgem.md) | Logs tick and gem times at a fixed interval, and turns the timing of gems on. |
| [`Report`](report.md) | The report being collected, and the last one that was finished. |
| [`Summary`](summary.md) | One finished report. |
