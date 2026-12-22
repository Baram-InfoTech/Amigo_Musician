using System;
using System.Runtime.InteropServices;
using UnityEngine;

namespace Amigo.Audio
{
    [RequireComponent(typeof(AudioSource))]
    public sealed class AmmPlayer : MonoBehaviour
    {
#if (UNITY_IOS || UNITY_TVOS || UNITY_VISIONOS || UNITY_WEBGL) && !UNITY_EDITOR
        const string Library = "__Internal";
#else
        const string Library = "amm_runtime";
#endif
#if UNITY_WEBGL && !UNITY_EDITOR
        [DllImport("__Internal")] static extern int AmmWebSampleRate();
        [DllImport("__Internal")] static extern int AmmWebAttach(IntPtr player);
        [DllImport("__Internal")] static extern void AmmWebDetach(int node);
        int webNode;
#endif
        [DllImport(Library, CallingConvention=CallingConvention.Cdecl)] static extern void amm_free(IntPtr player);
        [DllImport(Library, CallingConvention=CallingConvention.Cdecl)] static extern void amm_play(IntPtr player);
        [DllImport(Library, CallingConvention=CallingConvention.Cdecl)] static extern void amm_pause(IntPtr player);
        [DllImport(Library, CallingConvention=CallingConvention.Cdecl)] static extern void amm_stop(IntPtr player);
        [DllImport(Library, CallingConvention=CallingConvention.Cdecl)] static extern void amm_seek(IntPtr player, double beat);
        [DllImport(Library, CallingConvention=CallingConvention.Cdecl)] static extern void amm_volume(IntPtr player, byte percent);
        [DllImport(Library, CallingConvention=CallingConvention.Cdecl)] static extern double amm_position(IntPtr player);
        [DllImport(Library, CallingConvention=CallingConvention.Cdecl)] static extern double amm_end(IntPtr player);
        [DllImport(Library, CallingConvention=CallingConvention.Cdecl)] static extern int amm_playing(IntPtr player);
        [DllImport(Library, CallingConvention=CallingConvention.Cdecl)] static extern double amm_song_seconds(IntPtr player);
        [DllImport(Library, CallingConvention=CallingConvention.Cdecl)] static extern int amm_song_info(IntPtr player, out NativeInfo info);
        [DllImport(Library, CallingConvention=CallingConvention.Cdecl)] static extern int amm_lyrics_at(IntPtr player, double seconds, out NativeCue cue);
        [DllImport(Library, CallingConvention=CallingConvention.Cdecl)] static extern int amm_lyric_line_at(IntPtr player, double seconds, UIntPtr row, out NativeLine line);
        [DllImport(Library, CallingConvention=CallingConvention.Cdecl)] static extern void amm_render(IntPtr player, [Out] float[] stereo, UIntPtr frames);

        [DllImport(Library, CallingConvention=CallingConvention.Cdecl)] static extern IntPtr amm_library_new();
        [DllImport(Library, CallingConvention=CallingConvention.Cdecl)] static extern void amm_library_free(IntPtr lib);
        [DllImport(Library, CallingConvention=CallingConvention.Cdecl)] static extern int amm_library_add(IntPtr lib, byte[] data, UIntPtr size);
        [DllImport(Library, CallingConvention=CallingConvention.Cdecl)] static extern UIntPtr amm_library_count(IntPtr lib);
        [DllImport(Library, CallingConvention=CallingConvention.Cdecl)] static extern IntPtr amm_library_name(IntPtr lib, UIntPtr index);
        [DllImport(Library, CallingConvention=CallingConvention.Cdecl)] static extern IntPtr amm_library_hash(IntPtr lib, UIntPtr index);
        [DllImport(Library, CallingConvention=CallingConvention.Cdecl)] static extern int amm_library_assign(IntPtr lib, UIntPtr channel, int index);
        [DllImport(Library, CallingConvention=CallingConvention.Cdecl)] static extern IntPtr amm_library_open(IntPtr lib, byte[] data, UIntPtr size, uint rate);
        IntPtr library;
        IntPtr BankLibrary => library != IntPtr.Zero ? library : (library = amm_library_new());
        public bool AddBank(byte[] ami) => ami != null && amm_library_add(BankLibrary, ami, (UIntPtr)(uint)ami.Length) != 0;
        public int InstrumentCount => (int)amm_library_count(BankLibrary).ToUInt32();
        static string Utf8(IntPtr ptr)
        {
            if (ptr == IntPtr.Zero) return null;
            int size = 0;
            while (Marshal.ReadByte(ptr, size) != 0) size++;
            var bytes = new byte[size];
            Marshal.Copy(ptr, bytes, 0, size);
            return System.Text.Encoding.UTF8.GetString(bytes);
        }
        public string InstrumentName(int index) => Utf8(amm_library_name(BankLibrary, (UIntPtr)(uint)index));
        public string InstrumentHash(int index) => Utf8(amm_library_hash(BankLibrary, (UIntPtr)(uint)index));
        public bool AssignInstrument(int channel, int index) => channel >= 0 && amm_library_assign(BankLibrary, (UIntPtr)(uint)channel, index) != 0;

