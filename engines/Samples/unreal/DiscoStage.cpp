// Copyright (c) 2026 Baram InfoTech LLC. MIT License.
#include "DiscoStage.h"
#include "AmmSynthComponent.h"
#include "Engine/Canvas.h"
#include "Engine/Texture2D.h"
#include "ImageUtils.h"
#include "Engine/Engine.h"
#include "GameFramework/PlayerController.h"
#include "InputCoreTypes.h"
#include "Interfaces/IPluginManager.h"
#include "Misc/FileHelper.h"
#include "Misc/Paths.h"

ADiscoStageMode::ADiscoStageMode()
{
    HUDClass = ADiscoStageHUD::StaticClass();
    DefaultPawnClass = nullptr;
}

ADiscoStageHUD::ADiscoStageHUD()
{
    Song = CreateDefaultSubobject<UAmmSynthComponent>(TEXT("DiscoAudio"));
    Song->bAutoActivate = false;
}

void ADiscoStageHUD::BeginPlay()
{
    Super::BeginPlay();
    PlayerOwner->bShowMouseCursor = true;
    PlayerOwner->SetInputMode(FInputModeGameAndUI().SetHideCursorDuringCapture(false));
    const auto Plugin = IPluginManager::Get().FindPlugin(TEXT("AmigoAudio"));
    if (!Plugin) return;
    const FString Folder = Plugin->GetContentDir() / TEXT("Samples");
    const FString Stem = Folder / TEXT("DiscoShark");
    constexpr int32 OffsetBytes = 78 * 40 * 2;
    if (!FFileHelper::LoadFileToArray(Frames, *(Stem + TEXT(".bytes"))) ||
        Frames.Num() < FrameCount * 128 ||
        !FFileHelper::LoadFileToArray(Edges, *(Folder / TEXT("DiscoLyrics.bytes"))) ||
        Edges.Num() <= OffsetBytes || !Song->AddBank(Folder / TEXT("ArcadeBand.ami")) ||
        !Song->LoadAmm(Stem + TEXT(".amm"))) return;
    Captions = FImageUtils::ImportBufferAsTexture2D(
        TArrayView64<const uint8>(Edges.GetData()+OffsetBytes, Edges.Num()-OffsetBytes));
    Ready = Captions && Song->GetEndBeat() > 0;
    UE_LOG(LogTemp, Display, TEXT("Disco Shark loaded=%d instruments=%d"), Ready, Song->InstrumentCount());
    if (Ready) { Song->SetSongVolume(Volume); Song->PlaySong(); }
}

