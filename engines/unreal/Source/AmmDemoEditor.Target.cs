using UnrealBuildTool;
public class AmmDemoEditorTarget : TargetRules
{
    public AmmDemoEditorTarget(TargetInfo Target) : base(Target)
    {
        Type = TargetType.Editor;
        DefaultBuildSettings = BuildSettingsVersion.Latest;
        IncludeOrderVersion = EngineIncludeOrderVersion.Latest;
        ExtraModuleNames.Add("AmmDemo");
    }
}