        [DllImport(Library, CallingConvention=CallingConvention.Cdecl)] static extern int amm_scene_count(IntPtr player);
        [DllImport(Library, CallingConvention=CallingConvention.Cdecl)] static extern int amm_scene_current(IntPtr player);
        [DllImport(Library, CallingConvention=CallingConvention.Cdecl)] static extern int amm_channel_count(IntPtr player);
        [DllImport(Library, CallingConvention=CallingConvention.Cdecl)] static extern int amm_scene_name(IntPtr player, int scene, out Utf8Slice result);
        [DllImport(Library, CallingConvention=CallingConvention.Cdecl)] static extern int amm_channel_name(IntPtr player, int track, out Utf8Slice result);
        [DllImport(Library, CallingConvention=CallingConvention.Cdecl)] static extern int amm_launch(IntPtr player, int scene, int track, double grid);
        [DllImport(Library, CallingConvention=CallingConvention.Cdecl)] static extern int amm_stinger(IntPtr player, int scene, double grid);
        [DllImport(Library, CallingConvention=CallingConvention.Cdecl)] static extern int amm_channel_control(IntPtr player, int track, int control, float value, double beats, int easing);
        [DllImport(Library, CallingConvention=CallingConvention.Cdecl)] static extern int amm_channel_xyz(IntPtr player, int track, float x, float y, float z);

        [DllImport(Library, CallingConvention=CallingConvention.Cdecl)] static extern int amm_poll_event(IntPtr player, out int kind, out int index, out double beat);

        public enum StageEventKind { Beat, Bar, Scene }
        public enum Control
        {
            Gain, Balance, Mute, Solo, Intensity, Reset, Brightness, Tempo, Instrument,
            EqGain, CompressorRatio, DelayMix, FirstSend, Articulation, PositionX, PositionY, PositionZ
        }
        public enum Curve { Linear, Ease, EaseIn, EaseOut, EaseInOut, Spring, Elastic, Bounce, Back, Jump }
        // 오디오 콜백과 같은 잠금을 사용한다. 게임의 이벤트 핸들러는 반환 후 실행한다.
        public bool PollEvent(out StageEventKind kind, out int index, out double beat)
        {
            lock (gate)
            {
                if (amm_poll_event(handle, out int raw, out index, out beat) != 0)
                {
                    kind = (StageEventKind)raw;
                    return true;
                }
                kind = default;
                index = -1;
                beat = 0;
                return false;
            }
        }
        public int SceneCount { get { lock (gate) return amm_scene_count(handle); } }
        public int CurrentSceneIndex { get { lock (gate) return amm_scene_current(handle); } }
        public int ChannelCount { get { lock (gate) return amm_channel_count(handle); } }
        public string SceneName(int scene) {
            lock (gate) return amm_scene_name(handle, scene, out var name) != 0 ? name.Copy() : null;
        }
        public string ChannelName(int track) {
            lock (gate) return amm_channel_name(handle, track, out var name) != 0 ? name.Copy() : null;
        }
        public bool Launch(int scene, int track = -1, double grid = 4.0) {
            lock (gate) return amm_launch(handle, scene, track, grid) != 0;
        }
        public bool SetMusicState(string stateName, double grid = 4.0) {
            // 검색 중 다른 곡으로 바뀌지 않도록 같은 핸들에서 이름 확인과 예약을 마친다.
            lock (gate) {
                for (int i = 0, count = SceneCount; i < count; ++i) {
                    if (SceneName(i) == stateName) return Launch(i, -1, grid);
                }
                return false;
            }
        }
        public bool Stinger(int scene, double grid = 0.0) {
            lock (gate) return amm_stinger(handle, scene, grid) != 0;
        }
        public bool ChannelControl(int track, Control control, float value, double beats = 0.0, Curve easing = Curve.Linear) {
            lock (gate) return amm_channel_control(handle, track, (int)control, value, beats, (int)easing) != 0;
        }
        public bool ChannelXYZ(int track, Vector3 xyz) {
            lock (gate) return amm_channel_xyz(handle, track, xyz.x, xyz.y, xyz.z) != 0;
        }

        readonly object gate = new object();

        [StructLayout(LayoutKind.Sequential)]
        struct Utf8Slice {
            public IntPtr Data;
            public UIntPtr Size;
            public string Copy() {
                int size = checked((int)Size.ToUInt64());
                return size == 0 ? string.Empty : Marshal.PtrToStringUTF8(Data, size);
            }
        }
        [StructLayout(LayoutKind.Sequential)]
        struct NativeInfo { public Utf8Slice Title, Composer, Description, Lyrics, CoverPng, InitialControlsJson; }
        [StructLayout(LayoutKind.Sequential)]
        struct NativeCue { public Utf8Slice Text; public double Start, End; public UIntPtr Count; }
        [StructLayout(LayoutKind.Sequential)]
        struct NativeLine { public Utf8Slice Sung, Remaining; public int Enhanced; }

