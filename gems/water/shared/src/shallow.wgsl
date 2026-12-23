// How the bottom and the size of a water change its waves. `shallow.rs` has the same two
// functions word for word, and a test compares them.

// The part of a wave's height that is left. `number` is 2 pi divided by its length, `calm` the
// depth of `Shallow`, and `reach` the longest wave divided by 2 pi. It is exactly 1 for waves
// that do not feel the bottom.
fn held(number: f32, calm: f32, reach: f32) -> f32 {
    let feel = min(max(number * calm * 0.6666667, 0.0), 1.0);
    let room = min(max(number * reach - 1.0, 0.0), 1.0);
    return feel * feel * (3.0 - 2.0 * feel) * room;
}

// How much more of it is left for each metre that the water gets deeper.
fn held_more(number: f32, calm: f32, reach: f32) -> f32 {
    let feel = min(max(number * calm * 0.6666667, 0.0), 1.0);
    let room = min(max(number * reach - 1.0, 0.0), 1.0);
    return 4.0 * feel * (1.0 - feel) * number * room;
}
