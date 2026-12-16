using UnrealBuildTool;
public class AmmDemo : ModuleRules
{
    public AmmDemo(ReadOnlyTargetRules Target) : base(Target)
    {
        PublicDependencyModuleNames.AddRange(new[] { "Core", "CoreUObject", "Engine", "InputCore", "AmigoAudio" });
    }
}
