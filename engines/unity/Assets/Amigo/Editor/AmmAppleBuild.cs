#if UNITY_EDITOR_OSX && (UNITY_IOS || UNITY_TVOS || UNITY_VISIONOS)
using System;
using System.IO;
using UnityEditor;
using UnityEditor.Callbacks;
using UnityEditor.iOS.Xcode;

namespace Amigo.Audio.Editor
{
    static class AmmAppleBuild
    {
        [PostProcessBuild]
        static void LinkSystemLibraries(BuildTarget target, string output)
        {
            if (target != BuildTarget.iOS && target != BuildTarget.tvOS && target != BuildTarget.VisionOS) return;
            string path = PBXProject.GetPBXProjectPath(output);
            if (!File.Exists(path)) {
                var projects = Directory.GetDirectories(output, "*.xcodeproj");
                if (projects.Length != 1) throw new InvalidOperationException("Cannot locate the Unity Xcode project");
                path = Path.Combine(projects[0], "project.pbxproj");
            }
            var project = new PBXProject();
            project.ReadFromFile(path);
            string framework = project.GetUnityFrameworkTargetGuid();
            project.AddFrameworkToProject(framework, "CoreFoundation.framework", false);
            project.AddFrameworkToProject(framework, "Security.framework", false);
            project.UpdateBuildProperty(framework, "OTHER_LDFLAGS", new[] { "-liconv", "-lresolv" }, Array.Empty<string>());
            project.WriteToFile(path);
        }
    }
}
#endif
