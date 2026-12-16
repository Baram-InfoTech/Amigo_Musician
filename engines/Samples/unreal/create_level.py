"""Run once with UnrealEditor-Cmd -run=pythonscript on a fresh development install of the plugin."""
import unreal

levels = unreal.get_editor_subsystem(unreal.LevelEditorSubsystem)
path = "/AmigoAudio/Samples/DiscoShark"
if not levels.new_level(path):
    raise RuntimeError("Create this level in a fresh plugin staging directory")
world = unreal.get_editor_subsystem(unreal.UnrealEditorSubsystem).get_editor_world()
mode = unreal.load_class(None, "/Script/AmigoAudio.DiscoStageMode")
if not mode:
    raise RuntimeError("Compile the Disco Shark demo module first")
world.get_world_settings().set_editor_property("default_game_mode", mode)
if not levels.save_current_level():
    raise RuntimeError("Cannot save Disco Shark")
unreal.log("Disco stage saved")
