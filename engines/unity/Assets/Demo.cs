using System.Collections;
using System.IO;
using UnityEngine.Networking;
using UnityEngine;

namespace Amigo.Audio.Samples
{
    public sealed class Demo : MonoBehaviour
    {
        AmmPlayer player;
        bool loaded;
        float volume = 100;
        string status = "Loading First Light…";
        IEnumerator Start()
        {
            gameObject.AddComponent<Camera>().clearFlags = CameraClearFlags.SolidColor;
            player = gameObject.AddComponent<AmmPlayer>();
            var song = Resources.Load<TextAsset>("AmigoAudio/FirstLight");
            if (song != null) {
                loaded = player.Load(song.bytes);
            } else {
                yield return LoadStreamingSong();
            }
            status = "Could not open first-light.amm";
            if (loaded) player.Play();
        }
        IEnumerator LoadStreamingSong()
        {
            var file = Path.Combine(Application.streamingAssetsPath, "first-light.amm");
            if (Application.platform == RuntimePlatform.WebGLPlayer || Application.platform == RuntimePlatform.Android || file.Contains("://")) {
                using (var request = UnityWebRequest.Get(file)) {
                    yield return request.SendWebRequest();
                    loaded = request.result == UnityWebRequest.Result.Success && player.Load(request.downloadHandler.data);
                    if (!loaded) Debug.LogWarning($"AMM load failed for {file} (HTTP {request.responseCode}, {request.error})");
                }
            } else {
                loaded = File.Exists(file) && player.Load(File.ReadAllBytes(file));
            }
        }
        void OnGUI()
        {
            GUILayout.BeginArea(new Rect(24,24,360,220));
            if (loaded) {
                GUILayout.Label($"First Light   ·   Beat {player.Beat:F2} / {player.EndBeat:F2}");
                GUILayout.BeginHorizontal();
                if (GUILayout.Button("Play")) player.Play();
                if (GUILayout.Button("Pause")) player.Pause();
                if (GUILayout.Button("Stop")) player.Stop();
                if (GUILayout.Button("Beat 2")) player.Seek(2);
                GUILayout.EndHorizontal();
                GUILayout.Label("Volume");
                float next = GUILayout.HorizontalSlider(volume,0,200);
                if (next != volume) { volume = next; player.SetVolume(Mathf.RoundToInt(next)); }
            } else GUILayout.Label(status);
            GUILayout.EndArea();
        }
    }
}
