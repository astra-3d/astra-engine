# Unity comparison

**Draft: Unity has not compiled this yet, and there are no results.** It waits for a Unity licence on the development machine.

It draws the scene of `crates/ae-render/benches/scene.rs` with Unity 6000.6.3f1 in three ways: GameObjects, GameObjects with the GPU Resident Drawer, and Entities Graphics. Shadows, HDR and anti-aliasing are off, as they do not exist in our scene.

1. Copy this folder outside the repository, because Unity writes large files next to it.
2. Run Unity with `-batchmode -quit -projectPath <copy> -executeMethod Build.Setup`, and again with `Build.Player`.
3. Run `Build/Bench.app/Contents/MacOS/<name> -mode objects|resident|entities -count 100000 -moving 0|1 -out result.txt -picture picture.png`.

Compare the pictures first, then the time of the whole frame. Unity prepares a frame while the GPU draws the one before; our benchmark waits for each frame.
