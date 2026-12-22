#pragma once
#include "Components/SynthComponent.h"
#include "AmmSynthComponent.generated.h"

struct AmmPlayer;
struct AmmLibrary;

USTRUCT(BlueprintType)
struct AMIGOAUDIO_API FAmmSongInfo {
    GENERATED_BODY()
    UPROPERTY(BlueprintReadOnly, Category="AMM") FString Title;
    UPROPERTY(BlueprintReadOnly, Category="AMM") FString Composer;
    UPROPERTY(BlueprintReadOnly, Category="AMM") FString Description;
    UPROPERTY(BlueprintReadOnly, Category="AMM") FString Lyrics;
    UPROPERTY(BlueprintReadOnly, Category="AMM") FString CoverPng;
    UPROPERTY(BlueprintReadOnly, Category="AMM") FString InitialControlsJson;
};

USTRUCT(BlueprintType)
struct AMIGOAUDIO_API FAmmLyricLine {
    GENERATED_BODY()
    UPROPERTY(BlueprintReadOnly, Category="AMM") FString Sung;
    UPROPERTY(BlueprintReadOnly, Category="AMM") FString Remaining;
    UPROPERTY(BlueprintReadOnly, Category="AMM") bool Enhanced = false;
};

USTRUCT(BlueprintType)
struct AMIGOAUDIO_API FAmmLyricCue {
    GENERATED_BODY()
    UPROPERTY(BlueprintReadOnly, Category="AMM") FString Text;
    UPROPERTY(BlueprintReadOnly, Category="AMM") double StartSeconds = 0;
    UPROPERTY(BlueprintReadOnly, Category="AMM") double EndSeconds = 0;
    UPROPERTY(BlueprintReadOnly, Category="AMM") TArray<FAmmLyricLine> Lines;
};

UENUM(BlueprintType)
enum class EAmmStageEventKind : uint8
{
    Beat, Bar, Scene
};

UENUM(BlueprintType)
enum class EAmmControl : uint8
{
    Gain, Balance, Mute, Solo, Intensity, Reset, Brightness, Tempo, Instrument,
    EqGain, CompressorRatio, DelayMix, FirstSend, Articulation, PositionX, PositionY, PositionZ
};

UENUM(BlueprintType)
enum class EAmmCurve : uint8
{
    Linear, Ease, EaseIn, EaseOut, EaseInOut, Spring, Elastic, Bounce, Back, Jump
};

UCLASS(ClassGroup=Audio, meta=(BlueprintSpawnableComponent))
class AMIGOAUDIO_API UAmmSynthComponent : public USynthComponent
{
    GENERATED_BODY()
public:
    UFUNCTION(BlueprintCallable, Category="AMM") bool AddBank(const FString& Filename);
    UFUNCTION(BlueprintPure, Category="AMM") int32 InstrumentCount() const;
    UFUNCTION(BlueprintPure, Category="AMM") FString InstrumentName(int32 Index) const;
    UFUNCTION(BlueprintPure, Category="AMM") FString InstrumentHash(int32 Index) const;
    UFUNCTION(BlueprintCallable, Category="AMM") bool AssignInstrument(int32 Channel, int32 Index);
    UFUNCTION(BlueprintCallable, Category="AMM") bool LoadAmm(const FString& Filename);
    UFUNCTION(BlueprintCallable, Category="AMM") bool LoadPluginSong(const FString& RelativeFilename);
    UFUNCTION(BlueprintCallable, Category="AMM") void PlaySong();
    UFUNCTION(BlueprintCallable, Category="AMM") void PauseSong();
    UFUNCTION(BlueprintCallable, Category="AMM") void StopSong();
    UFUNCTION(BlueprintCallable, Category="AMM") void SeekBeat(double Beat);
    UFUNCTION(BlueprintCallable, Category="AMM") void SetSongVolume(int32 Percent);
    UFUNCTION(BlueprintPure, Category="AMM") double GetBeat() const;
    UFUNCTION(BlueprintPure, Category="AMM") double GetEndBeat() const;
    UFUNCTION(BlueprintPure, Category="AMM") bool IsSongPlaying() const;
    UFUNCTION(BlueprintPure, Category="AMM") bool GetSongInfo(FAmmSongInfo& Info) const;
    UFUNCTION(BlueprintPure, Category="AMM") double GetSongSeconds() const;
    UFUNCTION(BlueprintPure, Category="AMM") bool GetCurrentLyrics(FAmmLyricCue& Cue) const;
    UFUNCTION(BlueprintPure, Category="AMM") bool GetLyricsAt(double Seconds, FAmmLyricCue& Cue) const;
    // 큐에서 한 건을 꺼내므로 BlueprintPure로 선언하면 안 된다.
    UFUNCTION(BlueprintCallable, Category="AMM|Live") bool PollEvent(EAmmStageEventKind& Kind, int32& Index, double& Beat);
    UFUNCTION(BlueprintPure, Category="AMM|Live") int32 GetSceneCount() const;
    UFUNCTION(BlueprintPure, Category="AMM|Live") int32 GetCurrentSceneIndex() const;
    UFUNCTION(BlueprintPure, Category="AMM|Live") int32 GetChannelCount() const;
    UFUNCTION(BlueprintPure, Category="AMM|Live") FString GetSceneName(int32 Scene) const;
    UFUNCTION(BlueprintPure, Category="AMM|Live") FString GetChannelName(int32 Track) const;
    UFUNCTION(BlueprintCallable, Category="AMM|Live") bool LaunchScene(int32 Scene, int32 Track = -1, double Grid = 4.0);
    UFUNCTION(BlueprintCallable, Category="AMM|Live") bool SetMusicState(const FString& StateName, double Grid = 4.0);
    UFUNCTION(BlueprintCallable, Category="AMM|Live") bool TriggerStinger(int32 Scene, double Grid = 0.0);
    UFUNCTION(BlueprintCallable, Category="AMM|Live") bool ChannelControl(int32 Track, EAmmControl Control, float Value, double Beats = 0.0, EAmmCurve Easing = EAmmCurve::Linear);
    UFUNCTION(BlueprintCallable, Category="AMM|Live") bool ChannelXYZ(int32 Track, FVector XYZ);
protected:
    bool Init(int32& SampleRate) override;
    int32 OnGenerateAudio(float* OutAudio, int32 NumSamples) override;
    void BeginDestroy() override;
private:
    mutable FCriticalSection Guard;
    AmmLibrary* Library = nullptr;
    AmmPlayer* Player = nullptr;
    static constexpr int32 SongRate = 48000;
};
