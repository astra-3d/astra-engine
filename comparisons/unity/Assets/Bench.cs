// The scene of crates/ae-render/benches/scene.rs, drawn by Unity in one of three ways.
using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using Unity.Burst;
using Unity.Collections;
using Unity.Entities;
using Unity.Entities.Graphics;
using Unity.Mathematics;
using Unity.Rendering;
using Unity.Transforms;
using UnityEngine;
using UnityEngine.Rendering;
using UnityEngine.Rendering.Universal;
using Stopwatch = System.Diagnostics.Stopwatch;

public struct Moving : IComponentData { }

public struct Height : IComponentData { public float Value; }

[BurstCompile]
public partial struct MoveJob : IJobEntity
{
    public float Y;
    void Execute(ref LocalTransform transform, in Moving _) => transform.Position.y = Y;
}

[BurstCompile]
public partial struct MoveSystem : ISystem
{
    public void OnCreate(ref SystemState state) => state.RequireForUpdate<Height>();

    [BurstCompile]
    public void OnUpdate(ref SystemState state) =>
        new MoveJob { Y = SystemAPI.GetSingleton<Height>().Value }.ScheduleParallel();
}

public class Bench : MonoBehaviour
{
    public Material material;

    const int Warmup = 200;
    const double Seconds = 3;

    readonly List<Transform> moving = new();
    readonly List<double> frame = new(), main = new(), render = new(), gpu = new();
    readonly FrameTiming[] timing = new FrameTiming[1];
    readonly Stopwatch watch = new();
    string mode, picture;
    int count, frames;
    bool moves;
    double measured;
    RenderTexture target;
    Entity height;

    static string Arg(string name, string otherwise)
    {
        var args = Environment.GetCommandLineArgs();
        var i = Array.IndexOf(args, name);
        return i >= 0 ? args[i + 1] : otherwise;
    }

    void Start()
    {
        mode = Arg("-mode", "objects");
        count = int.Parse(Arg("-count", "100000"));
        moves = Arg("-moving", "0") == "1";
        picture = Arg("-picture", null);
        QualitySettings.vSyncCount = 0;
        Application.targetFrameRate = -1;
        var pipeline = (UniversalRenderPipelineAsset)GraphicsSettings.currentRenderPipeline;
        pipeline.gpuResidentDrawerMode = mode == "resident"
            ? GPUResidentDrawerMode.InstancedDrawing
            : GPUResidentDrawerMode.Disabled;

        target = new RenderTexture(2560, 1440, 32, RenderTextureFormat.ARGB32, RenderTextureReadWrite.sRGB);
        var side = (int)math.sqrt((double)count);
        var far = side * 5f;
        var eye = new GameObject("Camera").AddComponent<Camera>();
        eye.fieldOfView = 45;
        eye.nearClipPlane = 0.1f;
        eye.farClipPlane = 10000;
        eye.clearFlags = CameraClearFlags.SolidColor;
        eye.backgroundColor = Color.black;
        eye.targetTexture = target;
        eye.transform.position = new Vector3(0, 80, 0);
        eye.transform.LookAt(new Vector3(far, 0, far * 0.8f));
        var sun = new GameObject("Sun").AddComponent<Light>();
        sun.type = LightType.Directional;
        sun.shadows = LightShadows.None;
        sun.transform.rotation = Quaternion.LookRotation(-new Vector3(0.4f, 1, 0.3f));
        RenderSettings.ambientMode = AmbientMode.Flat;
        RenderSettings.ambientLight = new Color(0.35f, 0.40f, 0.46f);

        var meshes = new[] { Box(new Vector3(1.5f, 5, 1.5f)), Box(Vector3.one * 2) };
        if (mode == "entities") Entities(meshes, side);
        else Objects(meshes, side);
    }

    static Mesh Box(Vector3 size)
    {
        var cube = GameObject.CreatePrimitive(PrimitiveType.Cube);
        var mesh = Instantiate(cube.GetComponent<MeshFilter>().sharedMesh);
        Destroy(cube);
        mesh.vertices = mesh.vertices.Select(v => Vector3.Scale(v, size)).ToArray();
        mesh.RecalculateBounds();
        mesh.UploadMeshData(false);
        return mesh;
    }

