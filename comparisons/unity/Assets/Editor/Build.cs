// Creates the settings and the scene, and builds the player. See README.md.
using System;
using UnityEditor;
using UnityEditor.Build;
using UnityEditor.SceneManagement;
using UnityEngine;
using UnityEngine.Rendering;
using UnityEngine.Rendering.Universal;

public static class Build
{
    public static void Setup()
    {
        var renderer = ScriptableObject.CreateInstance<UniversalRendererData>();
        AssetDatabase.CreateAsset(renderer, "Assets/Renderer.asset");
        // The resident drawer and Entities Graphics need it.
        renderer.renderingMode = RenderingMode.ForwardPlus;
        renderer.depthPrimingMode = DepthPrimingMode.Disabled;
        var pipeline = UniversalRenderPipelineAsset.Create(renderer);
        pipeline.supportsHDR = false;
        pipeline.msaaSampleCount = 1;
        pipeline.shadowDistance = 0;
        pipeline.supportsCameraDepthTexture = false;
        pipeline.supportsCameraOpaqueTexture = false;
        pipeline.useSRPBatcher = true;
        pipeline.gpuResidentDrawerMode = GPUResidentDrawerMode.InstancedDrawing;
        AssetDatabase.CreateAsset(pipeline, "Assets/Pipeline.asset");
        GraphicsSettings.defaultRenderPipeline = pipeline;
        for (var i = 0; i < QualitySettings.names.Length; i++)
        {
            QualitySettings.SetQualityLevel(i);
            QualitySettings.renderPipeline = pipeline;
        }
        EditorGraphicsSettings.batchRendererGroupShaderStrippingMode =
            BatchRendererGroupStrippingMode.KeepAll;

        PlayerSettings.colorSpace = ColorSpace.Linear;
        PlayerSettings.enableFrameTimingStats = true;
        PlayerSettings.SplashScreen.show = false;
        PlayerSettings.fullScreenMode = FullScreenMode.Windowed;
        PlayerSettings.defaultScreenWidth = 320;
        PlayerSettings.defaultScreenHeight = 180;
        PlayerSettings.runInBackground = true;
        PlayerSettings.SetGraphicsAPIs(BuildTarget.StandaloneOSX, new[] { GraphicsDeviceType.Metal });

        var material = new Material(Shader.Find("Universal Render Pipeline/Lit"));
        material.enableInstancing = true;
        material.SetFloat("_Smoothness", 0.1f);
        material.SetFloat("_EnvironmentReflections", 0);
        material.EnableKeyword("_ENVIRONMENTREFLECTIONS_OFF");
        material.SetFloat("_ReceiveShadows", 0);
        material.EnableKeyword("_RECEIVE_SHADOWS_OFF");
        AssetDatabase.CreateAsset(material, "Assets/Box.mat");

        var scene = EditorSceneManager.NewScene(NewSceneSetup.EmptyScene);
        new GameObject("Bench").AddComponent<Bench>().material = material;
        EditorSceneManager.SaveScene(scene, "Assets/Bench.unity");
        AssetDatabase.SaveAssets();
    }

    public static void Player()
    {
        var report = BuildPipeline.BuildPlayer(new BuildPlayerOptions
        {
            scenes = new[] { "Assets/Bench.unity" },
            locationPathName = "Build/Bench.app",
            target = BuildTarget.StandaloneOSX,
        });
        if (report.summary.result != UnityEditor.Build.Reporting.BuildResult.Succeeded)
            throw new Exception("the build failed");
    }
}
