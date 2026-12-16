#pragma once
#include "GameFramework/GameModeBase.h"
#include "AmmDemoMode.generated.h"

class UAmmSynthComponent;
UCLASS()
class AAmmDemoMode : public AGameModeBase
{
    GENERATED_BODY()
public:
    AAmmDemoMode();
    void BeginPlay() override;
    void Tick(float DeltaTime) override;
private:
    UPROPERTY() TObjectPtr<UAmmSynthComponent> Song;
    int32 Volume = 100;
    double SmokeDeadline = 0;
    void CheckPlayback();
};
