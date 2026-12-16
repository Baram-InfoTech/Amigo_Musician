// Unity 6의 별도 URP 테스트 프로젝트 Assets/Editor에만 복사한다. 상품에는 포함하지 않는다.
using System;
using Amigo.Audio.Samples;
using UnityEditor;
using UnityEditor.SceneManagement;
using UnityEngine;
using UnityEngine.Rendering;
using UnityEngine.Rendering.Universal;

namespace Amigo.Audio.Tests
{
    public static class UnityPackageCheck
    {
        public static void Run()
        {
            var pipeline = UniversalRenderPipelineAsset.Create(ScriptableObject.CreateInstance<UniversalRendererData>());
            GraphicsSettings.defaultRenderPipeline = pipeline;
            EditorSceneManager.OpenScene("Assets/AmigoAudio/Samples/DiscoShark.unity");
            var scene = UnityEngine.Object.FindAnyObjectByType<DiscoShark>();
            if (!scene) throw new Exception("Disco Shark scene is missing");
            var fields = new SerializedObject(scene);
            byte[] Read(string name) => ((TextAsset)fields.FindProperty(name).objectReferenceValue).bytes;
            var player = scene.gameObject.AddComponent<AmmPlayer>();
            if (Read("analysis").Length < 44*48*128 || !player.AddBank(Read("bank")) ||
                player.InstrumentCount != 9 || !player.Load(Read("score")))
                throw new Exception("Demo references or native library failed");
            // 배치 모드에는 오디오 장치가 없을 수 있어 실제 PCM 콜백을 직접 호출한다.
            var render = (AudioClip.PCMReaderCallback)Delegate.CreateDelegate(
                typeof(AudioClip.PCMReaderCallback), player, "Render");
            player.Play();
            var frames = new float[4800];
            float peak = 0;
            for (int block = 0; player.IsPlaying && block < 4096; ++block)
            {
                render(frames);
                foreach (float x in frames)
                {
                    if (!float.IsFinite(x)) throw new Exception("Invalid PCM");
                    peak = Mathf.Max(peak, Mathf.Abs(x));
                }
            }
            if (peak < 0.001f || player.IsPlaying) throw new Exception("Silent or unending demo");
            Debug.Log($"Disco Shark peak {20 * Mathf.Log10(peak):F2} dBFS");
            player.Seek(0);
            player.Play();
            player.Pause();
            player.Seek(4);
            if (player.IsPlaying || player.Beat != 4 || player.EndBeat != 176)
                throw new Exception("Playback control failed");
            player.Stop();
            player.Seek(17);
            var cue = player.GetCurrentLyrics();
            if (cue?.Text != "Little fin, tap a star\n아기 상어, 별을 톡" || cue.Lines.Length != 2 ||
                cue.Lines[0].Sung != "Littl" || cue.Lines[1].Sung != "아기 ")
                throw new Exception("Bilingual karaoke cue missing");
            var png = Read("lyrics")[6240..];
            var texture = new Texture2D(2,2);
            if (!texture.LoadImage(png) || texture.width != 960 || texture.height != 3744)
                throw new Exception("Caption texture failed");
            UnityEngine.Object.DestroyImmediate(texture);
            Debug.Log("Disco Shark verified: nine instruments, PCM, pause, seek, bilingual karaoke");
        }
    }
}
