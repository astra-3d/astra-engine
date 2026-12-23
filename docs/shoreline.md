# Shoreline water in Astra

The island example uses the shared ocean clock, detailed shore heights, a slope-dependent breaker and a local return current. Clients reconstruct foam and impact spray at any time. That analytic model is what servers, boats and distant shores use. Since 2026-12-24 it also feeds a live simulation around the camera, which is what one sees of the surf. See [the simulation](#the-simulation-around-the-camera).

```sh
cargo run --release -p ae-gem-water-client --example sea -- --island
```

The camera starts 1.5 m above sea level beside the breaking front. WASD moves at 4 m/s, including diagonals. Shift still enables fast travel. The [shore benchmark](../gems/water/client/benches/shore.rs) measures the renderer and compares the contact surface to the example terrain. Fluid Flux is a visual and technical reference. There is no matched Unreal performance measurement here.

## Symptoms in the earlier recording

Observations from the 24.64 s Astra recording dated 22.25.42. The camera moves to a second view around 15 s. These times refer to the recording, not the simulation clock in the benchmark.

| Time in seconds | Visible symptom | Test for the next build |
| --- | --- | --- |
| 3.8–5.5 and 11.5–12.9 | A long section of the front turns into a grey-white band. There is little separation between the rising face, falling lip and foam behind it. | Track the crest sideways. Adjacent sections should rise, spill and collapse at different times while forming one connected wave. |
| 6.1–7.1 and 13.3–14.3 | Several plumes merge into a soft wall. A few bright, broad ovals cross the sand. | At eye height, identify the sheet hitting the wash, the larger drops falling back, and patches with little spray between impacts. |
| 7.6–11.1 | The left edge looks sharply cut against the sand. Behind it the shallow water looks smooth for a long interval. | Track the last centimetres of water through the reversal. Small channels in the backwash should pull foam seaward and leave a thinning reflective film. |
| 20.3–24.3 | From above, a wide foam patch meets a much straighter edge. At about 23.1 s separate round puffs are visible along it. | Look down as well as along the coast. The same impact points should spread along the moving front without a row of round stamps. |

The clip shows symptoms. It cannot establish which pixels penetrated terrain or how many milliseconds a pass took. The checks below use the example island and the two implementations.

## Contact measurements

The [bed](../gems/water/shared/src/bed/mod.rs) samples height every 8 m. `Bed::coast` smooths nine samples, a useful way to get a stable travel direction. The [nearest land mesh](../gems/terrain/client/src/draw.rs) joins 2 m samples with triangles. [Water depth bias](../gems/water/client/src/water.wgsl) originally started at an equivalent 7 cm near the beach, while the coverage transition in `water_here` is only 2.2 cm before pixel filtering. Bias can hide a depth conflict while leaving the two contours in different places. Spray also reads this biased depth for its soft intersections.

On the island, sample x = 0 to 30 m in 0.5 m increments. In each section bisect the sea-level crossing along z from 1344 to 1472 m, 16 iterations, for a resolution of 1.95 mm. Compare against [Relief](../gems/terrain/shared/src/relief.rs) with the cooked level-zero page. Candidates resample its vertices into half floats relative to sea level and use the same triangle diagonal. This is a static geometry check against the engine’s own ground.

| Height used for contact | Median absolute z offset | Largest absolute z offset |
| --- | ---: | ---: |
| Smoothed bed | 31.45 cm | 60.74 cm |
| 8 m triangle spacing | 36.33 cm | 76.95 cm |
| 4 m triangle spacing | 9.38 cm | 38.48 cm |
| 2 m triangle spacing | Below resolution | Below resolution |
| Fitted bed in the example | Below resolution | Below resolution |

The smoothed bed’s absolute vertical difference from those triangles was 2.84 cm at the median and 6.05 cm at worst across 1,763 points within 30 cm of sea level on the bed. The fitted bed matched to the reported precision of 0.1 mm at all 1,763 points. Subtracting the encoded sea level before accumulating the smooth heights also moved the median baseline crossing by one bisection step, from 31.25 to 31.45 cm. Matching the source vertices and diagonal explains the 2 m result. It says nothing about animated coverage, transitions between terrain levels, other islands or the cost of a GPU lookup. Simply turning off smoothing at 8 m made both offsets worse on this beach.

The earlier foam transport also used a fixed scale. [`remains_of`](../gems/water/client/src/surf.wgsl) previously moved the beach foam texture by 14 times the vertical climb before applying its late fade. For a 20 cm climb this term gives **2.80 m**. Walking up the sampled bed in 1 cm increments along each local incoming direction gives **1.90–2.05 m**, median **1.95 m**, for that elevation gain. Foam can move at a different speed from the leading edge. This comparison illustrates why a fixed multiplier cannot supply a velocity field. It does not measure the trajectory of a bubble in the video.

## What the research changes

### A breaking wave has shape and timing

- [Fluid Flux’s wave-break notes](https://imaginaryblend.com/2023/05/25/fluid-flux-2-0-release-notes/) describe a time-varying displacement profile for coastal breaking. Its [simulation and coastline documentation](https://imaginaryblend.com/2025/01/10/fluid-flux-documentation/) describes separate coastline data and a depth-and-velocity simulation that also transports foam. [Version 3.0](https://imaginaryblend.com/2024/11/21/fluid-flux-3-0-release-notes/) highlights consistent world-space velocity across surface and effects, and cheaper shader variants outside active regions. These are three independent design decisions.
- [Malan, Guerrilla, SIGGRAPH 2022](https://advances.realtimerendering.com/s2022/SIGGRAPH2022-Advances-Water-Malan.pdf) describes how *Horizon Forbidden West* varied animation phase along a front using one animated section. The team ultimately hand-authored the curve. Their reported undersampling at the lip is directly relevant to Astra’s 50 cm grid. Allocate triangles where the surface stretches and keep sub-triangle foam detail in shading.
- [O’Dea et al., field lidar observations](https://agupubs.onlinelibrary.wiley.com/doi/full/10.1029/2021GL093664) measured evolving air cavities in plunging waves. Bottom slope, depth and wind matter. Use these to vary how strongly the lip folds. An ordinary sandy beach should frequently get a low spilling front. Reserve a hollow curl for appropriate waves. The field study is about plunging waves and does not predict a universal transition threshold.
- [Thürey et al., 2007](https://cgl.ethz.ch/Downloads/Publications/Papers/2007/Thue07b/Thue07b.pdf) used connected sheets above shallow water for overturning. A scalar height cannot describe two surfaces at one horizontal location. Their tracking becomes unreliable in chaotic water. For Astra, use the existing numbered front to place a connected section and avoid recovering its identity from noisy pixels.

### A beach alternates between incoming and returning flow

- [Deng et al., 2022](https://www.frontiersin.org/journals/marine-science/articles/10.3389/fmars.2022.956379/full) measured a fast start, deceleration, reversal and accelerating return, with timing and velocity asymmetry dependent on beach slope. The flume used smooth, impermeable slopes. Use the measured sequence as a validation target and tune friction separately for sand.
- [Meza-Valle et al., 2024](https://agupubs.onlinelibrary.wiley.com/doi/full/10.1029/2024JC021126) show how the preceding wave and separation in time change impacts, including upward acceleration during collisions. Overlapping sheets in [Astra’s model](../gems/water/shared/src/surf.rs) take the maximum thickness. The model does not exchange momentum between them. A fast opposing return flow should produce a different result from the same front reaching still water.
- [Jeschke et al., 2020](https://pub.ist.ac.at/~chafner/JeschkeWaveCages.pdf) constrain procedural water motion near terrain. Their discussion of projection and tessellation is useful here. Their full wave cages also add cost and assume a preprocessed boundary. Test the simpler matched contact surface first.

### Whitewater has more than one lifetime

- [Callaghan et al., 2024](https://agupubs.onlinelibrary.wiley.com/doi/full/10.1029/2023JC020193) separate rapid growth from more variable whitecap decay. Bubbles below the surface can keep feeding foam. Use separate signals for freshly aerated water, transported foam and sparse residue. Ocean whitecap lifetimes cannot be copied directly onto draining sand.
- [Erinin et al., 2023](https://www.cambridge.org/core/journals/journal-of-fluid-mechanics/article/plunging-breakers-part-2-droplet-generation/81DF5A0E35A738127B5F4FB7413F126C) found distinct droplet sources and timings in plunging breakers, including jet impact and later bubble bursting. [Ihmsen et al., 2012](https://citeseerx.ist.psu.edu/document?doi=72ec134f3c87c543be5f95330f73f4eb383c5511&repid=rep1&type=pdf) distinguish spray, foam and submerged bubbles by local fluid conditions. Use the separation of motion and a limited energy budget, without running particle neighbourhood searches.
- [Wretborn, Flynn and Stomakhin, 2022](https://joel.wbn.se/files/Publication-Guided_Bubbles_And_Wet_Foam/Guided_Bubbles_And_Wet_Foam.pdf) connect whitewater to the bulk fluid and model wet foam. This is a reference for appearance and coupling. The offline implementation supplies no evidence of game-frame cost.

## Implementation

### Terrain contact

The island passes the quantized level-zero terrain vertices to [`Bed::fit_shore`](../gems/water/shared/src/bed/mod.rs) for tiles whose height range intersects ±4 m. A tile covers 256 × 256 m. Its 129 × 129 heights take 33,282 bytes, encoded relative to sea level with 128 steps per metre. The water gem has no terrain dependency. Page tags 2 and 3 add a tile mask and raw heights to the two existing base encodings. Beds without fine data retain their old encoding and smooth coast.

The CPU and GPU use the same diagonal. Depth follows the triangles within 2.5 m of sea level and blends back to the smooth surface by 4 m. The client also fades this correction between 120 and 240 m from the eye. The server query is independent of the camera. The [GPU cache](../gems/water/client/src/bottom.rs) adds nine layers of 129 × 129 RGBA16Uint texels, about 1.14 MiB. One read supplies the four corners. The base depth bias falls from 7 to 1.5 cm on fitted ground. Discretization of the moving water grid and the visual detail on the film still affect animated coverage.

### Breaking and reversal

The [shared wave](../gems/water/shared/src/surf.rs) and [shader](../gems/water/client/src/surf.wgsl) evaluate a cross-section from the same wave number and bed travel time. The component of the smoothed slope towards shore controls the blend of a spilling front and a lip that moves up and forward before collapsing. On a shallow beach the front spreads forward as it loses height. The added fold requires both energetic surf and enough water underneath it. It blends in over 1.25–2.55 m of depth and 1.15–2.25 m of incident surf height. Shorter phase variations fade out at 2.5 m depth to protect boats in storm waves. The GPU fades the extra curl as grid spacing grows beyond 50 cm. There is no extra tessellation. `Surf::over` searches for the highest intersection of a fold.

In the 23.25.18 recording, during the retreats around 7–10 s and 15–18 s, moving bubbles appear over exposed sand. Previously the renderer added the excursions of all the waves to a single texture offset. At the same height on the way out and back, each wave gave the same offset. Stranded bubbles sampled that moving texture and grew brighter after the edge had passed.

Two parabolic arcs still locate the wet edge. Both durations depend on grade and wave size. The shoreward excursion is the vertical rise divided by grade, limited on near-flat ground. The [shared current](../gems/water/shared/src/surf.rs) evaluates the speed of the edge at a delay proportional to the local elevation difference below the edge. The delay vanishes at the edge and reaches at most 24% of the return duration near sea level. This is a tuning choice. Water high on the slope can already drain while water lower down is still moving inland. The incoming sheet follows the wave direction. The return follows increasing bed depth, with a fallback to the reverse wave direction on flat ground.

Both implementations add the horizontal discharge of overlapping sheets, weighting each velocity by its thickness. The GPU interpolates discharge and thickness separately before dividing, so a dry vertex cannot pull the pattern sideways. The denominator has a 4 mm floor. This fits in the unused eight bytes of each 96-byte water point. Two overlapping texture samples carry the foam in the local current, and a separate pattern fixed to the sand fades over 1.2 s after departure. Seeking requires no stored history. This approximation does not solve conservation of mass and momentum across the beach.

### Whitewater and spray

Compression makes new foam at the collapsing face. Two moving bubble patterns turn over independently of the run-up. Draining water breaks into streaks and leaves transient bubbles and a longer, dark reflection with changing roughness. The previous wave’s return speed at arrival boosts aeration and spray.

The 23.06.09 recording shows a thin folded edge around 1.6–2.6 s and 11.9–12.9 s. Around 13.95–14.45 s the old sheets and mist appear as a separate upward burst. The 23.07.32 recording shows the broad white front from above around 9.4–10.9 s.

[Impact selection](../gems/water/client/src/points.wgsl) uses incoming speed, opposing wash and local film thickness. Most white water remains on the surface, spreading over the wet edge according to its time of arrival. The [spray shader](../gems/water/client/src/spray.wgsl) emits only small, short-lived drops. There are 48 candidates per active site, released over 0.38 s from the moving wash. Rise and return are measured above the local beach tangent. The maximum launch speed normal to this reference slope is about 1.92 m/s, giving less than 19 cm of extra rise above the trajectory along the slope. The shader adds no mist or upright sheets. `WaterLook::spray` controls both the contact froth and airborne drops within 30 m.

### Checking the folded face

Run the geometry benchmark below. It samples the shared surf alone over the first 35 s at 50 ms intervals. Twelve profiles 4 m apart start at x = 0 m. Samples along z start at 1396 m with a 0.5 m spacing. For depths of 0.12–1.8 m, project a 0.5 m edge towards shore. Count the edges whose height drops by more than 2.5 cm. A negative horizontal span after displacement indicates a fold. The count concerns sampled edges, so no inference about the number of individual waves is possible.

| Wind | Before, folded edges | After, folded edges | Before, steepest face | After, steepest face |
| --- | ---: | ---: | ---: | ---: |
| 7 m/s | 187 | 0 | 105.77° | 24.33° |
| 12 m/s | 450 | 0 | 107.00° | 47.35° |
| 16 m/s | 452 | 0 | 106.17° | 47.70° |
| 22 m/s | 452 | 0 | 106.17° | 47.70° |

The 7 m/s run contained 37,101 qualifying edges before and 42,589 after. The minimum projected span rose from −0.130 to 0.437 m. This check excludes the separate open-ocean displacement, ripples and lighting. Strong, deeper waves can still overturn.

## When a live solver earns its cost

| Approach | Where it helps | Decision |
| --- | --- | --- |
| Analytic ocean, numbered fronts and local currents | Large persistent coasts, repeatable queries and rapid camera moves | Default for servers, boats and distance. Waves do not act on each other. |
| Local two-dimensional shallow water plus an explicit lip | A player diverts water, waves meet an obstacle, or a changing channel redirects backwash | Built, around the camera. In motion, the default failed on run-up, collision and backwash. |
| Volumetric FLIP or SPH | Reference shots, complex three-dimensional impact and breakup | Useful offline for reference. No evidence here supports a coast-wide live solve within Astra’s target. |
| More spray with the existing front | Stronger white accents | Leaves the measured contact error, broad front and return flow unchanged. |

For a live experiment, take a 32 m square at 12.5 cm spacing. That gives 256 × 256 cells. Two RGBA16F buffers for depth, two momentum components and foam use 1 MiB together. Terrain, fluxes, wetness and boundary storage are extra. Start with an f32 reference to check conservation near dry cells before lowering precision. Drive the offshore boundary with the analytic swell, absorb outgoing waves, and keep the patch fixed in world space. Blend out the analytic contribution already represented by the solver to avoid doubling the incoming wave.

Use a finite-volume scheme with a stable wet/dry boundary. [Audusse et al.](https://perso.math.u-pem.fr/bouchut.francois/publications/hydroproj.pdf) explain hydrostatic reconstruction and the conditions for preserving still water and nonnegative depth. [Chentanez and Müller](https://matthias-research.github.io/pages/publications/hfFluid.pdf) show the additional boundary and exchange work in a real-time hybrid solver. For an illustrative unsplit step with a Courant factor of 0.45 and maximum directional signal speeds of 5 and 3 m/s, `dt ≤ 0.45 × 0.125 / (5 + 3)` gives 7.03 ms, or three substeps at 60 Hz. The actual bound depends on flux, scheme and wave speed. This is a sizing example, not a timing. Test lake at rest, wetting and drying, mass balance including boundary flux, reflected energy, teleport recovery and frame stalls. Any gameplay-changing local flow needs an authoritative shared solution before it can affect boats or players.

## The simulation around the camera

[`wash.wgsl`](../gems/water/client/src/wash.wgsl) keeps a depth and two velocities for each of 512 × 512 cells of 25 cm, and for as many cells of 1 m in a wider square around them. A step is the staggered scheme of Stelling and Duinmeijer, [“A staggered conservative scheme for every Froude number in rapidly varied shallow water flows”](https://doi.org/10.1002/fld.537) (2003), at most 1/58 s long for the small cells. The analytic waves come into the wide square at its border, over 40 m, and in water deeper than 1.5 m plus 1.2 times the height of the surf. The small square gets its water, foam and wet sand from the wide one, so it can move with the camera and nobody sees where it ends. Foam and bubbles go with the water. Sand swallows a little of it.

| Test on the GPU | Result |
| --- | --- |
| `still_water_stays_still` | Level within 2 cm in the middle of an uneven beach after 20 s without waves |
| `waves_run_up_and_drain` | At 16 m/s of wind waves run up to 1.63 m, at 3.8 m/s, and back at 2.0 m/s. 35 s after the last wave less than 2 cm are left on the sand |
| `boats_fit_into_the_water` | Around boats under 1 cm (median) and 5 cm (95 %) from the formula. Elsewhere in the surf 21 cm and 99 cm |
| `flowing_surf_does_not_flicker` | Over three moments, the worst tile changes by 24 % more than the limit of 12 of 255. With the small square alone it was 62 % |
| `surf_keeps_the_level_of_the_sea` | Offshore the waves of the formula leave the mean level where it is, within 5 % of their height. Before 2026-12-24 they lowered it by 30 to 60 cm, and the simulation carried that to the beach |

Costs are in [the architecture document](architecture.md), measured with the [`film`](../gems/water/client/examples/film.rs) example, which also draws moments that follow each other on one sheet.

Limits:

- A depth per cell cannot fold over. The lip of a plunging wave is only a lean of the drawn points.
- Players on two machines see the same waves come in, but not the same foam and run-up.
- Things in the water do not push it. Boats have their wakes, and the simulation follows the formula around them.
- A swimmer or a crate counts as a boat. Only the closest 8 do.

## Performance before and after

The tables below are from before the simulation.

Run from the repository root.

```sh
cargo bench --offline -p ae-gem-water-client --bench shore -- geometry
cargo bench --offline -p ae-gem-water-client --bench shore
```

Apple M4, integrated GPU, Metal, optimized Cargo bench profile, 2560 × 1440. The first two tables use three runs per build. The first table records the earlier renderer. Each view uses 12 warm-up frames and 150 matched pairs at 1/60 s intervals starting at sea time 96.25 s. The island, afternoon light and cumulus clouds are fixed. Pair order alternates. Each cell below is the median of the corresponding statistic across runs. P99 uses the nearest rank within a run. GPU time spans the first to last measured timestamps. Overlapping passes are not summed. The paired change is the distribution of on minus off for matching instants, so its percentiles can differ from subtracting table columns.

| Eye height, wind | Spray off median / p99, ms | Spray on median / p99, ms | Paired change median / p99, ms |
| --- | ---: | ---: | ---: |
| 1.35 m, 7 m/s | 9.404 / 9.718 | 9.559 / 10.047 | 0.128 / 0.608 |
| 1.35 m, 12 m/s | 9.623 / 10.015 | 10.062 / 11.216 | 0.421 / 1.544 |
| 8 m, 7 m/s | 9.101 / 9.336 | 9.200 / 9.486 | 0.078 / 0.350 |
| 8 m, 12 m/s | 9.925 / 10.142 | 10.092 / 10.548 | 0.180 / 0.600 |

This isolates the spray switch over one breaking event. It does not time CPU work, presentation, a complete wave cycle or the 200 objects with wakes in [Astra’s open-water target](../PROJECT.md). The target remains 60 fps at 1440p on M1 Pro, CPU ≤ 6 ms and GPU ≤ 12 ms at p99. The M4 figures give no guaranteed headroom on M1 Pro. In the original measurements the low view had the longest tail in strong wind.

### Intermediate build with the fitted shore and upright spray sheets

These measurements predate the fix for folded faces and upward bursts. They cover the same four views with the fitted bed, moving foam and three spray fans per active site. Each row again uses three runs on the Apple M4 with Metal at 2560 × 1440.

| Eye height, wind | Spray off median / p99, ms | Spray on median / p99, ms | Paired change median / p99, ms |
| --- | ---: | ---: | ---: |
| 1.35 m, 7 m/s | 9.618 / 10.456 | 9.726 / 10.579 | 0.057 / 0.615 |
| 1.35 m, 12 m/s | 9.963 / 10.640 | 10.248 / 11.335 | 0.233 / 1.142 |
| 8 m, 7 m/s | 9.353 / 9.955 | 9.353 / 9.943 | 0.036 / 0.471 |
| 8 m, 12 m/s | 10.202 / 10.647 | 10.336 / 11.220 | 0.108 / 0.563 |

With spray on, median total GPU time increased by 0.15–0.24 ms across the four views. At eye height the median paired spray cost fell from 0.128 to 0.057 ms at 7 m/s and from 0.421 to 0.233 ms at 12 m/s. That intermediate build cost more overall. The largest median of the three p99 measurements was 11.335 ms. This comparison includes changes to the wave timing and therefore to the amount of spray visible in the sampled interval.

### Rounded front, surface impact and low droplets

One release run before the local return current change, on Apple M4, Metal, 2560 × 1440, with the same four views and 150 pairs per view. The switch now controls contact foam as well as individual drops. Use these times as a check on frame cost. A single run does not establish a speedup over either earlier version.

| Eye height, wind | Impact off median / p99, ms | Impact on median / p99, ms |
| --- | ---: | ---: |
| 1.35 m, 7 m/s | 9.740 / 10.268 | 9.762 / 10.453 |
| 1.35 m, 12 m/s | 9.982 / 10.456 | 10.012 / 10.558 |
| 8 m, 7 m/s | 9.377 / 9.860 | 9.405 / 9.862 |
| 8 m, 12 m/s | 10.478 / 12.129 | 10.502 / 11.726 |

### Local return current and stationary bubbles

Three runs on the same Apple M4, Metal, 2560 × 1440. The table gives the median of the three run medians and the median of the three p99 values per view. The current and the foam left on the sand are active in both columns. The switch affects impact foam and drops. All figures cover the whole GPU frame.

| Eye height, wind | Impact off median / p99, ms | Impact on median / p99, ms |
| --- | ---: | ---: |
| 1.35 m, 7 m/s | 10.348 / 14.290 | 10.349 / 12.921 |
| 1.35 m, 12 m/s | 10.773 / 13.007 | 10.787 / 15.827 |
| 8 m, 7 m/s | 10.123 / 11.680 | 10.138 / 11.743 |
| 8 m, 12 m/s | 11.087 / 12.698 | 11.139 / 12.658 |

Three of the four views exceed the 12 ms p99 target with impact on. Tail times varied across runs. The 8 m, 7 m/s view with impact on gave p99 values of 10.839, 28.722 and 11.743 ms. The second run also showed spikes with impact off. Comparing this table with a previous build measured separately cannot isolate the cost of the return current. The benchmark samples the arriving wave. To inspect the full retreat, hold the island camera at (0, 1.35, 1406.8) m, yaw 288°, pitch −20°, with 7 m/s wind and a 17:00 sky, and watch the first 25 seconds of sea time.

## Verification and limits

The shared tests cover both triangle halves, sector boundaries, tides, missing data, file round trips, damaged tiles, wave wrap, folded crests, boat motion, the integral of the edge speed, staggered flow reversal and drainage across an oblique beach. The Metal tests compare the shared profiles with WGSL over multiple slopes and exercise the waterline from several angles, including a fitted shore. Picture tests check foam turnover, impact timing, tile replacement and identical contact images at the same sea time with 30, 60 and 120 Hz deltas and spray disabled.

The benchmark covers a single breaking event. Other coastlines, terrain transitions, a changing river channel, other GPU backends and the M1 Pro target require separate measurements. New geometry for sub-grid folds has not been tested.
