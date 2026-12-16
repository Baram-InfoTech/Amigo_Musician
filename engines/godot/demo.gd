extends VBoxContainer

var speaker := AmmAudioPlayer.new()
var status := Label.new()

func _ready() -> void:
    add_child(speaker)
    add_child(status)
    var song := (get_script() as Script).resource_path.get_base_dir().path_join("first-light.amm")
    if not speaker.load_song(song):
        status.text = "Could not open first-light.amm"
        if "--smoke" in OS.get_cmdline_user_args(): get_tree().quit(1)
        return
    if "--smoke" in OS.get_cmdline_user_args():
        var decoder := speaker.decoder
        decoder.play()
        var peak := 0.0
        for frame in decoder.render(12000):
            peak = maxf(peak, absf(frame.x))
        decoder.pause()
        var paused := decoder.position()
        decoder.render(100)
        var valid := peak > 0.001 and paused > 0 and decoder.position() == paused
        decoder.seek(2)
        valid = valid and decoder.position() == 2
        print("AMM peak ", peak, " · beat ", paused)
        get_tree().quit(0 if valid else 1)
        return
    speaker.play_song()
    var buttons := HBoxContainer.new()
    add_child(buttons)
    for command in ["Play", "Pause", "Stop", "Beat 2"]:
        var button := Button.new()
        button.text = command
        buttons.add_child(button)
        button.pressed.connect(_command.bind(command))
    var volume := HSlider.new()
    volume.max_value = 200
    volume.value = 100
    volume.tooltip_text = "Volume"
    volume.value_changed.connect(func(v): speaker.decoder.set_volume(roundi(v)))
    add_child(volume)

func _command(command: String) -> void:
    match command:
        "Play": speaker.play_song()
        "Pause": speaker.pause_song()
        "Stop": speaker.stop_song()
        "Beat 2": speaker.seek_beat(2)

func _process(_delta: float) -> void:
    if not speaker.stream: return
    status.text = "First Light   ·   Beat %.2f / %.2f" % [speaker.decoder.position(), speaker.decoder.end_beat()]