void ADiscoStageHUD::DrawHUD()
{
    Super::DrawHUD();
    if (!Canvas || !PlayerOwner) return;
    const float S = FMath::Min(Canvas->SizeX / 960.f, Canvas->SizeY / 540.f);
    if (S <= 0) return;
    const float X = (Canvas->SizeX-960*S)/2, Y = (Canvas->SizeY-540*S)/2;
    auto Color = [](const TCHAR* Hex){return FLinearColor::FromSRGBColor(FColor::FromHex(Hex));};
    const auto Bg=Color(TEXT("0B1220")), Panel=Color(TEXT("142133")), Mint=Color(TEXT("57EDC2")),
        Dim=Color(TEXT("9CACBF")), Gold=Color(TEXT("FFC06A")), Grid=Color(TEXT("293950"));
    const FLinearColor Lanes[] = {Mint,Color(TEXT("86ABFF")),Gold,Color(TEXT("FF8886")),Color(TEXT("AA93FF"))};
    auto Rect = [&](float A,float B,float W,float H,FLinearColor C){DrawRect(C,X+A*S,Y+B*S,W*S,H*S);};
    auto Label = [&](float A,float B,FString T,FLinearColor C,float Scale=1.0f){
        DrawText(T,C,X+A*S,Y+B*S,GEngine->GetMediumFont(),Scale*S);
    };
    DrawRect(Bg,0,0,Canvas->SizeX,Canvas->SizeY);
    if (!Ready) { Label(40,40,TEXT("Cannot load demo banks, song or analysis"),Gold);return; }
    const double End=Song->GetEndBeat();
    double Beat=Song->GetBeat();
    auto Play = [&](){if (Song->GetBeat()>=End-0.001) Song->SeekBeat(0);Song->PlaySong();};
    if (Loop && !Song->IsSongPlaying() && Beat>=End-0.001) Play();
    float MX=0, MY=0;
    const bool HasMouse=PlayerOwner->GetMousePosition(MX,MY);
    MX=(MX-X)/S; MY=(MY-Y)/S;
    auto Over=[&](float A,float B,float W,float H){return HasMouse && MX>=A && MX<A+W && MY>=B && MY<B+H;};
    const bool Click=PlayerOwner->WasInputKeyJustPressed(EKeys::LeftMouseButton);
    if (Click) Drag=Over(30,414,900,34)?1:Over(750,465,180,48)?2:0;
    if (HasMouse && (Click || PlayerOwner->IsInputKeyDown(EKeys::LeftMouseButton))) {
        if (Drag==1) Song->SeekBeat(FMath::Clamp((MX-32)/896.f,0.f,1.f)*End);
        if (Drag==2) {Volume=FMath::RoundToInt(FMath::Clamp((MX-758)/170.f,0.f,1.f)*100);Song->SetSongVolume(Volume);}
    } else Drag=0;
    Beat=Song->GetBeat();
    Label(32,18,TEXT("AMIGO    /    AUDIO"),Mint,1.3f);
    EAmmStageEventKind EventKind;
    int32 EventIndex;
    double EventBeat;
    for (int32 I=0; I<64 && Song->PollEvent(EventKind, EventIndex, EventBeat); ++I)
        if (EventKind==EAmmStageEventKind::Beat) BeatLight = EventIndex % 4;
    const bool Running = Song->IsSongPlaying();
    for (int32 I=0; I<4; ++I) Rect(249+I*11,28,6,6,Running && I==BeatLight ? Mint : Grid);
    Label(726,21,Running?TEXT("PLAYING    /    120 BPM"):TEXT("PAUSED    /    120 BPM"),Dim);
    Rect(32,62,440,148,Panel);Rect(488,62,440,148,Panel);Rect(32,222,896,138,Panel);
    Label(48,72,TEXT("WAVEFORM"),Dim);Label(504,72,TEXT("SPECTRUM"),Dim);
    const int32 Frame=FMath::Clamp(int32(Beat*12),0,FrameCount-1)*128;
    for (int I=0;I<96;I++) {
        float H=Frames[Frame+I]*0.19f*Volume/100+1;
        Rect(48+I*4.25f,150-H,3,H*2,Mint);
    }
    for (int I=0;I<32;I++) {
        float H=Frames[Frame+96+I]*0.39f*Volume/100+2;
        Rect(504+I*12.75f,194-H,9,H,Gold);
    }
    for (int I=0;I<5;I++) Rect(48,241+I*25,864,1,Grid);
    for (int I=FrameCount*128;I+2<Frames.Num();I+=3) {
        const int Lane=Frames[I]&7; if (Lane>=5) continue;
        const int Step=(Frames[I]>>3)*256+Frames[I+1];
        float A=480+(Step*0.25f-Beat)*108, B=A+Frames[I+2]*27-3;
        if (B<=48 || A>=912) continue;
        Rect(FMath::Max(48.f,A),237+Lane*25,FMath::Min(912.f,B)-FMath::Max(48.f,A),9,
             A<=480 && B>=480 ? FLinearColor::White : Lanes[Lane]);
    }
    Rect(479,229,2,124,FLinearColor::White);
    Label(32,374,TEXT("Disco Shark"),FLinearColor::White,1.65f);
    FAmmLyricCue Cue;
    if (Song->GetCurrentLyrics(Cue) && Cue.Lines.Num()==2)
    {
        // 8초부터 2초마다 영어, 한국어 두 행이다. 같은 그림을 경계 양쪽으로 나눠 칠한다.
        for (int32 Line=0; Line<2; ++Line)
        {
            const int32 Row=FMath::RoundToInt(Cue.StartSeconds)-8+Line;
            if (Row<0 || Row>=78) continue;
            const int32 Index=(Row*40+FMath::Min(39,Cue.Lines[Line].Sung.Len()))*2;
            const float Cut=FMath::Min(960,Edges[Index]+256*Edges[Index+1])/960.f;
            auto Segment=[&](float U,float Width,FLinearColor Tint){
                if (Width<=0) return;
                DrawTexture(Captions.Get(),X+(240+480*U)*S,Y+(366+Line*24)*S,480*Width*S,24*S,
                    U,Row/78.f,Width,1.f/78,Tint);
            };
            Segment(0,Cut,Line==0?Mint:Gold);
            Segment(Cut,1-Cut,Dim);
        }
    }
    Label(762,384,FString::Printf(TEXT("%d:%02d  /  %d:%02d"),int(Beat/120),int(Beat/2)%60,int(End/120),int(End/2)%60),Dim,1.2f);
    Rect(32,428,896,5,Grid);Rect(32,428,896*Beat/End,5,Mint);Rect(28+896*Beat/End,422,8,17,Mint);
    auto Button=[&](int A,const TCHAR* T,bool On=false,int Top=464){
        bool Hover=Over(A,Top,108,46);Rect(A,Top,108,46,On?Mint:Hover?Grid:Panel);
        Label(A+16,Top+13,T,On?Bg:FLinearColor::White,1.1f);return Hover && Click;
    };
    // 한 마디에 걸쳐 선율과 리듬 레이어의 비중을 바꾼다. 매 프레임 재예약하지 않는다.
    auto Mix = [&](int32 Mode){
        const int32 Tracks = Song->GetChannelCount();
        for (int32 Track = 0; Track < Tracks; ++Track) {
            const float Gain = Mode == 0 && Track >= 4 ? 0.20f : Mode == 1 && Track < 4 ? 0.22f : 1.f;
            Song->ChannelControl(Track, EAmmControl::Gain, Gain, 4.0, EAmmCurve::EaseInOut);
        }
    };
    if (Button(300,TEXT("EXPLORE"),false,8)) Mix(0);
    if (Button(416,TEXT("BATTLE"),false,8)) Mix(1);
    if (Button(532,TEXT("ORIGINAL"),false,8)) Mix(2);
    if (Button(118,TEXT("LOOP"),Loop)) Loop=!Loop;
    if (Button(234,TEXT("RESET"))) Song->StopSong();
    if (Button(350,TEXT("-4 BT"))) Song->SeekBeat(FMath::Max(0.,Beat-4));
    if (Button(466,Song->IsSongPlaying()?TEXT("PAUSE"):TEXT("PLAY"),true) || PlayerOwner->WasInputKeyJustPressed(EKeys::SpaceBar)) {
        if (Song->IsSongPlaying()) Song->PauseSong(); else Play();
    }
    if (Button(582,TEXT("+4 BT"))) Song->SeekBeat(FMath::Min(End,Beat+4));
    Label(709,477,TEXT("VOL"),Dim);Rect(758,484,170,6,Grid);Rect(758,484,Volume*1.7f,6,Mint);
    Rect(754+Volume*1.7f,478,8,18,FLinearColor::White);
}
