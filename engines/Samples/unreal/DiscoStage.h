// Copyright (c) 2026 Baram InfoTech LLC. MIT License.
#pragma once
#include "GameFramework/GameModeBase.h"
#include "GameFramework/HUD.h"
#include "DiscoStage.generated.h"

// 이 모드는 Disco Shark 레벨에서만 사용한다. 프로젝트의 기본 게임 모드는 변경하지 않는다.
UCLASS()
class ADiscoStageMode : public AGameModeBase
{
    GENERATED_BODY()
public:
    ADiscoStageMode();
};

UCLASS()
class ADiscoStageHUD : public AHUD
{
    GENERATED_BODY()
public:
    ADiscoStageHUD();
    virtual void BeginPlay() override;
    virtual void DrawHUD() override;
private:
    UPROPERTY() TObjectPtr<class UAmmSynthComponent> Song;
    TArray<uint8> Frames;
    UPROPERTY() TObjectPtr<class UTexture2D> Captions;
    TArray<uint8> Edges;
    static constexpr int32 FrameCount = 44 * 48;
    bool Ready = false;
    bool Loop = true;
    int32 BeatLight = -1;
    int32 Volume = 80;
    int32 Drag = 0;
};
