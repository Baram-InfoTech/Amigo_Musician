#include "AmmSynthComponent.h"
#include "amm.h"
#include "Containers/StringConv.h"
#include "Interfaces/IPluginManager.h"
#include "Misc/FileHelper.h"
#include "Misc/Paths.h"
#include "Misc/ScopeLock.h"
#include "Modules/ModuleManager.h"

IMPLEMENT_MODULE(FDefaultModuleImpl, AmigoAudio)

namespace {
FString CopyText(AmmUtf8 Slice)
{
    if (!Slice.size || Slice.size > MAX_int32) return {};
    FUTF8ToTCHAR Converted(reinterpret_cast<const ANSICHAR*>(Slice.data), static_cast<int32>(Slice.size));
    return FString(Converted.Length(), Converted.Get());
}

bool ReadLyrics(const AmmPlayer* Player, double Seconds, FAmmLyricCue& Result)
{
    Result = {};
    AmmLyricCue Cue;
    if (!amm_lyrics_at(Player, Seconds, &Cue) || Cue.line_count > MAX_int32) return false;
    Result.Text = CopyText(Cue.text);
    Result.StartSeconds = Cue.start_seconds;
    Result.EndSeconds = Cue.end_seconds;
    Result.Lines.Reserve(static_cast<int32>(Cue.line_count));
    for (size_t Index = 0; Index < Cue.line_count; ++Index) {
        AmmLyricLine Line;
        if (!amm_lyric_line_at(Player, Seconds, Index, &Line)) return false;
        FAmmLyricLine& Row = Result.Lines.AddDefaulted_GetRef();
        Row.Sung = CopyText(Line.sung);
        Row.Remaining = CopyText(Line.remaining);
        Row.Enhanced = Line.enhanced != 0;
    }
    return true;
}
}

bool UAmmSynthComponent::GetSongInfo(FAmmSongInfo& Info) const
{
    FScopeLock Lock(&Guard);
    Info = {};
    AmmSongInfo Native;
    if (!amm_song_info(Player, &Native)) return false;
    Info.Title = CopyText(Native.title);
    Info.Composer = CopyText(Native.composer);
    Info.Description = CopyText(Native.description);
    Info.Lyrics = CopyText(Native.lyrics);
    Info.CoverPng = CopyText(Native.cover_png);
    Info.InitialControlsJson = CopyText(Native.initial_controls_json);
    return true;
}
double UAmmSynthComponent::GetSongSeconds() const
{
    FScopeLock Lock(&Guard);
    return amm_song_seconds(Player);
}
bool UAmmSynthComponent::GetLyricsAt(double Seconds, FAmmLyricCue& Cue) const
{
    FScopeLock Lock(&Guard);
    return ReadLyrics(Player, Seconds, Cue);
}
bool UAmmSynthComponent::GetCurrentLyrics(FAmmLyricCue& Cue) const
{
    FScopeLock Lock(&Guard);
    return ReadLyrics(Player, amm_song_seconds(Player), Cue);
}

