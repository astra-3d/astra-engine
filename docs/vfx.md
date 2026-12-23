# Live effects in Astra Engine

## Frame costs after phase 7

The client pins [Astra VFX 126422e](https://github.com/astra-3d/astra-vfx/commit/126422ebaa9c203fc96f99aa674eb4cf5045ba0c).
The phase 7 tables below describe the previous build at engine 95fed08.

### Submission order

```text
Render preparation
    submit any outstanding step before reusing its inputs
    upload the next step, publish the last draw list
Frame encoder
    first VFX pass records the outstanding simulation once
    draw behind clouds if needed
    draw in front
Scene submission
```

A frame with no visible ranges still runs any required simulation.
An empty batch records nothing. Multiple views use the same result.
Call `submit_simulation(world)` to finish a simulation-only frame
without recording the graph. The next step does this automatically
if the graph was skipped. Neither call waits for the device.

The shared core compares the exact bytes of bodies, forces and sources.
It reserves three 32 KiB snapshots. A larger write invalidates its snapshot.
This also checks birth counts and offsets in a changing mix of plans.
The editor can still submit immediately. Both callers use the same solver.

### How to compare

Run the [release measurements](#repeat-the-measurements) below.
In the step-ten comparison the benchmark explicitly submits the nine
preparation steps before starting the clock. Step ten still includes all
CPU work through queue submission. The graph query measures the draw
pass. Simulation is measured separately. Use this extra command to
include ongoing births, expiry and page rotation without rewinding.

```sh
cargo run --release -p ae-gem-vfx-client --example measure_vfx -- --steady
```

The continuous grid emits 20,000 points per tick. After warm-up its
320,000 candidates include a retirement tick. Use the original step-ten
run for the 200,000 living particle target.

### Drawing and image checks

The scene caches the last 272 bytes of view data and 1,024 owner
records of 80 bytes each. It only uploads a changed view and the span
from the first changed owner to the last. Never key this cache on time.
An edit at the same tick must reach the GPU. A test changes the strength
of the second of two emitters at a frozen tick, restores it and removes
the emitter. Ignoring playback changes in an experimental cache made
the new test fail. Dropping a pending simulation step also made the
core comparison fail against the immediate path. Both faults were removed.

All three vertices of an emissive point have the same reversed depth
and clip w of one. Use the rasterizer's position for depth and linear
interpolation for pixel offsets. Keep the soft intersection, HDR blend,
filter, trail path and all budgets. No additional depth attachment.
At 2560 × 1440, four RGB pixels in the short battle comparison changed
by one level out of 255. The burst and the other ten images matched.
Sharing the queue submission alone matched all twelve images.

At 1280 × 720 one pixel changed by one level in the battle
demo. The six other demos matched. All twelve weather images with
and without effects matched. The dark sea at night and low contrast
against the sun remain visible. Looking from inside, nearby sparks
look like soft discs. The mixed stress picture had 1,000 running
effects, 994 visible, 215,548 point candidates, 10,240 lightning pieces
and no drops. Sixty paired frames with fixed and moving cameras had
worst tile errors of 0.005990 spatially and 0.008357 in the change
between frames. Both limits stayed at 0.02.

### Short experiments

Apple M4, 16 GiB, Metal, release, 2560 × 1440. All timing triples
are median / p99 / worst in ms. Before each run two successive samples
required at least 80% idle CPU, GPU use at most 15% and one-minute
load below 5. Other work sometimes started during a run. We kept
the slow samples. The short comparisons use 30 warm-ups and three
rounds of 100. The short table shows the middle of the three medians,
the largest round p99 and the worst frame across all three rounds.

| Draw method | Battle GPU | Burst GPU |
|---|---|---|
| Previous build | 1.0617 / 1.1415 / 1.1808 | 0.9637 / 0.9734 / 0.9814 |
| Share the submission | 1.0228 / 1.1042 / 1.1498 | 0.9271 / 0.9798 / 1.0402 |
| Snap triangle edges to sample coordinates | 0.9803 / 1.1238 / 1.3757 | 0.9407 / 1.0025 / 1.0731 |
| Pass the centre without interpolation | 1.0132 / 1.1129 / 1.1688 | 0.8592 / 1.0002 / 1.0831 |
| Attach read-only depth | 1.0078 / 1.1008 / 1.1356 | 0.8995 / 0.9720 / 0.9792 |
| Tighter equilateral triangle with depth | 1.0166 / 1.1445 / 1.1515 | 0.9181 / 1.0012 / 1.1975 |
| Move the triangle base up | 1.0320 / 1.0971 / 1.1127 | 0.9155 / 1.4215 / 1.4805 |
| Additional pipeline for uniform dots | 1.0251 / 1.0693 / 1.0985 | 0.9085 / 0.9670 / 0.9691 |
| Final, reuse fragment depth | 0.9770 / 1.0957 / 1.1182 | 0.8488 / 0.9893 / 1.0287 |

We dropped the extra pipeline, alternative triangle shapes and centre
reconstruction. They had no consistent advantage over the simpler final
shader. Keeping a sorted copy of the playback list also had no clear
benefit. In a short 1,000-instance run with that cache and a tighter
triangle the CPU took 0.2662 / 0.3940 / 0.4409. The final version
without that cache took 0.2438 / 0.3494 / 0.3768. Several things changed
between these runs, so this comparison cannot isolate the cost of sorting.
In another trial GPU time for that grid reached 1.9082 / 2.7869 / 4.9995.
A quiet start cannot guarantee constant load.

### Memory and simulation

The continuous allocation counter includes wgpu, the scene and graph.
After 1,000 warm-ups, each round has 500 frames. Values are calls per
frame, including reallocations. The zero allocation goal remains open.

| Case | Round 1 | Round 2 | Round 3 |
|---|---|---|---|
| Previous, 1,000 | 248 / 251 / 251 | 248 / 251 / 251 | 248 / 249 / 251 |
| Shared submission | 212 / 212 / 213 | 212 / 212 / 212 | 212 / 212 / 213 |
| Reuse simulation inputs | 206 / 206 / 207 | 206 / 206 / 206 | 206 / 206 / 207 |
| Final, disabled | 128 / 128 / 129 | 128 / 128 / 128 | 128 / 128 / 129 |
| Final, empty | 129 / 129 / 130 | 129 / 129 / 129 | 129 / 129 / 130 |
| Final, 1,000 | 204 / 204 / 205 | 204 / 204 / 204 | 204 / 204 / 205 |

The original single-effect solver did not change. Each live run
uses three rounds of 100 at 300 instances and 200,000 living particles.
GPU simulation was below 0.5 ms in all three runs.

| Run | CPU | GPU simulation |
|---|---|---|
| 1 | 0.0836 / 0.1861 / 0.2187 | 0.0641 / 0.0776 / 0.0954 |
| 2 | 0.0836 / 0.1730 / 0.2049 | 0.0648 / 0.0777 / 0.1043 |
| 3 | 0.0847 / 0.1979 / 0.3917 | 0.0650 / 0.0755 / 0.0885 |

### Long runs

The camera path, count, clock, budget and resolution are the same as
in phase 7. Each case has 1,000 warm-ups and three rounds of 500.
The middle battle GPU median went from 1.0676 to 0.9485 ms. All
three medians met 1 ms. The highest p99 rose from 1.0923 to 1.1394
and the worst rose from 1.1394 to 1.1933. Both missed 1 ms.
The middle burst median went from 0.9638 to 0.8437. Its slowest
frame rose from 1.0678 to 1.2556 and still met 2 ms. The pictures
changed 12.75% and 69.39% of the scene respectively, as before.

| Case | CPU | GPU draw |
|---|---|---|
| battle off round 1 | 0.0919 / 0.1371 / 0.1727 | No draw |
| battle off round 2 | 0.0923 / 0.1373 / 0.1507 | No draw |
| battle off round 3 | 0.0909 / 0.1411 / 0.1630 | No draw |
| battle empty round 1 | 0.0930 / 0.1338 / 0.1761 | No draw |
| battle empty round 2 | 0.0934 / 0.1371 / 0.1652 | No draw |
| battle empty round 3 | 0.0932 / 0.1433 / 0.1556 | No draw |
| battle on round 1 | 0.2605 / 0.3300 / 0.3569 | 0.9515 / 1.1338 / 1.1797 |
| battle on round 2 | 0.2626 / 0.3342 / 0.5612 | 0.9485 / 1.1394 / 1.1854 |
| battle on round 3 | 0.2697 / 0.3233 / 0.3649 | 0.9407 / 1.1331 / 1.1933 |
| burst off round 1 | 0.0936 / 0.1432 / 0.1781 | No draw |
| burst off round 2 | 0.1061 / 0.2083 / 0.5373 | No draw |
| burst off round 3 | 0.0946 / 0.1425 / 0.1615 | No draw |
| burst empty round 1 | 0.0929 / 0.1429 / 0.1707 | No draw |
| burst empty round 2 | 0.0948 / 0.2106 / 0.2355 | No draw |
| burst empty round 3 | 0.1165 / 0.2632 / 0.5263 | No draw |
| burst on round 1 | 0.2797 / 0.3463 / 0.3763 | 0.8423 / 0.9694 / 1.0145 |
| burst on round 2 | 0.2828 / 0.4239 / 0.7537 | 0.8437 / 1.0869 / 1.2556 |
| burst on round 3 | 0.2765 / 0.3582 / 0.4881 | 0.8487 / 0.9651 / 0.9692 |

The short grid below pools three rounds of 100 after 30 warm-ups.

| Case | CPU | GPU draw |
|---|---|---|
| off 0 | 0.0492 / 0.0803 / 0.0884 | No draw |
| empty 0 | 0.0480 / 0.0721 / 0.0815 | No draw |
| grid 300 | 0.1852 / 0.2309 / 0.2511 | 0.8661 / 0.9244 / 0.9447 |
| inside 300 | 0.1829 / 0.2390 / 0.2806 | 0.2619 / 0.2953 / 0.4024 |
| many 1000 | 0.2438 / 0.3494 / 0.3768 | 0.9373 / 1.0760 / 1.1714 |
| attached 1000 | 0.2594 / 0.3171 / 0.3336 | 0.9421 / 0.9942 / 1.0440 |

The repeat below used 1,000 warm-ups followed by 1,500 timed frames.

| Case | CPU | GPU draw |
|---|---|---|
| off 0 | 0.0477 / 0.0821 / 0.1731 | No draw |
| empty 0 | 0.0466 / 0.0749 / 0.0913 | No draw |
| grid 300 | 0.1776 / 0.2433 / 0.2710 | 0.8603 / 0.8995 / 1.0001 |
| inside 300 | 0.1755 / 0.2233 / 0.2550 | 0.2586 / 0.2714 / 0.3531 |
| many 1000 | 0.2495 / 0.3104 / 0.3772 | 0.9375 / 0.9893 / 1.0627 |
| attached 1000 | 0.2642 / 0.3399 / 0.3767 | 0.9395 / 0.9952 / 1.0826 |

No Rust compiler appeared in the repeat samples. The 1,000 grid went
from 0.2732 / 0.3315 / 0.4123 to 0.2495 / 0.3104 / 0.3772 on CPU.
With attachments it went from 0.2992 / 0.3688 / 1.3096 to 0.2642 /
0.3399 / 0.3767. The medians met 0.30 ms. The tails missed. Grid
GPU draw medians increased from 0.9110 to 0.9375 and from 0.9159
to 0.9395 respectively.

A separate grid run started with 91.79% idle CPU, load 4.98
and 7% GPU use. Other builds began during the run. CPU idle
fell to 0% and load reached 11.95 during a spot check. At 1,000
effects CPU time reached 1.0456 / 15.7145 / 41.2617 ms. With
attachments it was 0.3550 / 1.8590 / 13.1918. We report this
run separately because the CPU was saturated.

In the short run, the 1,000-instance grid and the attached case both met 0.30 ms
at the median. Both missed at p99 and worst. The previous short
grid gave 0.3422 / 1.1308 / 2.8984 and 0.3483 / 1.3845 / 1.7935
respectively, with a GPU outlier of 14.0195 ms. The original long
runs in phase 7 were steadier. Do not extrapolate from these short
samples to a guaranteed frame time.

### Continuous comparison

Three rounds of 100 after 30 warm-ups. The previous build used the
same extra benchmark loop with immediate simulation submissions.

Previous engine

| Case | CPU | GPU draw |
|---|---|---|
| off 0 | 0.0465 / 0.0811 / 0.1030 | No draw |
| empty 0 | 0.0466 / 0.0844 / 0.1001 | No draw |
| grid 300 | 0.1993 / 0.2666 / 0.2802 | 1.1570 / 1.1923 / 1.2438 |
| inside 300 | 0.1932 / 0.2406 / 0.2512 | 0.3669 / 0.3952 / 0.3982 |
| many 1000 | 0.2643 / 0.4009 / 0.4480 | 1.2125 / 1.2695 / 1.2806 |
| attached 1000 | 0.2979 / 0.6425 / 0.7030 | 1.2121 / 1.2744 / 1.3380 |

Final engine

| Case | CPU | GPU draw |
|---|---|---|
| off 0 | 0.0467 / 0.0880 / 0.1103 | No draw |
| empty 0 | 0.0440 / 0.0790 / 0.0885 | No draw |
| grid 300 | 0.1400 / 0.2352 / 0.2520 | 1.1780 / 1.2292 / 1.5011 |
| inside 300 | 0.1383 / 0.1947 / 0.2314 | 0.3721 / 0.4065 / 0.4106 |
| many 1000 | 0.2020 / 0.3173 / 0.3513 | 1.2333 / 1.2927 / 1.3470 |
| attached 1000 | 0.2160 / 0.3224 / 0.3672 | 1.2396 / 1.3027 / 1.3110 |

The continuous run cut median CPU time for the 1,000 grid from 0.2643
to 0.2020 and for the attached grid from 0.2979 to 0.2160. Both still
exceed 0.30 at p99. GPU draw medians on these denser grids rose by
0.0208 and 0.0275 ms respectively. Keep the change for the savings in
battle, burst and CPU time. It does not improve every workload.
The seven-mode window tour finished. Stress frame intervals including
presentation were 6.041 / 7.384 / 7.895 ms.

## Phase 7. Try the effects

Run from the engine workspace. The [showcase](../gems/vfx/client/examples/showcase.rs)
loads all files before the first frame. There is no network or editor requirement.

```sh
cargo run --release -p ae-gem-vfx-client --example showcase
cargo run --release -p ae-gem-vfx-client --example showcase -- --stress
```

| Key | View |
|---|---|
| 0 | Stop all effects and leave the range lit |
| 1 | A ring of particle emitters |
| 2 | Embers with trails |
| 3 | Lightning between two sparks |
| 4 | Two banks of emitters in the firing range |
| 5 | Move the eye into the burst |
| 6 | Stress with 1,000 starts, including trails and bolts |
| Space | Restart this view |
| Escape | Close the window |

The panel shows the median frame interval and its reciprocal in FPS,
p99 and maximum in ms over the latest 120 frames, refreshed every 15.
These include presentation and scheduling. They do not isolate VFX.
Points count candidate records. A bolt can contain many pieces.
Reduced effects use less drawing detail. Dropped effects lost their slot.
The panel is one extra draw in this example only.

Use `--tour` to visit all seven modes for 120 intervals each and exit,
or `--pictures DIR` to save PNGs off screen at tick 120 of each mode.
The recorded M4 tour completed. Its stress frame intervals were
6.027 / 7.132 / 7.166 ms. A separate 1280 × 720 stress picture had 1,000
running effects and no drops. The budget reduced 994. Live mode keeps
emitting, so its counts differ from the step-ten benchmark.

### Repeat the measurements

```sh
cargo run --release -p ae-gem-vfx-client --example measure_vfx -- --long
cargo run --release -p ae-gem-vfx-client --example measure_vfx -- --long --arena
cargo run --release -p ae-gem-vfx-client --example count_vfx
AE_REQUIRE_GPU=1 cargo test --release -p ae-gem-vfx-client --test edges --test weather -- --nocapture
```

Use an absolute output folder in `AE_PICTURES` for the two timing runs
or the weather test. The simulation commands are in the M4 section below.
On 23 December 2026 we used an Apple M4, 16 GiB, Metal, release and
[the shared solver](https://github.com/astra-3d/astra-vfx/tree/b545f180e874ee48a91f158e4ad0c343b28f4de9).
Before each run we required two samples with at least 80% CPU idle,
GPU use at most 15% and one-minute load under 5. This cannot exclude
activity during a run. Timing triples are median / nearest-rank p99 /
worst in ms. No outliers are removed.

### Full scene

The [range](../gems/vfx/client/examples/arena/mod.rs) has opaque cover,
lights, two rows of turrets and a moving camera. It is a synthetic battle.
It does not include gameplay, networking, weather or the display panel.
300 plans use different seeds, a single force, 67 or 66 births per tick
and a 0.25 second life with no variation. Step ten has 200,000 living
particles before clipping or thinning. Each sample reconstructs the
first nine steps outside timing and measures step ten. This isolates
the same population along the camera path. It is not a continuous play
trace. The grid uses the same timing method with repeated plans.

At 2560 × 1440 the long runs discard 1,000 warm-up frames per case.
Each case collects three rounds of 500. CPU includes Render, graph
recording and submission. GPU measures the effect draw only. Only
the benchmark reads timestamps after the timed region. No VFX time
means that the pass recorded no draw. Empty views must match the
disabled reference exactly. Active frames check the number running,
point count and completed catch-up. The final picture checks coverage
against the same view without VFX. A pixel counts when any RGB byte
differs by more than four.

The first close view with the default budget of two screens changed
44.40% of pixels. It failed our 50% minimum. The example and benchmark
give this mode four screens while keeping the same particle count,
per-particle radius cap and test. The engine default is unchanged.

The final picture changed 12.75% of pixels in battle and 69.39% in
the burst. All 300 effects ran in each, with no drops. All 300 in the
burst drew at reduced detail. No effect in battle was reduced.
Battle **missed** the 1.00 ms target in every round. The burst met
2.00 ms in these long runs. The table includes the whole scene CPU
cost without the gem and with the gem idle for the same camera path.

| Case | CPU | GPU draw |
|---|---|---|
| battle off round 1 | 0.0895 / 0.1359 / 0.1583 | No pass |
| battle off round 2 | 0.0881 / 0.1338 / 0.1482 | No pass |
| battle off round 3 | 0.0885 / 0.1247 / 0.2013 | No pass |
| battle empty round 1 | 0.0882 / 0.1572 / 0.2265 | No pass |
| battle empty round 2 | 0.0870 / 0.1264 / 0.1457 | No pass |
| battle empty round 3 | 0.0876 / 0.1224 / 0.1518 | No pass |
| battle on round 1 | 0.2814 / 0.3976 / 0.4908 | 1.0670 / 1.0889 / 1.1394 |
| battle on round 2 | 0.2811 / 0.3376 / 0.3642 | 1.0676 / 1.0923 / 1.1162 |
| battle on round 3 | 0.2794 / 0.3573 / 0.4027 | 1.0686 / 1.0827 / 1.0921 |
| burst off round 1 | 0.0880 / 0.1270 / 0.1422 | No pass |
| burst off round 2 | 0.0876 / 0.1288 / 0.1388 | No pass |
| burst off round 3 | 0.0885 / 0.1256 / 0.1334 | No pass |
| burst empty round 1 | 0.0887 / 0.1273 / 0.1575 | No pass |
| burst empty round 2 | 0.0888 / 0.1333 / 0.1510 | No pass |
| burst empty round 3 | 0.0888 / 0.1267 / 0.1535 | No pass |
| burst on round 1 | 0.2852 / 0.3357 / 0.4000 | 0.9645 / 0.9745 / 0.9772 |
| burst on round 2 | 0.2836 / 0.3339 / 0.3594 | 0.9638 / 0.9747 / 0.9766 |
| burst on round 3 | 0.2772 / 0.4057 / 0.5333 | 0.9587 / 1.0493 / 1.0678 |

The grid pools the three rounds. Both 1,000-instance medians met
0.30 ms. Both p99 and worst **missed**. The attached case includes
1,000 stationary parent transforms. Inside here is the old sparse view.
Empty had no compute or draw. The small difference from disabled
does not establish a speedup.

| Case | CPU | GPU draw |
|---|---|---|
| Off | 0.0496 / 0.0830 / 0.2014 | No pass |
| Empty | 0.0484 / 0.0757 / 0.1064 | No pass |
| Grid, 300 | 0.1889 / 0.2581 / 0.3987 | 0.8328 / 0.9130 / 1.2373 |
| Inside, 300 | 0.1859 / 0.2292 / 0.2814 | 0.2675 / 0.2761 / 0.3055 |
| Grid, 1,000 | 0.2732 / 0.3315 / 0.4123 | 0.9110 / 0.9363 / 1.0310 |
| Attached, 1,000 | 0.2992 / 0.3688 / 1.3096 | 0.9159 / 0.9355 / 0.9798 |

### Simulation checks

Each live run pools three rounds of 100 at 200,000 living particles.
The one-effect checks use 1,066,052 candidates and 60 steps per run.
Their p99 equals the maximum. No rendering is included.

| Case | CPU | GPU |
|---|---|---|
| 300 live emitters, run 1 | 0.0933 / 0.2108 / 0.2852 | 0.0646 / 0.0758 / 0.0860 |
| One force, run 1 | 0.0524 / 0.1689 / 0.1689 | 0.6712 / 0.7007 / 0.7007 |
| Three forces, run 1 | 0.0337 / 0.0772 / 0.0772 | 0.6738 / 0.7250 / 0.7250 |
| 300 live emitters, run 2 | 0.0858 / 0.1875 / 0.2735 | 0.0589 / 0.0703 / 0.0708 |
| One force, run 2 | 0.0368 / 0.2350 / 0.2350 | 0.6743 / 0.6979 / 0.6979 |
| Three forces, run 2 | 0.0368 / 0.0690 / 0.0690 | 0.6763 / 0.7311 / 0.7311 |
| 300 live emitters, run 3 | 0.0894 / 0.1802 / 0.2228 | 0.0578 / 0.0692 / 0.0800 |
| One force, run 3 | 0.0358 / 0.0812 / 0.0812 | 0.6754 / 0.7209 / 0.7209 |
| Three forces, run 3 | 0.0386 / 0.0704 / 0.0704 | 0.6750 / 0.7346 / 0.7346 |

The live step met 0.50 ms. Compare one-effect GPU medians with the
earlier 0.71 / 0.74 ms. The original solver is unchanged. CPU medians
vary around the old 0.05 ms figure. Do not infer a speedup or a
worst-case guarantee from these separate runs.

The continuous runs use three rounds of 500 after 1,000 warm-ups. The
candidate count can include dead particles. The second group changes
the seed and push for every asset.

| Emitters / plans | Candidates | CPU | GPU |
|---|---|---|---|
| 0 / 1 | 0 to 0 | 0.0000 / 0.0000 / 0.0001 | No pass |
| 1 / 1 | 198 to 201 | 0.0422 / 0.1659 / 0.2124 | 0.0068 / 0.0081 / 0.0161 |
| 100 / 1 | 19800 to 20100 | 0.0450 / 0.1643 / 0.2034 | 0.0141 / 0.0215 / 0.0239 |
| 300 / 1 | 199800 to 200400 | 0.0985 / 0.1778 / 0.5198 | 0.0785 / 0.0948 / 0.1203 |
| 1000 / 1 | 198000 to 201000 | 0.1266 / 0.1740 / 0.3034 | 0.0865 / 0.1027 / 0.1185 |
| 100 / 100 | 19800 to 20100 | 0.0488 / 0.1733 / 0.2042 | 0.0140 / 0.0216 / 0.0248 |
| 300 / 300 | 199800 to 200400 | 0.1049 / 0.1763 / 0.2442 | 0.0797 / 0.0980 / 0.1340 |
| 1000 / 1000 | 198000 to 201000 | 0.1740 / 0.2297 / 0.3141 | 0.0894 / 0.1079 / 0.1221 |

### What changed after comparison

Moving the depth lookup after the zero-coverage test kept the changed
pixel count identical in both short views. In three 100-frame rounds the
burst GPU draw medians went from 1.0049, 0.9997, 1.0025 to 0.9663,
0.9664, 0.9657 ms. Battle went from 1.0588, 1.0607, 1.0615 to 1.0626,
1.0647, 1.0594 ms. Keep the saving on large discs. No gain is evident
on small ones. One early burst round reached 3.9355 ms. The final long
run below the 2 ms target does not guarantee all future frames.

Reusing stationary poses and repeated clock conversions did not pay for
the extra checks. CPU for the 1,000 grid went from 0.2698 / 0.3512 /
0.3645 to 0.2771 / 0.4181 / 0.4750 ms in short runs. A second shader
branch skipping the size hash when variety is zero also failed to lower
the battle median. We removed both experiments.

### Allocation counts

The [heap counter](../gems/vfx/client/examples/count_vfx.rs) includes
the Rust render schedule, wgpu, graph and submission. It counts allocation
and reallocation calls across the process, outside fixed ticks and without
a timing query. After 1,000 warm-up frames, three sets of 500 consecutive
frames on the same target gave these counts per frame.

| Grid | Round 1 | Round 2 | Round 3 |
|---|---|---|---|
| Disabled | 128 / 128 / 129 | 128 / 128 / 128 | 128 / 128 / 129 |
| Empty | 129 / 129 / 130 | 129 / 129 / 129 | 129 / 129 / 130 |
| 1,000 running | 248 / 251 / 251 | 248 / 251 / 251 | 248 / 251 / 251 |

**Zero allocations failed.** The difference in medians is one call for
empty and 120 calls for active compared with disabled. This does not
attribute the calls to individual libraries. The shared playback test
separately requires zero allocations while changing 1,000 sockets.
The fixed limits protect effect storage. They do not prevent temporary
allocations in submission, document animation or changing strike history.

### Picture review

On Metal the [edge tests](../gems/vfx/client/tests/edges.rs) checked
60 paired frames. Each row includes six still and six moving views.
The test uses 320 × 192 against 1280 × 768, linear RGB, the same time
and zero frame delta. Each frame must pass in every 16 × 16 tile.
For the two new rows the sample density changes while logical viewport
and particle choices stay fixed. Only the effects are scored. A separate
test keeps the range geometry, then cancels all 300 starts together.

| Sequence | Worst spatial error | Worst change error |
|---|---:|---:|
| Dust | 0.00296 | 0.00417 |
| Trails | 0.00599 | 0.00836 |
| Lightning | 0.00316 | 0.00260 |
| Battle | 0.00439 | 0.00617 |
| Burst | 0.00234 | 0.00290 |

Both limits remain 0.02. Disabling the low-resolution dot fragment
deliberately failed both new tests. Restoring it passed. No sample can
rule out flicker in arbitrary assets, camera paths or other backends.

In the six separate weather images the day and above-water sparks are
clear. Against the sun the lower sparks merge with the reflection.
The water is nearly black at night and the distant haze looks flat.
Close points are large soft circles. The burst measures dense emissive
coverage, without volumetric smoke, mutual extinction or a shock front.
The arena is a diagnostic scene. The repeated turret silhouettes and
streaks of reflected light are conspicuous. Check Vulkan and DX12 on
real hardware before extending the Metal results to other backends.

## Phase 6. Shared starts

Enable the `network` feature of `ae-gem-vfx` on the server and of
`ae-gem-vfx-client` on the client. Both sides add WorldGem,
ReplicationGem and VfxGem. Call the following before `app.protocol`.

```rust
use ae_gem_vfx::{EffectId, network};

let dust = EffectId(17);
let rules = [network::Rule {
    id: dust,
    ticks: 200,
    priority: 42,
    lightning: false,
}];
assert!(network::install(&mut app, &rules));
```

Load the matching file as dust on clients. Give players a Viewpoint on
the server as for other replicated entities. When game rules authorize
an action, start the effect in the server world.

```rust
let entity = network::start(world, Some(player.id), dust, at, seed, parameters);
```

Use the authenticated PlayerId. Only server events with no player cause
may use None. A rejected start returns None. Despawn the returned entity
to stop early. Do not move it or attach gameplay components. This path
does not register any command from clients. The sender, priority, expiry,
file paths, shaders, collision data and individual particles stay off
the wire. Effects have no authority over damage or other game rules.

### Limits and time

- Each [start](../gems/vfx/shared/src/network/mod.rs) has the standard
  replicated place plus a fixed set of fields. The payload is at most
  58 bytes with postcard, before the place, identity and message framing.
  It contains three u32 values, five floats, an option tag and at most
  two sector indices and three more floats. The engine rounds the origin
  to about 8 mm per axis. Server heights are in [-131072, 131072) m.
- A rule lasts 1–3,600 game ticks. Use identical rules, files, terrain
  revisions and tick rates. Bump the game protocol version when changing
  them. The protocol checks registered types and tick period. It does
  not hash file contents. There are at most 1,024 unique rules. Only a
  lightning rule allows a target. Clients check numeric limits again
  before admitting a request.
- One player can have 16 records, with a burst of 16 starts and a refill
  of eight per simulated second. Removal does not grant rate credit.
  There is room for 1,024 sender buckets. A full table refuses new senders
  until credit recovers. The region admits 1,023 starts plus a local primary
  slot. At capacity only a higher priority can evict the lowest. Visibility
  and the byte budget come from replication. Drawing has its own limits.
- An entity appears reliably on entry to interest and disappears reliably
  on exit. The client remembers its handle even if drawing evicts it. Reuse
  of a slot changes its generation. A delayed stop cannot cancel its next
  occupant. On re-entry the same start tick still applies.
- Clients use the newest server tick received, advancing between packets at
  the agreed rate. Time cannot go backwards in a session. A second without
  a newer tick clears remote playback. A fresh sample allows reconstruction.
  Delay still affects the estimate. This is a single server clock. Transfers
  to regions that shift tick numbers need a common epoch.
- This version sends fixed origins and immutable parameters. Moving world
  sources require earlier poses and remain local. A late join replays up to
  eight simulation steps per render. Constant inputs skip extinct births.
  Animated inputs may need the full history. Hidden recovery avoids drawing
  a younger effect, but a short effect can expire before recovery finishes.
  No GPU wait or readback is needed in the game.

### Reproduce

```sh
cargo test -p ae-gem-vfx --features network
AE_REQUIRE_GPU=1 cargo test -p ae-gem-vfx-client --features network --test network
cargo bench -p ae-gem-vfx --features network --bench network
```

### Network measurements on 23 December 2026

Apple M4, 16 GB, release. Before the run two samples showed 92–94%
CPU idle, load 3.33–3.44 and 3–4% GPU use. One simulated link,
one server and one late client, default tick rate, all starts visible.
Each round has 180 warm-up ticks and 600 timed ticks per case.
Times include the whole local tick of that side. There is no socket,
window, scene or GPU work. These times alone cannot establish the
0.3 ms whole-frame goal. Times in microseconds are median / p99 / worst.

| Starts | Server 1 | Client 1 | Server 2 | Client 2 | Server 3 | Client 3 |
|---|---|---|---|---|---|---|
| Off | 3.42 / 6.96 / 22.62 | 1.88 / 2.71 / 15.88 | 2.04 / 2.12 / 3.79 | 1.00 / 1.12 / 8.12 | 1.83 / 1.96 / 2.33 | 0.96 / 1.04 / 5.67 |
| Empty | 4.50 / 4.75 / 4.96 | 2.25 / 2.46 / 10.96 | 2.08 / 3.83 / 54.88 | 1.08 / 1.58 / 7.62 | 1.92 / 2.04 / 11.08 | 1.04 / 1.12 / 1.17 |
| 1 | 4.25 / 4.50 / 7.92 | 2.33 / 2.54 / 2.62 | 2.17 / 2.71 / 3.79 | 1.17 / 1.46 / 9.92 | 2.08 / 2.21 / 2.25 | 1.08 / 1.21 / 1.21 |
| 100 | 6.46 / 7.33 / 11.58 | 3.83 / 4.38 / 4.42 | 4.00 / 5.21 / 10.88 | 2.42 / 3.08 / 3.96 | 4.00 / 4.12 / 5.12 | 2.46 / 2.54 / 3.08 |
| 1,000 | 23.83 / 26.42 / 30.67 | 16.29 / 18.00 / 18.21 | 20.75 / 23.67 / 25.12 | 13.88 / 16.33 / 17.79 | 20.96 / 26.75 / 57.29 | 14.50 / 18.75 / 28.79 |

Warm-up sent 1,620 bytes with the feature off or empty, 1,666 with
one start, 5,832 with 100 and 45,485 with 1,000. The last case adds
43,865 bytes. All cases sent 5,400 bytes in the next 600 ticks.
These counters exclude transport headers. They do not cover a battle
with repeated starts and stops or multiple recipients. The effect tables
reserve space up front. The engine still creates replicated entities
and transport buffers. Zero allocations across the entire stack remain
unverified.

The simulated loss test uses 25% loss and 3–7 ticks of delay.
A separate Metal test uses two clients, a stationary camera and a 384 × 216
picture with zero frame delta. The second joins after 76 ticks. Require
no draw ranges during recovery and exact equality for at least six
nonempty frames at the same server time. Using local time instead broke
the comparison. Ignoring the slot seed also broke the core particle test.
Both faults were removed. These are replay checks, separate from the
moving-camera tests below.

## Phase 5. Live controls and ground contact

The [client](../gems/vfx/client/src/lib.rs) uses [Astra VFX 399ff24](https://github.com/astra-3d/astra-vfx/tree/399ff2428cab692e0fffbde51f8267162cab700e).
Run the [moving example](../gems/vfx/client/examples/follow.rs) from the engine workspace.

```sh
cargo run --release -p ae-gem-vfx-client --example follow
AE_REQUIRE_GPU=1 cargo test -p ae-gem-vfx-client --test controls
```

The upper gold cloud travels with its parent. The lower blue particles
stay in the world after birth. A bolt points at the moving lower source.
The path crosses a sector boundary a million sectors away.

### Game inputs

Keep the handle from Playback::spawn or use Playback::primary after play.
Supply the full set to Playback::configure. A stale handle cannot change
the new occupant of a reused slot. Omitted values reset to defaults.
Parameters::new accepts at most four pairs, rejects duplicates, unknown
names, invalid coordinates, nonfinite numbers and wrong types.

| Name | Value | Range and meaning |
|---|---|---|
| colour | Value::Rgb | Three linear multipliers from 0 to 16 |
| strength | Value::Number | Light multiplier from 0 to 8 |
| size | Value::Number | Width multiplier from 0.01 to 16 |
| target | Value::Point | Lightning endpoint within 4,096 m of the start and current source origin |

Colour, strength and size affect drawing only. The shader scales the width
before the pixel filter. The area estimate includes the size multiplier.
A changed target updates current strikes even at a frozen tick. The
authored end shape is replaced. Other authored colliders can still stop
the bolt. A target on a particle asset is invalid. The shared crate cannot
inspect files. The client removes invalid requests when resolving the asset.

An Attachment follows the parent's sector and transform. The offset uses
the parent's scale and rotation. Particle widths use the size parameter.
Local space rotates and moves the whole effect, including history. World
space transforms only new particles. Forces and file colliders remain in
the original frame. Use Start.at close to the source. World particle
emitters retire beyond 4,096 m from that anchor to preserve precision.
A world bolt follows the source with axes fixed to the world. Removing
the parent removes its effect.

FixedLast records rigid poses for world births and local ground contact.
Each slot has a bounded ring covering its batch's longest lifetime plus
one slow tick. Samples take 28 bytes each, at most 662 per slot, or
18,980,864 bytes for 1,024 slots. Slots reuse their memory across
generations. Steps between ticks use the pose of that tick. The local
draw frame follows Smooth when present. Missing samples before initial
attachment use the earliest recorded pose. A fresh client cannot infer
past entity motion from a single current transform. Do not promise exact
network replay for these inputs. Frame-only pose changes also lack tick
history. Ordinary local effects need no saved poses.

### Ground

Build VfxGround::new from a level-zero PageId, a Scale, a square array
of borrowed terrain pages in row order and a game revision. Install it
before RenderStartup. Calls to VfxAsset::on_ground opt particle assets in.
An absent grid cancels these requests. Pages must have consistent edges.
No terrain streaming, readback or CPU height query runs per particle.
The grid is immutable for that batch. At most four 256 m pages fit along
each axis. The largest grid is 513 × 513 f32 heights, 1,052,676 bytes
each on CPU and GPU. The application must choose a region that covers
the effect and use matching revisions for replay.

The solver transforms the segment to grid coordinates and walks integer
x, z and x minus z crossings. Each interval lies in a single terrain
triangle. Test signed height at both ends, stop at the first contact,
then reflect velocity using the file's bounce. There are at most 18
interval tests. A point leaving the grid or moving more than 7 cells
in combined horizontal distance in one step retires. This bounds work
at the cost of losing extreme outliers. There is one contact per step.
The test follows the particle centre. No dynamic mesh or overhang collision
is provided beyond authored analytic bodies.

### Measurements

M4, release, same idle checks and units as below. A one-dimensional CPU
prototype used 200,000 paths with start x in [4,8), distance in [0,6)
and height in [0.5,1). A triangular ridge peaks at height 1 at x = 8
and reaches zero one cell to either side. Exclude paths starting inside.
Over 300 timed passes after ten warm-ups, a single endpoint gave 15,312
hits at 0.3673 / 1.0334 / 1.2352 ms. Four equally spaced tests found
66,590 at 1.2015 / 1.3584 / 1.3943 ms. Visiting crossed grid edges found
128,756 at 1.6322 / 1.8891 / 1.9680 ms. The full GPU solver also visits
the diagonal. A GPU fixture launches a point at 240 m/s across a ridge
and checks the contact position and reflected velocity.

Run measure_batch in the tool with --live and with --live --ground.
Both measured the tenth step of 300 effects with 200,000 living points
and one force in three rounds of 100. With ground, sources were distributed
over a 513 × 513 grid with heights repeating 0, 0.02 and 0.04 m.

| Case | CPU median / p99 / max, ms | GPU median / p99 / max, ms |
|---|---|---|
| No ground | 0.0895 / 0.2008 / 0.3048 | 0.0620 / 0.0737 / 0.0958 |
| Ground | 0.0927 / 0.1941 / 0.2242 | 0.0887 / 0.0939 / 0.0955 |

The engine run uses the same settings as the earlier grid below. The
extra case adds 1,000 separate stationary entities with local attachments
and tint. These costs cover rendering, including entity queries. The
fixed tick that records moving poses is outside the render timer.

| Scene at 2560 × 1440 | CPU median / p99 / max, ms | GPU draw median / p99 / max, ms |
|---|---|---|
| Without gem | 0.0476 / 0.0823 / 0.0900 | No pass |
| Empty gem | 0.0456 / 0.0796 / 0.1124 | No pass |
| Grid, 300 | 0.2055 / 0.2510 / 0.5477 | 0.8412 / 0.8640 / 0.8943 |
| Inside, 300 | 0.1990 / 0.2693 / 0.2995 | 0.2720 / 0.2872 / 0.3123 |
| Grid, 1,000 | 0.2694 / 0.3623 / 0.3822 | 0.9110 / 0.9862 / 1.3242 |
| Attached, 1,000 | 0.2890 / 0.3610 / 0.4047 | 0.9152 / 0.9659 / 1.0427 |

The 0.30 ms CPU target still fails at p99 and on the slowest frames.
The 300-effect grid stayed below 1 ms. The same sparse close view still
cannot establish the cost of a dense explosion. The moving example ran
for 70 window frames on M4. The 36 paired reference frames retained the
earlier worst errors. A separate check compared 140 ticks of moving
births with and without intermediate pictures across a sector edge.
Forcing every step to use the last pose broke pixel equality. Restoring
the recorded sequence made it pass again.

## M4 results for phases 1 to 4

2026-12-23, Apple M4, 10 CPU and 10 GPU cores, 16 GiB, Metal, release.
All triples are median / p99 / maximum in milliseconds. Before each run,
wait for two samples with at least 80% idle CPU, GPU use at most 15% and
one-minute load below 5. These checks cannot rule out later contention.
This earlier run used [the four core crates](https://github.com/astra-3d/astra-vfx/tree/efee2ca049906beb528ff8229f5d3e7751e6b513).
The shared crate's all-features tree contains neither ae-render nor wgpu.

### Simulation

Run in the Astra VFX workspace.

```sh
cargo run --release -p vfx-spark --example measure_batch -- --live
cargo run --release -p vfx-spark --example measure_batch
cargo run --release -p vfx-spark --example measure_batch -- --distinct
cargo run --release -p vfx-spark --example measure_sparks
```

One force, no drawing. The first case warms up for 100 ten-step sequences,
then measures step ten in three rounds of 100. The warm-up checks every
age and lifetime on the GPU records outside the timer. Two rates give
200 × 670 + 100 × 660 = 200,000 living points. One dispatch met the
0.50 ms GPU target even on the slowest measured step. The other rows
use 1,000 warm-up steps and three rounds of 500 steps. Counts there are
candidate intervals, which can include dead points. Distinct plans change
the seed and force. No readback runs in the game loop.

| Instances / assets | Points | CPU | GPU |
|---|---|---|---|
| 300 / 2 | 200,000 live | 0.0852 / 0.1670 / 0.1913 | 0.0602 / 0.0715 / 0.0732 |
| 0 / 1 | 0 | 0.0000 / 0.0000 / 0.0000 | No pass |
| 1 / 1 | 198–201 | 0.0429 / 0.1440 / 0.2158 | 0.0067 / 0.0080 / 0.0136 |
| 100 / 1 | 19,800–20,100 | 0.0443 / 0.1578 / 0.2100 | 0.0140 / 0.0206 / 0.0228 |
| 100 / 100 | 19,800–20,100 | 0.0471 / 0.1594 / 0.1918 | 0.0140 / 0.0214 / 0.0225 |
| 300 / 1 | 199,800–200,400 | 0.0938 / 0.1517 / 0.2503 | 0.0750 / 0.0868 / 0.1092 |
| 300 / 300 | 199,800–200,400 | 0.0997 / 0.1419 / 0.1663 | 0.0719 / 0.0843 / 0.1054 |
| 1,000 / 1 | 198,000–201,000 | 0.1176 / 0.1535 / 0.1773 | 0.0852 / 0.0969 / 0.1083 |
| 1,000 / 1,000 | 198,000–201,000 | 0.1572 / 0.2020 / 0.2410 | 0.0732 / 0.0849 / 0.1036 |

The original single-effect solver at 1,066,052 candidates gave these
results. Each round has 60 samples so nearest-rank p99 equals the maximum.
The previous reported medians were about 0.05 CPU and 0.71 / 0.74 GPU.
There is no sign of a median regression here. A matched old binary would
be needed to establish a speedup.

| Forces / round | CPU | GPU |
|---|---|---|
| 1 / 1 | 0.0362 / 0.2029 / 0.2029 | 0.6707 / 0.7035 / 0.7035 |
| 1 / 2 | 0.0365 / 0.1695 / 0.1695 | 0.6735 / 0.7492 / 0.7492 |
| 1 / 3 | 0.0366 / 0.1692 / 0.1692 | 0.6719 / 0.7128 / 0.7128 |
| 3 / 1 | 0.0340 / 0.1506 / 0.1506 | 0.6732 / 0.7549 / 0.7549 |
| 3 / 2 | 0.0340 / 0.1002 / 0.1002 | 0.6738 / 0.7046 / 0.7046 |
| 3 / 3 | 0.0327 / 0.1660 / 0.1660 | 0.6732 / 0.7035 / 0.7035 |

### Drawing in the engine

```sh
cargo run --release -p ae-gem-vfx-client --example measure_vfx
```

The [benchmark](../gems/vfx/client/examples/measure_vfx.rs) runs off screen
at 2560 × 1440. It discards 30 warm-ups and pools three sets of 100 frames.
CPU covers the tenth Render schedule, graph recording and submission.
GPU covers the VFX draw pass only. The harness reads timestamps after the
timed section. Each populated scene has 200,000 emissive points at step
ten, one force and no trails. The grid repeats the same seed. The close
view puts all 300 emitters around the eye and reduces detail on all of
them. There are no game objects, weather, network or presentation costs.
These synthetic views leave the real battle and explosion targets open.

| Scene | CPU | GPU draw | Pixels with red above 12 |
|---|---|---|---|
| Without gem | 0.0526 / 0.0975 / 0.1208 | No pass | 0 |
| Empty gem | 0.0526 / 0.0846 / 0.0968 | No pass | 0 |
| Grid, 300 | 0.1965 / 0.2510 / 0.2727 | 0.8399 / 0.8666 / 0.8878 | 716,738 |
| Inside, 300 | 0.1926 / 0.2289 / 0.2370 | 0.2732 / 0.2829 / 0.3144 | 215,575 |
| Grid, 1,000 | 0.2548 / 0.3270 / 0.3900 | 0.9114 / 0.9341 / 1.3029 | 953,248 |

The 1,000-effect CPU median met 0.30 ms. The p99 and worst frame missed.
The 300-effect grid stayed under 1.00 ms. An early close view rendered
black. We discarded that result. Families with the same birth numbers
used to disappear together. Mix in the owner's slot and narrow the fade
band near zero. All active cases must now light more than 10,000 pixels.
The close view stayed below 2.00 ms but lit only 5.85% of the screen.
A few oversized discs remain. This is too sparse to stand in for a dense
explosion. Test broader coverage and camera motion before accepting it.

The grid used the same rates and camera throughout. GPU draw times were
1.4143 / 1.4666 / 1.4875 for individual quads and
1.2190 / 1.2477 / 1.2712 for indexed pages of 64 quads.
A separate emissive point shader gave 1.0115 / 1.0665 / 1.5172.
Returning zero instead of discarding gave 1.0195 / 1.0489 / 1.0923.
Linear offsets with depth from the rasterizer gave 1.0340 / 1.0754 / 1.0930.
Both experiments were reverted. A triangle enclosing the disc and the
tiny-pixel filter reduced vertex work and gave the final grid result above.
Keep indexed pages for lit particles, trails and bolts.

### Picture checks on Metal

We compared 36 pairs across dust, embers and lightning. Each sequence has
six still and six moving frames. The worst spatial tile was 0.00599 and
the worst change in a tile was 0.00836, both under 0.02. Earlier embers
failed at 0.02938 and 0.03204. Counting a cap on every trail piece added
bright spots. Charge caps to the head once, fade old pieces and distribute
energy along the track. A deliberate white output in the low-resolution
path raised the spatial error to 0.14079. Restoring the shader passed
the same test. This sample cannot rule out flicker in other views.

The picture tests also passed a sector crossing in both directions with
a resize, simultaneous removal of 100 effects, a wall and soft contact,
a lower drawing budget and replay after sleeping. Six pairs at 640 × 360
showed visible sparks in daylight, at night, against the sun, above water,
in haze and near the eye. Close sparks look like pale, thick beads. Against
the sun some disappear into the reflection. The night sky has bright cloud
edges and the low sun has rectangular patches even with the effect off.
These test scenes change the weather abruptly. Inspect again with settled
cloud history before diagnosing the background.

## Phase 4. Visibility and drawing limits

Run the [grid](../gems/vfx/client/examples/many.rs) in two modes. The second
brings the camera closer, gives the centre higher priority and requests a
smaller budget. Use the same camera and content for actual timing comparisons.

```sh
cargo run --release -p ae-gem-vfx-client --example many -- 1000 --mixed
cargo run --release -p ae-gem-vfx-client --example many -- 1000 --mixed --tight
```

### What sleeps

The engine uses the interpolated camera and sector-relative distances.
The solver supplies a sphere for fixed emitters. It allows for the fastest
launch, forces, splits, straight trails, the width curve and the longest
possible life. For a bolt it includes the bend, forks and twigs. Unknown
bounds, animated inputs and particles with colliders keep simulating.
The editor uses a separate, tighter framing estimate for its camera.

A sleeping request holds its handle and start tick but releases its pages.
The camera wakes it within a margin of 12% of forward distance and two pixels.
An active request sleeps outside a wider margin of 24% and two pixels.
The margins are starting values. With a window, a missing camera or zero
window size puts eligible requests to sleep. For off-screen playback insert
`VfxViewport([width, height])` before Render and keep it current. Without a
window or explicit dimensions the client preserves full detail.

When the view returns, vfx-plan counts earlier births using the same rounding
as each normal step. Only births within one maximum lifetime need replay in
vfx-spark. A bolt uses the active strikes directly. A partially replayed
emitter stays hidden until it reaches its target. The client takes up to
eight particle steps per frame. With time held still, a one-second lifetime
can need eight frames and a ten-second lifetime up to 76. With time moving,
new steps also consume that allowance. A camera cut or a very low frame
rate can therefore delay visibility. Re-entry under load needs measurement.

### What gets drawn

1. The hard limits are still the preallocated pool sizes. Requests enter in
   priority order. A full pool may drop a lower-priority effect immediately.
2. The [drawing budget](../gems/vfx/client/src/budget.rs) estimates cost from
   candidate counts, trail rows, projected width and segment length.
   The defaults are 512,000 pieces and two screens of coverage. Use
   `VfxBudget::new(48_000, 0.5)` for the tight example. The constructor rejects
   invalid inputs. A priority group shares the remaining allowance equally
   as a fraction of each request's cost.
3. A projected sphere diameter between 2 and 16 pixels smoothly changes
   desired detail from one eighth to full. The draw weight can move by
   one eighth per simulation step. Original birth numbers keep each family
   together. Long trails and branches fade before heads and trunks.
4. The client publishes the last draw list once after catch-up. Whole ranges
   with zero weight are removed. The vertex shader skips individual families
   before reading particle data. Reducing draw detail leaves the simulation
   state intact. It saves no simulation work for emitters still in view.

The screen limit is an estimate. A fade can temporarily overshoot it. It
does not cap each tile or guarantee a GPU time. Animated shapes and close
views are the least certain estimates. Check the worst tile and the delay
after a camera cut before choosing production defaults.

`VfxStats` reports culled, warming, running, visible and reduced instances,
published groups, candidates, bolt pieces, dispatches and dropped requests.
Visible means eligible to draw before clipping and filtering individual
pieces. The [GPU tests](../gems/vfx/client/tests/scale.rs) compare a cold
restart to uninterrupted playback at the same tick and check priority under
pressure. The core comparison also checks particle and trail records in birth
order. The M4 results above cover simulation and the synthetic grid.

## Phase 3. Light and depth

The [effect example](../gems/vfx/client/examples/effect.rs) can show dust in daylight
under a blue lamp. Run it from the engine workspace.

```sh
cargo run --release -p ae-gem-vfx-client --example effect -- --lit
```

Call `VfxAsset::lit()` before registration for dust that takes light from the
scene. Other assets and all lightning emit light. The lit path uses ambient light,
sunlight through SunShade and up to four game-selected lights for the view.
`VfxLights::add` accepts a Position, a radius in metres and linear RGB.
Call `clear` before replacing the list. The shader evaluates those fill lights at the segment midpoint in the vertex
stage. It also receives the renderer's point and spot lights through LocalLights.
A lit fragment queries its tile and depth slab for up to 16 scene lamps. Dense
overlaps can therefore omit lights. Startup builds a variant that leaves out
the lamp group for scenes with no local lights.

```text
Opaque scene and terrain → water → sky and haze
    → distant effects → clouds → near effects → underwater colour → tone
```

- The renderer reads reversed depth and adds linear light to the HDR target.
  It fades contact over 10 cm and fades geometry at the camera near plane.
  Additive light needs no particle sort. Absorbing smoke is outside this path.
- The atmosphere shader supplies transmission at the distance of each fragment.
  The sky pass already added scattered light. Without AtmosphereGem the shader
  reads no air textures.
- Without a shade layer there is one draw. With atmosphere and a shade layer,
  both passes use one upload and the same ranges. The vertex shader splits
  brightness by the portion of the cloud layer crossed, then rejects empty
  contributions. Both draws still read the vertices. This approximates the
  view inside clouds. The shade map cannot give the exact density along a
  camera ray or separate a thin high layer. Water depth hides effects behind
  the surface. The water pass takes its refraction picture before effects.
  Submerged effects seen from above therefore lack a refracted image.
- Each active view uploads 272 bytes plus 80 bytes per slot through the last
  occupied slot, at most 82,192 bytes in total after adding live controls. The shader broadens the cubic
  profile by the variance of a pixel and accounts for the area of the end
  caps and strip. For tiny dots, four pixel weights sum to one. The 128 pixel
  radius cap still limits close shots. The budget estimates screen coverage before drawing.

### Hardware checks

```sh
AE_REQUIRE_GPU=1 cargo test --release -p ae-gem-vfx-client --test edges
AE_REQUIRE_GPU=1 AE_PICTURES=target/vfx-pictures cargo test --release -p ae-gem-vfx-client --test weather
```

[Edges](../gems/vfx/client/tests/edges.rs) compares two apps at the same tick,
fraction and zero render delta. Each pair runs Render once per app. The test
compares 320 × 192 pixels against 1280 × 768 in linear light before the display
filter. It checks the worst 16 × 16 tile for both spatial error and the change
in error between frames. The initial limit for each is 0.02 in the largest RGB
channel difference averaged within the tile. A fixture with one corrupt patch
must trigger the temporal assertion. Also check that a deliberate defect in
the real shader fails the test, then restore the shader.

[Weather](../gems/vfx/client/tests/weather.rs) can save pairs with and without
embers by day, at night, towards the sun, above water, in haze and inside the
effect. Two apps share the same view, time and number of renders. The test
checks the central half of each image for a change in more than ten pixels.

## Phase 2. Shared playback

Run the [many example](../gems/vfx/client/examples/many.rs) from the engine workspace.
The number is a request count from 1 to 1,000. The optional mixed scene includes
dust, curved trails and lightning. The example prints counts every 120 frames.

```sh
cargo run --release -p ae-gem-vfx-client --example many -- 1000
cargo run --release -p ae-gem-vfx-client --example many -- 1000 --mixed
```

Register up to 1,024 unique assets in VfxAssets before render startup. The registry
takes precedence over a single VfxAsset. Playback::play replaces the primary slot.
Playback::spawn takes a Start and priority and returns a handle for one of the other
1,023 slots. Playback::cancel checks the generation before freeing it. Requests are
local to a region. Unknown assets expire on the client. Higher priorities win on
exhaustion. Equal priorities keep slot order in the GPU admission pass. A dropped
request is removed, including during catch-up.

The default pool has 8,192 pages of 64 points (16 MiB), 1,024 pages with room for
24 trail samples per point (18 MiB) and 131,072 line records (4 MiB). These are
payload sizes before work lists, shape tables, palettes, CPU storage and driver costs.
A partially occupied page with history costs a full history page. Dense trails can hit
this limit before the point limit. The shader receives an interval of valid lanes per
page. One draw per layer covers the ranges, including partial pages. A static plan reuses its
frame with birth rounding at the current step. The last packed input per asset is
shared within a submission when steps match.

The batch uses the same WGSL birth, motion and bolt functions as the standalone
solver. A page job handles birth, movement and path writes. Lightning has its own
dispatch. There is no required count readback. VfxStats reports CPU-known counts
and requested dispatches including catch-up. Empty playback returns before recording
a draw. These are code paths, not hardware measurements.

The core benchmark runs 0, 1, 100, 300 and 1,000 instances with one force. It
collects median, p99 and maximum for CPU recording and GPU passes. It does not
measure drawing or exact survivor counts. Pool tests cover ring and trail parity,
lightning, eviction, restart and an empty frame. The separate live-count run checks the records at step ten.

## Phase 1. One live asset

The [example](../gems/vfx/client/examples/effect.rs) places a camera and effect in a sector a million sectors from the origin. From the engine workspace run either command on a desktop with a GPU.

```sh
cargo run --release -p ae-gem-vfx-client --example effect
cargo run --release -p ae-gem-vfx-client --example effect -- gems/vfx/client/examples/assets/arc.avfx
```

The first embeds [embers](../gems/vfx/client/examples/assets/embers.avfx). The second reads [lightning](../gems/vfx/client/examples/assets/arc.avfx) from disk. Both files use the tool's format. Pass another trusted path to choose a different asset. Do not pass a network string as a path.

1. Load a VfxAsset with a game-defined EffectId before RenderStartup. The player keeps the plan it received at startup. Hot reload is unsupported.
2. Add ClientGem (or SceneGem with an off-screen target), VfxGem and VfxViewGem. A server only adds VfxGem.
3. Call Playback::play with an ID, a sector-relative Position and a start tick. A new request replaces the previous one. Stop with Playback::stop. Future starts and unknown IDs show nothing. A finished asset stops drawing. The request stays available until cancelled or replaced.
4. The client uses the file seed, integer ticks and the fraction between ticks. It runs at most eight particle steps per frame, preserving step order after stalls. Catch-up can lag. Lightning reconstructs the active strikes at the requested step.

The [loader](../gems/vfx/client/src/asset.rs) accepts one active particle or lightning node. The current limits are 64 KiB, 64 nodes, 128 links, eight inputs per source, force, collider or shape list, ten seconds of life, 65,536 particle slots or lightning pieces, and 262,144 trail samples. The estimate rounds births up for every step. This can reject sparse effects with long lives. Rate, amount, life, trail, branches, size and width must be constant. Active fluid solvers, rock surfaces and lights are unsupported. Existing model checks still apply. Only the client links the four pinned tool crates. The two projects use the same wgpu and glam versions. The transitive pollster versions differ (0.4 in the tool and 1.0 in the renderer).

The [scene shader](../gems/vfx/client/src/draw.wgsl) reads the tool's points, history and lines. It clips at the near plane, softens 10 cm of contact, and caps projected radii at 128 pixels. The first pass was emissive. Phase 3 adds optional lighting. Phase 4 adds a global screen budget. The editor's glow filter and exact layering inside clouds are still missing. Motion is computed entirely in vfx-spark. The scene pass caches its bind group until the depth view changes. Animated graphs and dynamic strikes can still allocate. Backend staging and zero allocations remain open. See phase 6 for later network support and limits on seeking.

The [live test](../gems/vfx/client/tests/live.rs) includes file rejection and repeated pictures at one tick. Set `AE_REQUIRE_GPU=1` for mandatory hardware execution. The measurements above use an off-screen target.

## Phase 0. Research proposal

2026-12-23. The decision in [PROJECT.md](../PROJECT.md#decision-log) sets the name and the direction of reuse. No production dependencies change in this phase.

## Boundary

Local snapshots [engine 5e96c1c](https://github.com/astra-3d/astra-engine/tree/5e96c1c258c352a5843c1146eef0c0cd4f320886) and [tool ab8827a](https://github.com/astra-3d/astra-vfx/tree/ab8827a5cbf80b731f104e47665074294ebb5276). Both locks resolve wgpu 31.0.1 and glam 0.33.12. In phase 1 use the full reviewed Git revision from the tool for all imported crates, then update them together with the lock. Check unified features, especially glam scalar math and libm, and duplicate packages with cargo tree. A local path to another workspace would violate the engine test for gem paths. A pinned external package fits its external dependency rule. Check both tests unchanged on the actual dependency graph before proceeding.

```text
game server -> ae-gem-vfx (astra-engine, typed data, tick, position)
                      | start / active record
                      v
game client -> ae-gem-vfx-client -> astra-engine-client -> render graph
                 | device, queue, camera, depth, weather, land
                 v
.avfx -> vfx-model -> vfx-plan -> vfx-spark -> vfx-gpu point / path / line views
                         ^                             |
Astra VFX window --------+                             +--> vfx-draw on either target
```

Arrows show data flow. The client uses the shared gem and both facades as needed. The server has no graphics dependencies and can use a small approved asset manifest. The tool never imports the engine. Both layering tests already allow solver-neutral views in vfx-gpu. vfx-draw must never import a solver. Wrap the existing device and queue once with Gpu::new. Each region owns its resources. No global state.

- [Plan](https://github.com/astra-3d/astra-vfx/blob/ab8827a5cbf80b731f104e47665074294ebb5276/crates/vfx-plan/src/plan.rs) builds rooms with a minimum of 256 slots and rounds up to a power of two. Frame evaluation builds vectors and follows links. Compile static inputs and bounded changing inputs in the core. Provide a reusable output writer, including strike lists. Keep one definition of spawning, forces, stepping and random numbers.
- [Sparks](https://github.com/astra-3d/astra-vfx/blob/ab8827a5cbf80b731f104e47665074294ebb5276/crates/vfx-spark/src/lib.rs) knows an interval of possible survivors by birth number. Some have already died, others still follow a parent. Preserve birth numbers and family membership across page boundaries. Keep a contiguous specialization of the same WGSL for one large effect. Replace per-node packing, bind creation, colour clones and separate writes in the many-effect path. Add bounded arenas for [lightning](https://github.com/astra-3d/astra-vfx/blob/ab8827a5cbf80b731f104e47665074294ebb5276/crates/vfx-spark/src/bolts.rs), which currently grows buffers and pads all strikes to the largest fork count.
- [Views](https://github.com/astra-3d/astra-vfx/blob/ab8827a5cbf80b731f104e47665074294ebb5276/crates/vfx-gpu/src/results.rs) already separate drawing from simulation. Extend with slices, offsets and borrowed palette IDs. Share point and line shading from [Glow](https://github.com/astra-3d/astra-vfx/blob/ab8827a5cbf80b731f104e47665074294ebb5276/crates/vfx-draw/src/glow.rs) with an external HDR target. Keep the standalone stage, glow chain and exports working. No live fluids, baked sheets, decals, audio or engine editor in v1. No change to the flat volume map.

## Sources and limits

Links below were opened. A dash means no hardware result used or no test device identified for the cited claim. These are ideas and constraints. No sample implementation is needed.

| Source | Hardware | Claim and use here | Where it stops |
|---|---|---|---|
| Epic [Lightweight emitters](https://dev.epicgames.com/documentation/en-us/unreal-engine/niagara-lightweight-emitters-overview) | — | Fixed module sets can remove tick work. Classify dependencies when building the plan. | A dynamic graph cannot always be evaluated from age. No Niagara runtime. |
| Epic [Scalability and effect types](https://dev.epicgames.com/documentation/unreal-engine/scalability-and-best-practices-for-niagara), [significance](https://dev.epicgames.com/documentation/en-us/unreal-engine/API/Plugins/Niagara/UNiagaraSignificanceHandler) | — | Instance limits, spawn scaling and ranking by distance or age. Use shared limits plus projected cost. | Engine-specific asset and scheduling APIs do not map to wgpu. Distance alone misses a huge flash. |
| Epic [Data channels](https://dev.epicgames.com/documentation/en-us/unreal-engine/niagara-data-channels-overview) | — | Events feed a listener per spatial island. Gather by sector for culling. | Do not duplicate GPU buffers at island borders. |
| Epic [Particle collision](https://dev.epicgames.com/documentation/en-us/unreal-engine/using-particle-collision-mode-for-distance-fields?application_version=4.27) | — | Scene depth sees only visible surfaces. Distance fields can include hidden ones. | No engine distance atlas. Use fixed land data for replay. |
| Gareth Thomas, [Compute-Based GPU Particle Systems](https://media.gdcvault.com/GDC2014/Presentations/Gareth_Thomas_Compute-based_GPU_Particle.pdf), GDC 2014 slides | Radeon R9 290X, 1080p | GPU lists, depth collision and tiled drawing. Keep visible indices on the GPU. | DX11 buffer counters and depth collisions are poor fits for portable, repeatable motion. |
| Graham Wihlidal, [GDC 2016](https://www.wihlidal.com/projects/fb-gdc16/), [slides](https://ubm-twvideo01.s3.amazonaws.com/o1/vault/gdc2016/Presentations/Wihlidal_Graham_OptimizingTheGraphics.pdf) | Xbox One, PS4 | Filter and compact work before drawing. Apply to groups of particles. | Console command buffers and wave assumptions are outside the base API. |
| Bridson, Hourihan and Nordenstam, [Curl-Noise](https://www.cs.ubc.ca/~rbridson/docs/bridson-siggraph2007-curlnoise.pdf), SIGGRAPH 2007 | — | Curl of a potential gives a divergence-free velocity field. Spatial turbulence still needs integration. | No free seek through a field. Keep existing force semantics. |
| Iain Cantlay, [High-Speed, Off-Screen Particles](https://developer.nvidia.com/gpugems/gpugems3/part-iv-image-effects/chapter-23-high-speed-screen-particles), GPU Gems 3 | GeForce 8800 GTX, 1600×1200 | Lower resolution can save fill. Redraw edges at higher quality. | Missed fine edges and extra passes. Use reversed depth and test worst tiles. |
| McGuire and Bavoil, [Weighted blended OIT](https://www.jcgt.org/published/0002/02/09/paper.pdf), 2013 | — | Accumulate weighted colour and remaining transmission with ordinary blending. Candidate for dense alpha. | Approximate colour order. Extra attachments and resolve are costly for sparse sparks. |
| Münstermann et al., [Moment-based OIT](https://momentsingraphics.de/Media/I3D2018/Muenstermann2018-MBOIT.pdf), 2018 | GTX 1080 Ti, i7-8700K | Reconstruct transmission from depth moments. Compare overlapping layers. | Additional raster work and numerical sensitivity. No assumption of blendable float32 targets. |
| Adinets and Merrill, [Onesweep](https://arxiv.org/pdf/2206.01784), 2022 | NVIDIA A100 | Reduce radix traffic with a single pass per digit using look-back. Minimise key width. | Polling across groups has no portable progress guarantee. |
| [Specifying and Testing GPU Workgroup Progress Models](https://arxiv.org/pdf/2109.06132), 2021, [WGSL execution](https://www.w3.org/TR/WGSL/#compute-shaders-and-workgroups) | Includes Apple A12, ARM. WGSL is a spec | Tests expose nontermination under weak scheduling. WGSL does not promise concurrent workgroup execution. Use separate dispatches. | No M4 failure inferred. A successful M4 test would still give no portable guarantee. |
| AMD [Parallel Sort 1.3](https://gpuopen.com/manuals/fidelityfx_sdk/techniques/parallel-sort/) | — | Count, reduce, scan and scatter. Existing vfx-gpu Sort has a staged path. | Do not depend on SDK bindings or wave size. |
| Kulikov, [SIGGRAPH 2025 course](https://advances.realtimerendering.com/s2025/), [strand rendering slides](https://advances.realtimerendering.com/s2025/content/Strand%20Hair%20in%20IJGC%20-%20Final%20Slides%20%28Post-Conference%29.pdf) | — | Accumulate coverage for many thin strands. Test overlapping trails separately. | Hair coverage assumptions do not hold for coloured sparks. Avoid per-pixel atomic lists. |
| [WebGPU indirect draws](https://www.w3.org/TR/webgpu/#indirect-first-instance), [Apple threadgroups](https://developer.apple.com/documentation/metal/creating-threads-and-threadgroups) | — | Use zero firstInstance and bounded groups. Also checked installed wgpu-types 31.0.1 render.rs, limits.rs and features.rs. | Apple launch guidance gives no cross-backend guarantee. Check indirect execution support at startup. |

Open legal review item: [US9928033B2](https://patents.google.com/patent/US9928033B2/en) describes a single-pass prefix scan with variable look-back (no device timing used). Avoid this dependency. The tool decision log also flags block bounds for liquid rays, outside this work. No patent clearance or complete search. Could not open [US20230377242A1](https://patents.google.com/patent/US20230377242A1/en), [EP4283466A1](https://patents.google.com/patent/EP4283466A1/en), the [GDC video page](https://www.gdcvault.com/play/1020002/Advanced-Visual-Effects-with-DirectX) or [hosted wgpu 31 feature docs](https://docs.rs/wgpu/31.0.1/wgpu/struct.Features.html). No claims taken from those pages.

## Decisions to test

Costs below are estimates of work and storage. N is candidate particles, V visible pieces, E active emitters, P covered fragments including overlap, S screen pixels and K nearby lights. At 2560 × 1440 one RGBA16F target takes 28.125 MiB. A cost in operations is not a GPU timing.

### 1. Live storage

- **Shared pages** of 64 slots. One free stack per record format, O(1) per page, one u32 physical index per logical page. A page belongs to one emitter. Keep a deque of partially occupied spans. Give each dispatch a base, birth number, range and emitter. Retire a leading span after its last possible death. Reuse only after all older uses are ordered on the same queue. A live window can straddle two partial pages, so budget up to 126 unused slots per window. No contiguous allocation required.
- Separate pools per effect type use similar time and one arena per type. A rare type can strand the entire unused part while another fills. Separate by data layout only.
- Independent rings give one mask operation per lookup, 32 bytes times each rounded peak even in a lull and O(E) bindings today. Keep a direct linear range for the single large effect if it fits. Benchmark it against the current contiguous path.

A page carries generation and owner. Check both before recycling a delayed command. A fixed retirement queue coalesces birth runs with the same end. Bound sparse dead spans by splitting work at dead runs where known. Reject requests that exceed the span cap. Do not overwrite a surviving parent or reuse a trail row for another generation.

### 2. Work submission

- One solver per instance costs O(E) CPU setup, pipelines and passes, up to four list writes per active particle node and more for paths. Reject on CPU grounds.
- One dispatch over all slots uses no jobs but tests capacity every step. At 1% occupancy it may visit 100 slots per candidate. Reject for idle cost.
- **Active ranges grouped by operation**, O(E + jobs) CPU, 16 bytes per job and one 64-lane group per full page. Reuse the same plan slice for identical plan, step and relevant inputs. Group different graphs by kernel with offsets into fixed tables. One dispatch each for nonempty birth, movement, history initialisation, history sample and bolt generation per tick, then optional visibility work once per picture. Split at device dimensions. Keep per-strike ranges so a short bolt does not pay for 24 forks. Use separate storage ranges per queued tick to avoid writes aliasing before submit. Collapse all same-format pieces to one instanced draw per primitive family and blend mode. No encoder, timestamp or draw when empty.

### 3. Reconstructing from time

- **Recognise a safe subset** in vfx-plan by walking dependencies. A static source with known birth indices, no split, collision, trail history, wind or varying force can in principle evaluate centre from birth, initial speed and age in the vertex stage. Zero persistent particle bytes, repeated work per vertex. Start with stationary points. Even constant velocity evaluated in one multiply may round differently from repeated additions. Enable other formulas only as one shared editor and game rule with parity tests.
- Replaying d ticks in the vertex shader has O(dV) work per vertex and little memory. Reject for long lives and varying inputs.
- **Keep state by default** for feedback, drag, vortex, turbulence, collisions, splits and curved tracks. O(N) per tick plus history. Existing lightning uses strike seed, ends and age. Retain the strike and evaluate geometry in a batch. It needs no previous positions, though emitting many line pieces once can be cheaper than repeated vertex evaluation.

### 4. Particle records

- **Keep two 16-byte vectors** for local position and age, speed and signed lifetime. About 12.8 MB read plus write for 200,000 updates combined. Preserve negative life for pending splits. Put render-only data on the emitter. History costs 12 bytes per sample, 57.6 MB at 24 samples for every one of 200,000 particles. Allocate history only for admitted trails.
- A separate position array and velocity array still move 64 bytes for a full update but allow a 16-byte cull read. Extra bindings, and old point views would need adaptation. Test if culling dominates.
- A 24-byte packed record would move 9.6 MB with manual word addressing. Half velocity and lifetime change trajectories, death and collision. Reject until precision is proven. Adding a 16-byte material vector instead costs 19.2 MB per update if rewritten. Keep colour in shared linear tables.

### 5. Culling and drawing

- **CPU** tests conservative sector-relative swept bounds in O(E) and emits direct ranges for sparse small jobs. About 16 bytes per bound. No occlusion assumption. Include target, trail extent, delayed births and radius. Unknown bounds stay visible.
- **GPU** for dense partly visible ranges counts survivors, scans group counts, scatters in stable birth order and writes a 16-byte draw record. O(N + V) and 4V bytes for indices plus group counts. Use the same path on Metal, Vulkan and DX12. End compute before reading arguments. Set firstInstance to zero, pass a base separately. If indirect execution is unavailable use CPU counts with clipped dead vertices.
- Atomic append has O(V) contended increments and 4V bytes. Order varies and dense views contend. Avoid for reproducible pictures. Reject previous-depth occlusion initially because a camera cut can hide new flashes. No multi-draw count, float atomics, global spin waits or mandatory subgroups.

### 6. Transparency

- **Additive first** for current luminous points, trails and bolts. O(P), no sort buffer. Preserve scene alpha. No mutual extinction in the current tool. Additive floating-point sums still need stable traversal for repeatable pixels.
- Per-effect sorting costs O(E log E) and about 8E bytes for centre keys and indices. Cheap but interpenetration and depth swaps are visible. Reject.
- **If alpha is needed**, use a common stable depth stream including emission behind attenuators. A global radix sort moves O(dV) records over d digits, at least 16V bytes for two key/index pairs, about 3.2 MB at 200k. Existing Sort uses four 4-bit rounds for 16 bits. Depth ties use canonical effect and birth order. Split long ribbons at segment boundaries. Centres cannot order intersecting surfaces exactly.
- Weighted blending needs O(P + S), about 35.16 MiB extra with RGBA16F and R16F. Test only if colour bias is acceptable. Four moments plus total absorbance at half precision already cost 10 bytes per pixel before shading and require another geometry pass. Reject moments for v1. Neither solves ordering against an unrelated renderer that already composited its transparency.

### 7. Coverage

- **Tight oriented strips**, clipped in view space before division, plus smooth subpixel coverage. O(P) and no extra target. An ideal circle covers only π/4 of its square. More vertices can lose on tiny points. Test clipped corners only for large ones.
- Half width and height can reduce interior samples to P/4 but add a 7.03 MiB colour target, depth and a full-screen resolve. Never just average depth. Record min and max, reject depth-incompatible taps and recompute discontinuities at full resolution. The current graph creates full-size textures. A reduced target would need separate bounded resources. Keep this optional.
- **Budget tile coverage** as well as total area. A 16×16 tile grid needs 57,600 bytes per u32 counter at 1440p. Bound bin visits for near-screen shapes by using a separate count for very large ones. Fade oversized low-priority contributors smoothly before they fill the screen. A hard pixel cutoff alone flickers. Initial test caps are two screen equivalents for battle and four inside a burst. These are tuning hypotheses.

### 8. Light

- Per fragment costs O(PK), no cached light, useful only on a few large surfaces.
- Per vertex costs roughly 4VK light tests for quads and interpolators. Useful for long segments with different endpoint light. Wasteful for small dots.
- **Per visible particle** costs VK and 8V bytes for cached half-float RGBA. Skip entirely for self-emission. Use sun, ambient, SunShade and haze. For lit material, compare a bounded list of up to four lights per effect with a future general cluster query. Select from a spatial list once per effect. Blend through selection boundaries. Since the study, the [renderer](../crates/ae-render/src/lights/mod.rs) has added a public lamp query. Phase 3 uses it in the fragment stage.

### 9. First use

- Lazy compilation costs one unpredictable compile per first use and stores only used pipelines. Reject during play.
- Prebuilding every combination of b switches can cost 2^b pipelines in time and memory. Reject arbitrary graph variants.
- **Fixed families** for points, paths, bolts and a few compute operations, created once per device and target format during loading. O(families) pipeline objects. Bind neutral resources for absent weather. Exercise representative draws off screen before play. Track first real frame separately. No shader text from files or dependence on a persistent driver cache.

### 10. Scaling

- Hard top E ranking by sort takes O(E log E) and roughly 8E bytes. A single change may replace a whole burst. Reserve immediate eviction for exhaustion.
- Random thinning every frame costs O(N) with zero records, but sparkles even when still. Reject.
- **Stable thresholds** use 256 priority buckets, O(E + 256) time and 1 KiB of u32 offsets plus indices. Rank by approved priority, projected radius and visibility with stable ID ties. Start testing 2 and 16 pixel LOD boundaries with 20% hysteresis. Limit weight change to 1/8 per tick. Use a fixed seed and family ID to fade through the threshold. Reduce new births by family, secondary branches and trail samples before primary flashes. Preserve original birth numbering. No camera-dependent change to surviving motion. Keep 10% headroom for fade-outs. If exhausted reject the lowest ranked request or reclaim the lowest ranked active effect at a safe boundary. Count every loss.

## Integration details

**Pass order.** In RenderStartup after SceneStartup, find COLOR_TEXTURE and DEPTH_TEXTURE. Use explicit graph order independent of gem registration. Opaque and terrain → water (writes depth) → sky and its haze composite → clouds → near effects → tone mapping. Declare reads of depth and writes of colour. Load colour, sample depth without writing it. Use View::of_frame including interpolation. Reversed z clears to zero. Treat zero as sky, otherwise compare near / depth with fragment view distance on the same axis. Multiply emission and premultiplied alpha by a smooth fade from zero to one over a positive contact width. Use a separate near-plane fade for inside views. Clip trail endpoints before projection. Never sample a colour attachment while drawing to it.

Read haze_before at particle distance. Apply transmission once to emission and include air radiance in proportion to opacity for lit material. Water occludes submerged fragments. There is no claim of refraction through water. Clouds already write the composited picture. A distant spark behind a cloud would incorrectly shine over it. For a known far layer draw after sky but before clouds and blend the handoff by distance for emission. Neither placement solves arbitrary interleaving. Cloud front/back and transmittance are private in [clouds](../gems/clouds/client/src/show.wgsl). Exact integration needs public optical depth by distance from its producer. Do not sample private resources or edit the three protected gems. Keep this as an explicit visual gap.

**Attachment.** Use Position, Sector and settled transforms. Cull in integer sectors first, subtract with i64 on CPU, then convert the small sector delta to metres (1,024 m per sector). For local attachments move all samples with the current interpolated transform. For world emission keep the spawn transform per span and simulate relative to a fixed nearby origin. Rebase position, history, collision and target together at tick boundaries using whole sector shifts. A teleport starts a new span. Preserve old trails until expiry. Never store an absolute f32 map coordinate.

**Collision options.**

| Method | Cost | Verdict |
|---|---|---|
| Depth | O(N), existing depth, several taps for normals | Cheap for visible surfaces. Off-camera gaps and previous-frame motion break seek. Use for soft contact only. |
| **Terrain plus analytic primitives** | O(N × bounded samples), e.g. 2 MiB for 1024² u16 heights plus metadata and shapes | Use fixed-resolution resident terrain pages. Reproduce the triangles of [Relief](../gems/terrain/shared/src/relief.rs), with explicit page version and fixed near-surface sweep. Share body response in the core. |
| Signed distance volume | O(N) queries plus voxelisation and updates, 32 MiB for 256³ R16 alone | Handles overhangs but thin walls disappear and dynamic snapshots are expensive. Defer. |

Prepare a bounded tile atlas from public page data, with an invalid border marker. Never call Relief::height per particle or wait for streaming. Check a swept segment against crossed cell triangles up to eight cells per tick. Bound speed and displacement for effects requesting this guarantee. If data is absent, suppress terrain-dependent births until the specified tiles are ready and replay deterministically, or reject that mode. Dynamic geometry requires authored colliders with known history. No general mesh collision yet.

**Time and network.** Use the core's 60 Hz steps, converting authority ticks with integer ratios. Render interpolation is separate. Replicate the allowed asset ID, place (sector and offset or an authorised attachment), start tick, seed and validated parameters through existing interest and ownership rules. Use the replicated object's identity for deduplication. Send active records on entry, expire by asset duration or removal. Reliable state handles late or duplicate arrivals. No particle packets, hits or gameplay consequences.

Seek analytic work directly. For stateful particles use the same fixed steps since the oldest possible survivor, including history, absolute birth counters and strike indices. Plan::frame is random access, motion is not. Sparks::seek may refuse over 600 steps or the work limit, and jump may omit survivors. Never use jump for exact recovery. Precompute cumulative births for bounded clips. Budget catch-up across ticks outside presentation, skipping expired effects. Admit only profiles with a proven replay bound for immediate late joins. A seed and the latest transform cannot reconstruct earlier world-space emission from an arbitrarily moving entity. The same applies to a changing target or land. Require reproducible inputs from existing entity history or authored curves, or restrict network use to local attachments and constant or time-derived parameters. Never silently show an incorrect trajectory. Timely arbitrary history-dependent join remains unresolved under the packet constraint.

**Validation and caps.** These are proposed admission limits, separate from the tool's 16 MiB, 4,096-node and 16,384-link document limits. Reject over 1 MiB per live asset before reading the body. Stream a bounded count and depth check before model construction. Limit nesting to 32, nodes to 256, links to 1,024, active emitters to 16, sources, forces and colliders each to 8 per emitter. Bound shape counts and samples too. Preflight graph expansion, replay work, fork pieces, history, products and byte offsets with checked arithmetic before allocating simulation resources. A maximally branching strike uses 256 + 24 × 128 = 3,328 pieces. Reject unsupported solver paths and graph cycles. Enforce explicit constant shader loop ceilings even where current editor loops use data lengths. No scripts, expressions, generated shader text or unsafe.

Resolve parameter names to fixed typed slots before play. Reject unknown, duplicate, mismatched, nonfinite and out-of-range values. Initial ceilings are linear RGB 0–16, opacity 0–1, strength 0–8, size scale 0.01–16 and a sector-relative target within 4,096 m. Apply stricter asset bounds and recheck derived values. Limit packets to 256 bytes and eight parameters. Server selects IDs and priorities from an allowlist. Start testing a token bucket of 8 starts/s per sender, burst 16, plus per-recipient limits on active cost and fan-out before broadcast. Bound incoming queues and drop stale work. No network file paths.

## Failure review

| Attack | How the first approach fails | Change and falsification test |
|---|---|---|
| Slow integrated GPU, long paths | 24 samples for 200k consume 57.6 MB before shading | Cap history separately, reduce distant sample count, compare worst tiles at transitions. |
| Slow GPU, mostly dead or hidden | Capacity-wide work and sorting dominate empty scenes | Submit live spans only, skip empty passes, measure 0%, 1% and 100% occupancy. |
| 1,000 unrelated systems with staggered ages | A cache keyed only by effect or shared age misses, allocator stalls | Compile static inputs and bounded tables, cap dynamic work. Stress distinct graphs and same-frame deaths. |
| 1,000 simultaneous late starts | Unbounded replay starves current effects and recycled handles alias | Reserve replay work, verify generations, expire stale records and compare with uninterrupted playback. |
| Camera inside a burst crossing a depth edge | Near-plane expansion, fill, half-size halos and unstable thresholding | Clip first, bound large shapes separately, use stable fades and full-size edges. Test moving occluders and the worst tile. |

### Initial resource envelope

Try 2,048 instances, 4,096 active emitter slots, 1,179,648 particle slots (36 MiB), 1,048,576 trail samples (12 MiB), 131,072 line pieces (4 MiB), 8 MiB for visibility and indirect records, 2 MiB for terrain, 18 MiB for jobs, palettes, staging and other GPU data. Total 80 MiB requested GPU buffer and atlas payload. Budget 32 MiB separately for CPU runtime tables and queues. Driver overhead and shared scene textures are outside these numbers. No extra full-screen target in the base path. Enforce byte caps even when record limits allow more. Preallocate per device limits. Split or scale down at load. Reserve in-flight upload slots, skip new work if none is free, never wait. Verify allocations in the whole frame including backend staging. Reuse UI-independent core structures. No assumption that queue writes are free.

## Prototype evidence

Preliminary only. Apple M4, 10 CPU cores (4 performance, 6 efficiency), 10 GPU cores, macOS arm64. Two standalone Rust programs outside both repositories. Optimised rustc -O, linked to release vfx-plan and vfx-model where needed. No GPU, window or display resolution in the CPU probes. The first run overlapped compilation and had an incorrect expected particle total (199,700 generated against 200,500 expected). Discarded. The final trace adds one slot to each of the first 300 windows for exactly 200,000. Two subsequent runs followed completion of our builds. **System load was not sampled before either run.** A later one-minute load average exceeded 11 on 10 cores. Do not use these timings for acceptance. Repeat only after checking for a quiet machine. Counts and image errors are independent of wall time.

### A. Preparation

Each case warms 1,000 iterations then collects three rounds of 500. Nearest rank median / p99 / maximum of 1,500 samples, microseconds. Time one frame with Instant and consume outputs through black_box. Two independent executions shown. Zero is below clock resolution.

| Operation | Run 1 µs | Run 2 µs |
|---|---:|---:|
| Empty harness | 0 / 0.042 / 0.042 | 0 / 0.042 / 0.042 |
| Same Plan::frame 1,000 times | 1819.292 / 1939.833 / 2386.834 | 1827.584 / 1957.166 / 2150.291 |
| Same input evaluated once | 2.834 / 2.959 / 3.584 | 2.792 / 3.416 / 10.542 |
| 1,000 different plans and offsets | 1819.458 / 1935.917 / 2132.917 | 1844.208 / 3680.833 / 12862.416 |
| Different plans with birth count table | 1.584 / 1.708 / 1.750 | 1.625 / 1.708 / 1.833 |

Build Shape → Source → Particles with one Push, rate 180 + index. Each case writes 1,000 records of 64 bytes containing the fresh count, ID, tick and padding. Same-input step is frame modulo 120. Distinct-input step is (frame + index) modulo 120. Table stores only 120 u32 counts per plan, 480,000 bytes plus vector overhead. Assert every entry against fresh evaluation. This cycles the test input, with no assumption that a real graph repeats after 120 ticks. Full evaluation as a way to get counts misses the entire 300 µs target by itself in these runs. Shared evaluation and lookup omit transforms, changing forces, schedules, uploads and submission. They are lower bounds on the work needed in a game. Re-evaluate after integration.

### B. Storage and job generation

Same timing protocol. For i from 0 to 999 the requested length is 1 + (73i mod 400) + [i < 300]. Bucket by (97i + floor(frame/8)) mod 256. Emit one 16-byte job per ring or page, verify total job lengths. Each interval starts aligned. Counts exclude moving tails, allocator churn, GPU indirection and bindings.

| Scheme | Reserved slots | Jobs | Run 1 µs | Run 2 µs |
|---|---:|---:|---:|---:|
| Current rounding rule | 348,160 | 1,000 | 2.584 / 2.709 / 10.167 | 2.625 / 2.709 / 6.375 |
| 32 | 215,808 | 6,744 | 7.375 / 7.834 / 13.250 | 11.583 / 12.042 / 33.292 |
| 64 | 232,384 | 3,631 | 4.375 / 5.333 / 10.666 | 4.500 / 4.625 / 11.292 |
| 128 | 265,600 | 2,075 | 3.250 / 3.417 / 8.042 | 3.292 / 3.417 / 8.792 |
| 256 | 348,160 | 1,360 | 2.666 / 2.833 / 4.750 | 2.542 / 2.667 / 14.375 |

64 saves 3,704,832 state bytes versus rounded rings and fits one existing move workgroup. It costs extra CPU work. 32 saves another 530,432 bytes but needs 3,113 more jobs. 128 trades another 1,062,912 bytes for fewer jobs. Prefer 64 for the first GPU comparison. These jobs are workgroups within dispatches. They are not individual submissions.

### C. Edge stability

CPU image model, 96×96, 60 frames per camera. A moving soft elliptical intensity max(0, 1 − r²)² crosses a hard line x = 37.1 + 0.19y. Centre (46 + 0.08t, 48), inverse radii (0.032, 0.033), camera advances 0 or 0.23 pixels/frame. Reference averages an 8×8 grid per pixel at exactly the same time. Half resolution uses bilinear reconstruction. Edge variants evaluate 4×4 samples within three horizontal pixels of the known line. Report worst 8×8 tile mean absolute error and worst tile mean absolute change in signed error from the previous frame. First temporal error is zero. Unit peak intensity. Median / p99 / maximum, with p99 equal to maximum for 60 frames.

| Variant | Still spatial | Still temporal | Moving spatial | Moving temporal |
|---|---:|---:|---:|---:|
| Full | .03520 / .03535 / .03535 | .00004 / .00006 / .00006 | .03297 / .03528 / .03528 | .04359 / .05168 / .05168 |
| Half | .06869 / .07018 / .07018 | .00007 / .00013 / .00013 | .07018 / .07653 / .07653 | .05462 / .06336 / .06336 |
| Half with edge samples | .00310 / .00314 / .00314 | .00004 / .00005 / .00005 | .00340 / .00462 / .00462 | .00394 / .00524 / .00524 |
| Full with edge samples | .00231 / .00235 / .00235 | .00001 / .00001 / .00001 | .00311 / .00365 / .00365 | .00394 / .00519 / .00519 |

Both corrected modes assert spatial < 0.02 and temporal < 0.03 every frame. Setting the edge width to zero in a throwaway copy made this fail. Restored version passed. Use full resolution first. The exact line is an oracle. A real single-sample depth texture cannot recover that subpixel information. Test edge estimates against the same reference before considering reduced resolution. No GPU performance or no-flicker claim follows.

## Original targets and remaining checks

The tool's [status](https://github.com/astra-3d/astra-vfx/blob/ab8827a5cbf80b731f104e47665074294ebb5276/docs/status.md) reports 0.71 / 0.74 ms GPU for one / three forces and 0.05 ms CPU at roughly 1,066,000 candidates, plus 2.15 ms for sorting 1,048,576 16-bit keys with values on M4. Historical medians only. The first phase 0 session returned NoAdapter on Metal. A later session had a working Metal device. See the new measurements at the top.

| Apple M4 release, 2560 × 1440 | Target | Result |
|---|---|---|
| CPU for 1,000 effects | ≤0.30 ms | Grid median met. P99 and worst missed. |
| GPU step, 300 effects and 200,000 living | ≤0.50 ms | Met on one force, including worst step |
| Draw same load in battle | ≤1.00 ms | Firing range missed. A live game remains unmeasured |
| Draw inside explosion | ≤2.00 ms | Dense emissive burst met in the long run with reduced detail |
| Empty gem | Zero GPU passes, negligible CPU | No VFX pass. CPU close to disabled |
| Steady play | Zero allocations | Missed in whole frames. Shared slot test passed |

Keep the targets. For further checks, wait for low machine load. Alternate gem absent / idle / active with the same recorded camera, weather, seed and scene. Report counters, pass timestamps and whole-frame differences separately. For each of 1, 100, 300 and 1,000 effects run repeated and distinct assets, staggered ages, trails and lightning. Warm 1,000 frames, collect at least three rounds of 500, report median, p99 and worst for every case including the existing one-effect benchmark. Collect asynchronously in a benchmark harness. No frame-path waits or readback. Test the contiguous specialization against the old build before replacing it.

For real pictures run paired worlds with identical tick, Render count, last frame delta, camera and history. Picture::take runs Render. Never call it twice sequentially in one advancing world for a pair. Assert the clocks agree. Downsample the reference in linear light and check every frame and worst tile, still and moving. Deliberately break each new test once and restore it. Inspect day, night, into the sun, above water, haze and inside a burst. Repeat the visual review on each backend.

Also test zero and full pools, same-tick expiry, resize, device recreation, sector edges in both directions, malformed inputs, lost and slow connections, late join, seed and seek equality on the same machine. Exercise real Metal, Vulkan and DX12 separately. Assert no renderer in the server tree. The results above cover Metal only.
