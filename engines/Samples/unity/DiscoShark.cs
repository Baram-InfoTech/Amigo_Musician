// Copyright (c) 2026 Baram InfoTech LLC. MIT License.
using UnityEngine;

namespace Amigo.Audio.Samples
{
    public sealed class DiscoShark : MonoBehaviour
    {
        [SerializeField] TextAsset bank, score, analysis, lyrics;
        AmmPlayer player;
        byte[] data;
        bool repeat = true;
        int beatLight = -1;
        int volume = 80;
        int drag;
        GUIStyle label;
        const int FrameCount = 44 * 48, EdgeBytes = 78 * 40 * 2;
        byte[] edges;
        Texture2D captions;
        static Color32 Hex(uint rgb) => new Color32((byte)(rgb >> 16), (byte)(rgb >> 8), (byte)rgb, 255);
        static readonly Color Ink = Hex(0x0b1220), Panel = Hex(0x142133), Grid = Hex(0x293950),
            Mint = Hex(0x57edc2), Dim = Hex(0xa4b6cc), Gold = Hex(0xffc06a);
        static readonly Color[] Lanes = { Mint, Hex(0x86abff), Gold, Hex(0xff8886), Hex(0xaa93ff) };

        void Start()
        {
            var camera = gameObject.AddComponent<Camera>();
            camera.clearFlags = CameraClearFlags.SolidColor;
            camera.backgroundColor = Ink;
            if (!bank || !score || !analysis || !lyrics) return;
            edges = lyrics.bytes;
            data = analysis.bytes;
            if (edges.Length <= EdgeBytes || data.Length < FrameCount*128) return;
            captions = new Texture2D(2,2,TextureFormat.RGBA32,false);
            if (!captions.LoadImage(edges[EdgeBytes..],true)) return;
            var audio = gameObject.AddComponent<AmmPlayer>();
            if (!audio.AddBank(bank.bytes) || !audio.Load(score.bytes)) return;
            player = audio;
            player.SetVolume(volume);
            player.Play();
        }

        void OnDestroy()
        {
            if (captions) Destroy(captions);
        }

        // Unity 텍스처는 아래쪽이 원점이다. 영어와 한국어의 진행 경계는 각각 계산한다.
        void DrawLyrics(AmmPlayer.LyricCue cue)
        {
            if (cue?.Lines?.Length != 2) return;
            var previous = GUI.color;
            for (int i=0; i<2; i++)
            {
                int row = Mathf.RoundToInt((float)cue.StartSeconds)-8+i;
                if (row<0 || row>=78) continue;
                int index = (row*40 + Mathf.Min(39,cue.Lines[i].Sung.Length))*2;
                float cut = Mathf.Min(960,edges[index]+256*edges[index+1])/960f;
                void Segment(float u, float width, Color tint)
                {
                    if (width<=0) return;
                    GUI.color = tint;
                    GUI.DrawTextureWithTexCoords(new Rect(240+u*480,366+24*i,480*width,24),
                        captions,new Rect(u,1-(row+1)/78f,width,1/78f));
                }
                Segment(0,cut,i==0 ? Mint : Gold);
                Segment(cut,1-cut,Dim);
            }
            GUI.color = previous;
        }

        void Update()
        {
            if (!player) return;
            // OnGUI는 한 프레임에 여러 번 호출되므로 이벤트는 Update에서만 소비한다.
            for (int i=0; i<64 && player.PollEvent(out var kind, out int index, out _); ++i)
                if (kind == AmmPlayer.StageEventKind.Beat) beatLight = index % 4;
            if (repeat && !player.IsPlaying && player.Beat >= player.EndBeat - 0.001) Play();
        }

        void Play()
        {
            if (player.Beat >= player.EndBeat - 0.001) player.Stop();
            player.Play();
        }

        static void Box(float x, float y, float w, float h, Color c, float radius = 0)
        {
            GUI.DrawTexture(new Rect(x,y,w,h), Texture2D.whiteTexture, ScaleMode.StretchToFill, true, 0, c, 0, radius);
        }

        void Text(float x, float y, string title, Color c, int size = 15, float width = 200)
        {
            label.fontSize = size;
            label.normal.textColor = c;
            GUI.Label(new Rect(x,y,width,32), title, label);
        }

        // 저역·리듬과 선율을 분리해 한 마디 안에서 게임 상태에 맞춰 전환한다.
        void Mix(int mode)
        {
            int count = player.ChannelCount;
            for (int track = 0; track < count; ++track)
            {
                float gain = mode == 0 && track >= 4 ? 0.20f : mode == 1 && track < 4 ? 0.22f : 1f;
                player.ChannelControl(track, AmmPlayer.Control.Gain, gain, 4, AmmPlayer.Curve.EaseInOut);
            }
        }

        bool Button(int x, string title, bool active = false, int y = 464)
        {
            var bounds = new Rect(x,y,108,46);
            Box(x,y,108,46,active ? Mint : bounds.Contains(Event.current.mousePosition) ? Grid : Panel,23);
            label.alignment = TextAnchor.MiddleCenter;
            Text(x,y+7,title,active ? Ink : Color.white,15,108);
            label.alignment = TextAnchor.MiddleLeft;
            return GUI.Button(bounds,GUIContent.none,GUIStyle.none);
        }