bool UAmmSynthComponent::Init(int32& SampleRate)
{
    NumChannels = 2;
    SampleRate = SongRate;
    return true;
}
bool UAmmSynthComponent::AddBank(const FString& Filename)
{
    TArray64<uint8> Bytes;
    if (!FFileHelper::LoadFileToArray(Bytes, *Filename)) return false;
    if (!Library) Library = amm_library_new();
    return amm_library_add(Library, Bytes.GetData(), Bytes.Num()) != 0;
}
int32 UAmmSynthComponent::InstrumentCount() const { return amm_library_count(Library); }
FString UAmmSynthComponent::InstrumentName(int32 Index) const {
    const char* Value = amm_library_name(Library, Index);
    return Value ? FString(UTF8_TO_TCHAR(Value)) : FString();
}
FString UAmmSynthComponent::InstrumentHash(int32 Index) const {
    const char* Value = amm_library_hash(Library, Index);
    return Value ? FString(UTF8_TO_TCHAR(Value)) : FString();
}
bool UAmmSynthComponent::AssignInstrument(int32 Channel, int32 Index) {
    return Channel >= 0 && amm_library_assign(Library, Channel, Index);
}
bool UAmmSynthComponent::LoadAmm(const FString& Filename)
{
    TArray<uint8> Bytes;
    if (!FFileHelper::LoadFileToArray(Bytes, *Filename)) return false;
    if (!Library) Library = amm_library_new();
    AmmPlayer* Next = amm_library_open(Library, Bytes.GetData(), Bytes.Num(), SongRate);
    if (!Next) return false;
    {
        FScopeLock Lock(&Guard);
        Swap(Player, Next);
    }
    amm_free(Next);
    return true;
}
bool UAmmSynthComponent::LoadPluginSong(const FString& RelativeFilename)
{
    const TSharedPtr<IPlugin> Plugin = IPluginManager::Get().FindPlugin(TEXT("AmigoAudio"));
    return Plugin.IsValid() && LoadAmm(FPaths::Combine(Plugin->GetContentDir(), RelativeFilename));
}
int32 UAmmSynthComponent::OnGenerateAudio(float* OutAudio, int32 NumSamples)
{
    FScopeLock Lock(&Guard);
    amm_render(Player, OutAudio, NumSamples / 2);
    return NumSamples;
}
void UAmmSynthComponent::PlaySong()
{
    { FScopeLock Lock(&Guard); amm_play(Player); }
    Start();
}
void UAmmSynthComponent::PauseSong() { FScopeLock Lock(&Guard); amm_pause(Player); }
void UAmmSynthComponent::StopSong() { FScopeLock Lock(&Guard); amm_stop(Player); }
void UAmmSynthComponent::SeekBeat(double Beat) { FScopeLock Lock(&Guard); amm_seek(Player, Beat); }
void UAmmSynthComponent::SetSongVolume(int32 Percent) { FScopeLock Lock(&Guard); amm_volume(Player, FMath::Clamp(Percent, 0, 200)); }
double UAmmSynthComponent::GetBeat() const { FScopeLock Lock(&Guard); return amm_position(Player); }
double UAmmSynthComponent::GetEndBeat() const { FScopeLock Lock(&Guard); return amm_end(Player); }
bool UAmmSynthComponent::IsSongPlaying() const { FScopeLock Lock(&Guard); return amm_playing(Player) != 0; }
bool UAmmSynthComponent::PollEvent(EAmmStageEventKind& Kind, int32& Index, double& Beat)
{
    FScopeLock Lock(&Guard);
    int32 Raw = 0;
    Index = -1;
    Beat = 0;
    const bool Received = amm_poll_event(Player, &Raw, &Index, &Beat) != 0;
    Kind = static_cast<EAmmStageEventKind>(Raw);
    return Received;
}
int32 UAmmSynthComponent::GetSceneCount() const { FScopeLock Lock(&Guard); return amm_scene_count(Player); }
int32 UAmmSynthComponent::GetCurrentSceneIndex() const { FScopeLock Lock(&Guard); return amm_scene_current(Player); }
int32 UAmmSynthComponent::GetChannelCount() const { FScopeLock Lock(&Guard); return amm_channel_count(Player); }
FString UAmmSynthComponent::GetSceneName(int32 Scene) const
{
    FScopeLock Lock(&Guard);
    AmmUtf8 Name{};
    return amm_scene_name(Player, Scene, &Name) ? CopyText(Name) : FString();
}
FString UAmmSynthComponent::GetChannelName(int32 Track) const
{
    FScopeLock Lock(&Guard);
    AmmUtf8 Name{};
    return amm_channel_name(Player, Track, &Name) ? CopyText(Name) : FString();
}
bool UAmmSynthComponent::LaunchScene(int32 Scene, int32 Track, double Grid)
{
    FScopeLock Lock(&Guard);
    return amm_launch(Player, Scene, Track, Grid) != 0;
}
bool UAmmSynthComponent::SetMusicState(const FString& StateName, double Grid)
{
    FScopeLock Lock(&Guard);
    const int32 Count = amm_scene_count(Player);
    for (int32 I = 0; I < Count; ++I)
    {
        AmmUtf8 Name{};
        if (amm_scene_name(Player, I, &Name) && CopyText(Name).Equals(StateName, ESearchCase::CaseSensitive))
            return amm_launch(Player, I, -1, Grid) != 0;
    }
    return false;
}
bool UAmmSynthComponent::TriggerStinger(int32 Scene, double Grid)
{
    FScopeLock Lock(&Guard);
    return amm_stinger(Player, Scene, Grid) != 0;
}
bool UAmmSynthComponent::ChannelControl(int32 Track, EAmmControl Control, float Value, double Beats, EAmmCurve Easing)
{
    FScopeLock Lock(&Guard);
    return amm_channel_control(Player, Track, static_cast<int32>(Control), Value, Beats, static_cast<int32>(Easing)) != 0;
}
bool UAmmSynthComponent::ChannelXYZ(int32 Track, FVector XYZ)
{
    FScopeLock Lock(&Guard);
    return amm_channel_xyz(Player, Track, static_cast<float>(XYZ.X), static_cast<float>(XYZ.Y), static_cast<float>(XYZ.Z)) != 0;
}
void UAmmSynthComponent::BeginDestroy()
{
    Super::BeginDestroy();
    FScopeLock Lock(&Guard);
    amm_free(Player);
    Player = nullptr;
    amm_library_free(Library);
    Library = nullptr;
}
