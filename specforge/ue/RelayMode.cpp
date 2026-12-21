// SpecForge native runtime adapter. Independently maintained Unreal Engine fork.
#include "RelayMode.h"
#include "RelayData.h"
#include "Camera/CameraActor.h"
#include "Camera/CameraComponent.h"
#include "Components/StaticMeshComponent.h"
#include "Components/LightComponent.h"
#include "Engine/DirectionalLight.h"
#include "Engine/StaticMesh.h"
#include "Engine/StaticMeshActor.h"
#include "Engine/World.h"
#include "GameFramework/PlayerController.h"
#include "InputCoreTypes.h"
#include "Materials/MaterialInstanceDynamic.h"
#include "Materials/MaterialInterface.h"
#include "Misc/CommandLine.h"
#include "Misc/Parse.h"
#include "Misc/Paths.h"
#include "UObject/ConstructorHelpers.h"
#include "UnrealClient.h"

static FVector AtCell(int32 Index, float Z)
{
	return FVector(((Relay::H-1)*0.5f-Index/Relay::W)*110.f,
		(Index%Relay::W-(Relay::W-1)*0.5f)*110.f, Z);
}

ARelayMode::ARelayMode()
{
	DefaultPawnClass = nullptr;
	HUDClass = ARelayHUD::StaticClass();
	PrimaryActorTick.bCanEverTick = true;
	static ConstructorHelpers::FObjectFinder<UStaticMesh> CubeAsset(TEXT("/Engine/BasicShapes/Cube.Cube"));
	static ConstructorHelpers::FObjectFinder<UStaticMesh> SphereAsset(TEXT("/Engine/BasicShapes/Sphere.Sphere"));
	static ConstructorHelpers::FObjectFinder<UStaticMesh> ConeAsset(TEXT("/Engine/BasicShapes/Cone.Cone"));
	static ConstructorHelpers::FObjectFinder<UStaticMesh> CylinderAsset(TEXT("/Engine/BasicShapes/Cylinder.Cylinder"));
	static ConstructorHelpers::FObjectFinder<UMaterialInterface> MaterialAsset(TEXT("/Engine/BasicShapes/BasicShapeMaterial.BasicShapeMaterial"));
	Box = CubeAsset.Object;
	Ball = SphereAsset.Object;
	Cone = ConeAsset.Object;
	Post = CylinderAsset.Object;
	Surface = MaterialAsset.Object;
}

AStaticMeshActor* ARelayMode::Place(UStaticMesh* Mesh, int32 Index, float Z, FVector Scale, FLinearColor Color)
{
	AStaticMeshActor* A = GetWorld()->SpawnActor<AStaticMeshActor>(AtCell(Index,Z), FRotator::ZeroRotator);
	UStaticMeshComponent* Comp = A->GetStaticMeshComponent();
	Comp->SetMobility(EComponentMobility::Movable);
	Comp->SetCollisionEnabled(ECollisionEnabled::NoCollision);
	Comp->SetStaticMesh(Mesh);
	A->SetActorScale3D(Scale);
	if (Surface)
	{
		UMaterialInstanceDynamic* M = UMaterialInstanceDynamic::Create(Surface, A);
		M->SetVectorParameterValue(TEXT("Color"), Color);
		Comp->SetMaterial(0, M);
	}
	return A;
}

