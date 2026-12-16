using UnrealBuildTool;
using System.IO;

public class AmigoAudio : ModuleRules
{
    public AmigoAudio(ReadOnlyTargetRules Target) : base(Target)
    {
        PublicDependencyModuleNames.AddRange(new[] { "Core", "CoreUObject", "Engine", "AudioMixer" });
        PrivateDependencyModuleNames.Add("Projects");
        // 배포본에 데모가 있을 때만 입력과 외부 음원을 스테이징한다.
        if (File.Exists(Path.Combine(PluginDirectory, "Content", "Samples", "DiscoShark.amm")))
        {
            PrivateDependencyModuleNames.Add("InputCore");
            foreach (var asset in new[] { "ArcadeBand.ami", "DiscoShark.amm", "DiscoShark.bytes", "DiscoLyrics.bytes" })
                RuntimeDependencies.Add("$(PluginDir)/Content/Samples/" + asset, StagedFileType.UFS);
        }
        string native = Path.Combine(PluginDirectory, "ThirdParty", "AMM");
        PrivateIncludePaths.Add(native);

        if (Target.Platform == UnrealTargetPlatform.Win64)
        {
            string arch = Target.Architecture == UnrealArch.Arm64 ? "arm64" :
                Target.Architecture == UnrealArch.X64 ? "x86_64" :
                throw new BuildException($"AmigoAudio has no Windows library for {Target.Architecture}");
            string dir = Path.Combine(native, "windows-" + arch);
            PublicAdditionalLibraries.Add(Path.Combine(dir, "amm_runtime.lib"));
            RuntimeDependencies.Add("$(TargetOutputDir)/amm_runtime.dll", Path.Combine(dir, "amm_runtime.dll"));
        }
        else if (Target.IsInPlatformGroup(UnrealPlatformGroup.Android))
        {
            // UBT filters these conventional directory names for each Android link.
            foreach (var arch in Target.Architectures.Architectures)
                PublicAdditionalLibraries.Add(Path.Combine(native, "Android", arch.ToString(), "libamm_runtime.a"));
            PublicSystemLibraries.AddRange(new[] { "dl", "log", "m", "unwind" });
        }
        else if (Target.IsInPlatformGroup(UnrealPlatformGroup.Unix))
        {
            string arch = Target.Architecture == UnrealArch.Arm64 ? "arm64" : "x86_64";
            PublicAdditionalLibraries.Add(Path.Combine(native, "linux-" + arch, "libamm_runtime.a"));
            PublicSystemLibraries.AddRange(new[] { "dl", "pthread", "m", "rt", "util" });
        }
        else if (Target.Platform == UnrealTargetPlatform.Mac || Target.IsInPlatformGroup(UnrealPlatformGroup.IOS))
        {
            string dir = "macos";
            if (Target.Platform != UnrealTargetPlatform.Mac)
            {
                bool sim = Target.Architecture == UnrealArch.IOSSimulator || Target.Architecture == UnrealArch.TVOSSimulator;
                dir = Path.Combine(Target.Platform.ToString().ToLowerInvariant(), sim ? "Simulator" : "Device");
            }
            PublicAdditionalLibraries.Add(Path.Combine(native, dir, "libamm_runtime.a"));
            PublicFrameworks.AddRange(new[] { "CoreFoundation", "Security" });
            PublicSystemLibraries.AddRange(new[] { "iconv", "resolv" });
        }
        else
            throw new BuildException($"AmigoAudio has no runtime for {Target.Platform}");
    }
}
