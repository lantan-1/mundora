// SpecForge native runtime adapter. Independently maintained Unreal Engine fork.
#pragma once

#include "CoreMinimal.h"
#include "GameFramework/GameModeBase.h"
#include "GameFramework/HUD.h"
#include "RelayMode.generated.h"

UCLASS()
class ARelayHUD : public AHUD
{
	GENERATED_BODY()
public:
	virtual void DrawHUD() override;
};

UCLASS()
class ARelayMode : public AGameModeBase
{
	GENERATED_BODY()
public:
	ARelayMode();
	virtual void BeginPlay() override;
	virtual void Tick(float DeltaSeconds) override;
	int32 Cell = 0;
	int32 Mask = 0;
	TArray<FIntPoint> History;
	bool IsComplete() const;

private:
	UPROPERTY() TObjectPtr<class AStaticMeshActor> Pilot;
	UPROPERTY() TArray<TObjectPtr<class AStaticMeshActor>> Gems;
	UPROPERTY() TObjectPtr<UStaticMesh> Box;
	UPROPERTY() TObjectPtr<UStaticMesh> Ball;
	UPROPERTY() TObjectPtr<UStaticMesh> Cone;
	UPROPERTY() TObjectPtr<UStaticMesh> Post;
	UPROPERTY() TObjectPtr<class UMaterialInterface> Surface;
	float Age = 0.f;
	bool bSentCapture = false;
	AStaticMeshActor* Place(UStaticMesh* Mesh, int32 Index, float Z, FVector Scale, FLinearColor Color);
	void UpdateBoard();
};
