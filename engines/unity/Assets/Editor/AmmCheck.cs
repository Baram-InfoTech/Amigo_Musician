using System;
using System.IO;
using Amigo.Audio;
using Amigo.Audio.Samples;
using UnityEngine;

public static class AmmCheck
{
    // Batch entry point used to test the browser mixer and StreamingAssets URL.
    public static void BuildWeb()
    {
        string path = Environment.GetEnvironmentVariable("AMM_WEB_OUTPUT");
        if (string.IsNullOrEmpty(path)) throw new ArgumentException("Set AMM_WEB_OUTPUT to the export directory");
        var compression = UnityEditor.PlayerSettings.WebGL.compressionFormat;
        try {
            UnityEditor.PlayerSettings.WebGL.compressionFormat = UnityEditor.WebGLCompressionFormat.Disabled;
            var report = UnityEditor.BuildPipeline.BuildPlayer(
                new[] { "Assets/Scenes/Demo.unity" }, path, UnityEditor.BuildTarget.WebGL, UnityEditor.BuildOptions.None);
            if (report.summary.result != UnityEditor.Build.Reporting.BuildResult.Succeeded)
                throw new Exception("AMM Web build failed");
        } finally { UnityEditor.PlayerSettings.WebGL.compressionFormat = compression; }
    }

    public static void Run()
    {
        var scene = UnityEditor.SceneManagement.EditorSceneManager.OpenScene("Assets/Scenes/Demo.unity");
        if (scene.GetRootGameObjects().Length == 0 || UnityEngine.Object.FindFirstObjectByType<Demo>() == null)
            throw new Exception("Missing demo scene controller");
        var go = new GameObject("AMM check");
        try {
            var player = go.AddComponent<AmmPlayer>();
            if (!player.Load(File.ReadAllBytes(Path.Combine(Application.streamingAssetsPath, "first-light.amm")))) throw new Exception("AMM load failed");
            player.Play();
            // Drive the same PCMReaderCallback used by the streaming AudioClip in headless mode.
            var callback = (AudioClip.PCMReaderCallback)Delegate.CreateDelegate(typeof(AudioClip.PCMReaderCallback), player, "Render");
            float[] stereo = new float[2048];
            callback(stereo);
            if (!Array.Exists(stereo, x => Mathf.Abs(x) > 0.001f)) throw new Exception("Silent PCM callback");
            player.Pause();
            player.Seek(2);
            if (player.IsPlaying || player.Beat != 2 || player.EndBeat <= 2) throw new Exception("AMM controls failed");
            player.Stop();
            if (player.Beat != 0) throw new Exception("AMM stop failed");
            Debug.Log("AMM sample verified");
        } finally { UnityEngine.Object.DestroyImmediate(go); }
    }
}