        void OnGUI()
        {
            if (label == null) label = new GUIStyle(GUI.skin.label) { alignment = TextAnchor.MiddleLeft };
            float scale = Mathf.Min(Screen.width / 960f, Screen.height / 540f);
            if (scale <= 0) return;
            var previous = GUI.matrix;
            GUI.matrix = Matrix4x4.TRS(new Vector3((Screen.width-960*scale)/2,(Screen.height-540*scale)/2,0),
                Quaternion.identity, Vector3.one * scale);
            try
            {
                if (!player) Text(32,36,"Check ArcadeBand.ami, DiscoShark.amm and the visualization files.",Gold,16,800);
                else DrawDeck();
            }
            finally { GUI.matrix = previous; }
        }

        void DrawDeck()
        {
            float beat = (float)player.Beat, end = (float)player.EndBeat;
            var ev = Event.current;
            var p = ev.mousePosition;
            if (ev.type == EventType.MouseDown && ev.button == 0)
                drag = new Rect(28,414,904,34).Contains(p) ? 1 : new Rect(748,464,188,48).Contains(p) ? 2 : 0;
            if (ev.rawType == EventType.MouseUp) drag = 0;
            if (drag != 0 && (ev.type == EventType.MouseDown || ev.type == EventType.MouseDrag))
            {
                if (drag == 1) player.Seek(Mathf.Clamp01((p.x-32)/896)*end);
                else { volume = Mathf.RoundToInt(Mathf.Clamp01((p.x-758)/170)*100); player.SetVolume(volume); }
                ev.Use();
            }
            bool running = player.IsPlaying;
            if (ev.type == EventType.Repaint)
            {
                Box(0,0,960,540,Ink);
                for (int i=0; i<5; ++i)
                {
                    int h = (i==2 ? 28 : i%2==0 ? 14 : 21);
                    Box(32+i*6,31-h/2,3,h,Mint);
                }
                Text(74,15,"AMIGO   /   AUDIO",Color.white,19);
                for (int i=0; i<4; ++i)
                    Box(249+i*11,28,6,6,running && i==beatLight ? Mint : Grid,3);
                Box(711,27,8,8,running ? Mint : Gold,4);
                Text(727,15,running ? "PLAYING     /     120 BPM" : "PAUSED     /     120 BPM",Dim);
                Box(32,62,440,148,Panel,10);
                Box(488,62,440,148,Panel,10);
                Box(32,222,896,138,Panel,10);
                Text(48,66,"WAVEFORM",Dim,13);
                Text(504,66,"SPECTRUM",Dim,13);
                // 이 곡의 24fps PCM 분석 자료는 120 BPM에서 한 박당 12프레임이다.
                int frame = Mathf.Clamp((int)(beat*12),0,FrameCount-1)*128;
                for (int i=0; i<96; ++i)
                {
                    float h = data[frame+i]*0.19f*volume/100+1;
                    Box(48+i*4.25f,150-h,3,h*2,Mint);
                }
                for (int i=0; i<32; ++i)
                {
                    float h = data[frame+96+i]*0.39f*volume/100+2;
                    Box(504+i*12.75f,194-h,9,h,Color.Lerp(Gold,Hex(0xff7b79),i/32f));
                }
                for (int i=0; i<5; ++i) Box(48,241+i*25,864,1,Grid);
                for (int i=FrameCount*128; i+2<data.Length; i+=3)
                {
                    int lane = data[i] & 7, step = (data[i] >> 3) * 256 + data[i+1];
                    float a = 480+(step*0.25f-beat)*108, b = a+data[i+2]*27-3;
                    if (lane>=5 || b<=48 || a>=912) continue;
                    Box(Mathf.Max(48,a),237+lane*25,Mathf.Min(912,b)-Mathf.Max(48,a),9,
                        a<=480 && b>=480 ? Color.white : Lanes[lane]);
                }
                Box(479,229,2,124,Color.white);
                Text(32,374,"Disco Shark",Color.white,26);
                DrawLyrics(player.GetCurrentLyrics());
                Text(788,379,$"{(int)beat/120}:{(int)(beat/2)%60:00}   /   {(int)end/120}:{(int)(end/2)%60:00}",Dim,18);
                Box(32,428,896,5,Grid);
                Box(32,428,896*beat/end,5,Mint);
                Box(24+896*beat/end,422,16,16,Mint,8);
                Text(708,471,"VOL",Dim,14);
                Box(758,484,170,6,Grid);
                Box(758,484,volume*1.7f,6,Mint);
                Box(750+volume*1.7f,479,16,16,Color.white,8);
            }
            if (Button(300,"EXPLORE",y:8)) Mix(0);
            if (Button(416,"BATTLE",y:8)) Mix(1);
            if (Button(532,"ORIGINAL",y:8)) Mix(2);
            if (Button(118,"LOOP",repeat)) repeat = !repeat;
            if (Button(234,"RESET")) player.Stop();
            if (Button(350,"-4 BEATS")) player.Seek(Mathf.Max(0,beat-4));
            if (Button(466,running ? "PAUSE" : "PLAY",true) || (ev.type==EventType.KeyDown && ev.keyCode==KeyCode.Space))
            {
                if (running) player.Pause(); else Play();
            }
            if (Button(582,"+4 BEATS")) player.Seek(Mathf.Min(end,beat+4));
        }
    }
}
