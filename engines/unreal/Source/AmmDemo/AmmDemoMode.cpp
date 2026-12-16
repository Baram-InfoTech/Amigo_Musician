#include "AmmDemoMode.h"
#include "AmmSynthComponent.h"
#include "Engine/Engine.h"
#include "Engine/World.h"
#include "GameFramework/PlayerController.h"
#include "InputCoreTypes.h"
#include "Misc/CommandLine.h"
#include "Misc/Parse.h"
#include "Misc/Paths.h"
#include "HAL/PlatformMisc.h"
#include "HAL/PlatformTime.h"
#include "Modules/ModuleManager.h"
IMPLEMENT_PRIMARY_GAME_MODULE(FDefaultGameModuleImpl, AmmDemo, "AmmDemo");

AAmmDemoMode::AAmmDemoMode()
{
    PrimaryActorTick.bCanEverTick = true;
    Song = CreateDefaultSubobject<UAmmSynthComponent>(TEXT("Song"));
    Song->bAutoActivate = false;
}
void AAmmDemoMode::BeginPlay()
{
    Super::BeginPlay();
    if (FParse::Param(FCommandLine::Get(), TEXT("AmmSmoke"))) SmokeDeadline = FPlatformTime::Seconds() + 12.;
    if (Song->LoadAmm(FPaths::ProjectContentDir() / TEXT("Music/first-light.amm"))) {
        Song->PlaySong();
        UE_LOG(LogTemp, Display, TEXT("AMM First Light loaded, end beat %.2f"), Song->GetEndBeat());
    } else UE_LOG(LogTemp, Error, TEXT("Could not open First Light"));
}
void AAmmDemoMode::Tick(float DeltaTime)
{
    Super::Tick(DeltaTime);
    if (SmokeDeadline > 0) { CheckPlayback(); return; }
    auto* PC = GetWorld()->GetFirstPlayerController();
    if (!PC) return;
    if (PC->WasInputKeyJustPressed(EKeys::SpaceBar)) {
        if (Song->IsSongPlaying()) Song->PauseSong(); else Song->PlaySong();
    }
    if (PC->WasInputKeyJustPressed(EKeys::Home)) Song->StopSong();
    if (PC->WasInputKeyJustPressed(EKeys::Two)) Song->SeekBeat(2.);
    if (PC->WasInputKeyJustPressed(EKeys::Up)) Volume = FMath::Min(100, Volume+10);
    if (PC->WasInputKeyJustPressed(EKeys::Down)) Volume = FMath::Max(0, Volume-10);
    Song->SetSongVolume(Volume);
    if (GEngine) GEngine->AddOnScreenDebugMessage(1, 1.f, FColor::White,
        FString::Printf(TEXT("First Light  |  Beat %.2f   Volume %d   |   Space Play/Pause   Home Stop   2 Seek   Up/Down Volume"), Song->GetBeat(), Volume));
}

// The smoke run uses the actual Unreal audio callback to advance the song.
void AAmmDemoMode::CheckPlayback()
{
    if (Song->GetBeat() <= 0.05 && FPlatformTime::Seconds() < SmokeDeadline) return;
    const double Played = Song->GetBeat();
    bool Passed = Played > 0.05;
    Song->PauseSong();
    Passed = Passed && !Song->IsSongPlaying();
    Song->SeekBeat(2.);
    Passed = Passed && Song->GetBeat() == 2.;
    Song->SetSongVolume(30);
    Song->StopSong();
    Passed = Passed && Song->GetBeat() == 0.;
    UE_LOG(LogTemp, Display, TEXT("AMM smoke %s, audio advanced to beat %.3f"), Passed ? TEXT("passed") : TEXT("failed"), Played);
    SmokeDeadline = 0.;
    FPlatformMisc::RequestExitWithStatus(false, Passed ? 0 : 1, TEXT("AMM playback check"));
}