        public sealed class SongInfo { public string Title, Composer, Description, Lyrics, CoverPng, InitialControlsJson; }
        public sealed class LyricCue { public string Text; public double StartSeconds, EndSeconds; public LyricLine[] Lines; }
        public struct LyricLine { public string Sung, Remaining; public bool Enhanced; }

        public double SongSeconds { get { lock (gate) return amm_song_seconds(handle); } }
        public SongInfo GetSongInfo() {
            lock (gate) {
                if (amm_song_info(handle, out var info) == 0) return null;
                return new SongInfo {
                    Title = info.Title.Copy(), Composer = info.Composer.Copy(), Description = info.Description.Copy(),
                    Lyrics = info.Lyrics.Copy(), CoverPng = info.CoverPng.Copy(), InitialControlsJson = info.InitialControlsJson.Copy()
                };
            }
        }
        public LyricCue GetCurrentLyrics() { lock (gate) return ReadLyrics(amm_song_seconds(handle)); }
        public LyricCue GetLyricsAt(double seconds) { lock (gate) return ReadLyrics(seconds); }

        // 오디오 스레드가 진행하거나 곡을 교체하기 전에 한 시점의 모든 문자열을 복사한다.
        LyricCue ReadLyrics(double seconds) {
            if (amm_lyrics_at(handle, seconds, out var cue) == 0) return null;
            var lines = new LyricLine[checked((int)cue.Count.ToUInt64())];
            for (int i = 0; i < lines.Length; i++) {
                if (amm_lyric_line_at(handle, seconds, (UIntPtr)(uint)i, out var line) == 0) return null;
                lines[i] = new LyricLine { Sung = line.Sung.Copy(), Remaining = line.Remaining.Copy(), Enhanced = line.Enhanced != 0 };
            }
            return new LyricCue { Text = cue.Text.Copy(), StartSeconds = cue.Start, EndSeconds = cue.End, Lines = lines };
        }
        IntPtr handle;
        AudioClip stream;
        public double Beat { get { lock (gate) return amm_position(handle); } }
        public double EndBeat { get { lock (gate) return amm_end(handle); } }
        public bool IsPlaying { get { lock (gate) return amm_playing(handle) != 0; } }
        public bool Load(byte[] bytes)
        {
            if (bytes == null || bytes.Length == 0) return false;
#if UNITY_WEBGL && !UNITY_EDITOR
            int rate = AmmWebSampleRate();
#else
            int rate = AudioSettings.outputSampleRate;
#endif
            if (rate == 0) rate = 48000;
            var next = amm_library_open(BankLibrary, bytes, (UIntPtr)(uint)bytes.Length, (uint)rate);
            if (next == IntPtr.Zero) {
#if UNITY_WEBGL && !UNITY_EDITOR
                AmmWebDetach(0);
#endif
                return false;
            }
#if UNITY_WEBGL && !UNITY_EDITOR
            int nextNode = AmmWebAttach(next);
            if (nextNode == 0) { AmmWebDetach(0); amm_free(next); return false; }
            AmmWebDetach(webNode);
            webNode = nextNode;
#endif
            lock (gate) { amm_free(handle); handle = next; }
#if !UNITY_WEBGL || UNITY_EDITOR
            var source = GetComponent<AudioSource>();
            source.Stop();
            if (stream != null) DestroyImmediate(stream);
            stream = AudioClip.Create("AMM stereo", rate, 2, rate, true, Render);
            source.clip = stream;
            source.loop = true;
            source.Play();
#endif
            return true;
        }
        public void Play() { lock (gate) amm_play(handle); }
        public void Pause() { lock (gate) amm_pause(handle); }
        public void Stop() { lock (gate) amm_stop(handle); }
        public void Seek(double beat) { lock (gate) amm_seek(handle, beat); }
        public void SetVolume(int percent) { lock (gate) amm_volume(handle, (byte)Mathf.Clamp(percent, 0, 200)); }
        void Render(float[] stereo) { lock (gate) amm_render(handle, stereo, (UIntPtr)(uint)(stereo.Length/2)); }
        void OnDestroy()
        {
#if UNITY_WEBGL && !UNITY_EDITOR
            AmmWebDetach(webNode);
#else
            GetComponent<AudioSource>().Stop();
#endif
            lock (gate) { amm_free(handle); handle = IntPtr.Zero; }
            amm_library_free(library); library = IntPtr.Zero;
            if (stream != null) DestroyImmediate(stream);
        }
    }
}