    static Vector3 Place(int i, int side) => new Vector3(i % side, 0, i / side) * 5;

    void Objects(Mesh[] meshes, int side)
    {
        for (var i = 0; i < count; i++)
        {
            var box = new GameObject();
            box.AddComponent<MeshFilter>().sharedMesh = meshes[i % 2];
            var renderer = box.AddComponent<MeshRenderer>();
            renderer.sharedMaterial = material;
            renderer.shadowCastingMode = ShadowCastingMode.Off;
            renderer.receiveShadows = false;
            renderer.lightProbeUsage = LightProbeUsage.Off;
            renderer.reflectionProbeUsage = ReflectionProbeUsage.Off;
            renderer.motionVectorGenerationMode = MotionVectorGenerationMode.Camera;
            box.transform.position = Place(i, side);
            if (moves && i % 40 == 0) moving.Add(box.transform);
        }
    }

    void Entities(Mesh[] meshes, int side)
    {
        var entities = World.DefaultGameObjectInjectionWorld.EntityManager;
        var look = new RenderMeshDescription(ShadowCastingMode.Off, receiveShadows: false);
        var array = new RenderMeshArray(new[] { material }, meshes);
        var kinds = new Entity[2];
        for (var k = 0; k < 2; k++)
        {
            kinds[k] = entities.CreateEntity(typeof(LocalTransform));
            RenderMeshUtility.AddComponents(kinds[k], entities, look, array,
                MaterialMeshInfo.FromRenderMeshArrayIndices(0, k));
        }
        for (var i = 0; i < count; i++)
        {
            var box = entities.Instantiate(kinds[i % 2]);
            entities.SetComponentData(box, LocalTransform.FromPosition(Place(i, side)));
            if (moves && i % 40 == 0) entities.AddComponent<Moving>(box);
        }
        entities.DestroyEntity(kinds[0]);
        entities.DestroyEntity(kinds[1]);
        if (moves) height = entities.CreateEntity(typeof(Height));
    }

    void Update()
    {
        var elapsed = watch.Elapsed.TotalMilliseconds;
        watch.Restart();
        frames++;
        if (moves)
        {
            var y = frames % 60 * 0.05f;
            if (mode == "entities")
                World.DefaultGameObjectInjectionWorld.EntityManager
                    .SetComponentData(height, new Height { Value = y });
            foreach (var box in moving)
            {
                var place = box.localPosition;
                place.y = y;
                box.localPosition = place;
            }
        }
        FrameTimingManager.CaptureFrameTimings();
        if (frames <= Warmup) return;
        frame.Add(elapsed);
        measured += elapsed / 1000;
        if (FrameTimingManager.GetLatestTimings(1, timing) == 1)
        {
            main.Add(timing[0].cpuMainThreadFrameTime);
            render.Add(timing[0].cpuRenderThreadFrameTime);
            if (timing[0].gpuFrameTime > 0) gpu.Add(timing[0].gpuFrameTime);
        }
        if (measured > Seconds) End();
    }

    void End()
    {
        static string Median(List<double> times)
        {
            if (times.Count == 0) return "-";
            times.Sort();
            return times[times.Count / 2].ToString("0.00");
        }
        // Read back, to see that Unity draws the same thing.
        RenderTexture.active = target;
        var image = new Texture2D(target.width, target.height, TextureFormat.RGBA32, false);
        image.ReadPixels(new Rect(0, 0, target.width, target.height), 0, 0);
        var pixels = image.GetPixels32();
        var covered = 100.0 * pixels.Count(p => p.r + p.g + p.b > 0) / pixels.Length;
        if (picture != null) File.WriteAllBytes(picture, image.EncodeToPNG());
        var resident = GPUResidentDrawer.IsInstanceOcclusionCullingEnabled() ? " occlusion" : "";
        File.AppendAllText(Arg("-out", "result.txt"),
            $"{mode,-9} {count,7} {(moves ? count / 40 : 0),6} {Median(frame),8} {Median(main),8} " +
            $"{Median(render),8} {Median(gpu),8} {covered,8:0.00}% {frame.Count,6} " +
            $"{SystemInfo.graphicsDeviceType}{resident}\n");
        enabled = false;
        Application.Quit();
    }
}