void ARelayMode::BeginPlay()
{
	Super::BeginPlay();
	UWorld* W = GetWorld();
	ADirectionalLight* Key = W->SpawnActor<ADirectionalLight>(FVector(0,0,900), FRotator(-57,-36,0));
	Key->GetLightComponent()->SetMobility(EComponentMobility::Movable);
	Key->GetLightComponent()->SetIntensity(5.5f);
	ADirectionalLight* Fill = W->SpawnActor<ADirectionalLight>(FVector(0,0,800), FRotator(-36,137,0));
	Fill->GetLightComponent()->SetMobility(EComponentMobility::Movable);
	Fill->GetLightComponent()->SetIntensity(1.8f);
	for (int32 I=0; I<Relay::W*Relay::H; ++I)
	{
		const char Tile = Relay::Cells[I];
		if (Tile=='~') continue;
		Place(Box, I, -13, FVector(1.06,1.06,.24), FLinearColor(.12f,.36f,.40f));
		if (Tile=='#') Place(Box, I, 32, FVector(.98,.98,.65), FLinearColor(.18f,.12f,.25f));
		if (Tile=='*') Gems.Add(Place(Cone, I, 38, FVector(.41,.41,.65), FLinearColor(1.f,.52f,.05f)));
		if (Tile=='E') Place(Post, I, 7, FVector(.9,.9,.15), FLinearColor(.08f,1.f,.6f));
	}
	Cell = Relay::Start;
	Pilot = Place(Ball, Cell, 42, FVector(.65), FLinearColor(1.f,.23f,.11f));
	ACameraActor* View = W->SpawnActor<ACameraActor>(FVector(-530,0,1640), FRotator(-72.1,0,0));
	View->GetCameraComponent()->SetProjectionMode(ECameraProjectionMode::Orthographic);
	View->GetCameraComponent()->SetOrthoWidth(FMath::Max(Relay::W*132.f, Relay::H*237.f));
	View->GetCameraComponent()->SetConstraintAspectRatio(true);
	View->GetCameraComponent()->SetAspectRatio(16.f/9.f);
	if (APlayerController* PC = W->GetFirstPlayerController())
	{
		PC->bAutoManageActiveCameraTarget = false;
		PC->SetViewTarget(View);
	}
}

bool ARelayMode::IsComplete() const { return Cell==Relay::Exit && Mask==Relay::All; }

void ARelayMode::UpdateBoard()
{
	if (Pilot) Pilot->SetActorLocation(AtCell(Cell,42.f));
	for (int32 I=0; I<Gems.Num(); ++I) Gems[I]->SetActorHiddenInGame((Mask & (1<<I))!=0);
}

void ARelayMode::Tick(float DeltaSeconds)
{
	Super::Tick(DeltaSeconds);
	Age += DeltaSeconds;
	if (!bSentCapture && Age>2.f && FParse::Param(FCommandLine::Get(), TEXT("SpecForgeCapture")))
	{
		FScreenshotRequest::RequestScreenshot(FPaths::ProjectSavedDir()/TEXT("SpecForge.png"),true,false);
		bSentCapture = true;
	}
	if (bSentCapture && !FScreenshotRequest::IsScreenshotRequested() && Age>2.5f)
	{
		FPlatformMisc::RequestExit(false);
		return;
	}
	APlayerController* PC = GetWorld()->GetFirstPlayerController();
	if (!PC || !Pilot) return;
	if (PC->WasInputKeyJustPressed(EKeys::R)) { History.Reset(); Cell=Relay::Start; Mask=0; UpdateBoard(); return; }
	if (PC->WasInputKeyJustPressed(EKeys::Z) && !History.IsEmpty())
	{
		const FIntPoint Previous=History.Pop();
		Cell=Previous.X; Mask=Previous.Y; UpdateBoard(); return;
	}
	if (IsComplete()) return;
	const FKey Arrows[] = {EKeys::Up,EKeys::Right,EKeys::Down,EKeys::Left};
	const FKey Letters[] = {EKeys::W,EKeys::D,EKeys::S,EKeys::A};
	for (int32 D=0; D<4; ++D)
	{
		if (!PC->WasInputKeyJustPressed(Arrows[D]) && !PC->WasInputKeyJustPressed(Letters[D])) continue;
		const Relay::Edge Move=Relay::Moves[Cell][D];
		if (Move.To!=Cell)
		{
			History.Emplace(Cell, Mask);
			Cell=Move.To; Mask|=Move.Mask; UpdateBoard();
		}
		break;
	}
}

void ARelayHUD::DrawHUD()
{
	Super::DrawHUD();
	if (ARelayMode* Mode=GetWorld()->GetAuthGameMode<ARelayMode>())
	{
		const FString Status = Mode->IsComplete() ? TEXT("RELAY COMPLETE  /  R to replay")
			: FString::Printf(TEXT("SHARDS  %d / %d     MOVES  %d     Arrows / WASD    Z Undo    R Restart"),
				int32(FMath::CountBits(uint64(Mode->Mask))),Relay::Count,Mode->History.Num());
		DrawText(Status, FLinearColor::White, 30.f, 28.f, nullptr, 1.5f);
	}
}
