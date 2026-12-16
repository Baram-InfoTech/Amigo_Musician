using UnrealBuildTool;
public class AmmDemoTarget : TargetRules
{
    public AmmDemoTarget(TargetInfo Target) : base(Target)
    {
        Type = TargetType.Game;
        DefaultBuildSettings = BuildSettingsVersion.Latest;
        IncludeOrderVersion = EngineIncludeOrderVersion.Latest;
        ExtraModuleNames.Add("AmmDemo");
    }
}
