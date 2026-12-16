class_name AmmAudioPlayer
extends AudioStreamPlayer

var decoder := AmmDecoder.new()
var output: AudioStreamGeneratorPlayback

func load_song(path: String) -> bool:
    var generator := AudioStreamGenerator.new()
    generator.mix_rate = 48000
    generator.buffer_length = 0.10
    if not decoder.load_bytes(FileAccess.get_file_as_bytes(path), int(generator.mix_rate)):
        return false
    stop()
    playback_type = AudioServer.PLAYBACK_TYPE_STREAM
    stream = generator
    output = null
    return true

func play_song() -> void:
    if not stream: return
    decoder.play()
    if not playing:
        play()
        output = get_stream_playback()

func pause_song() -> void:
    decoder.pause()
    stop()
    output = null

func stop_song() -> void:
    decoder.stop()
    stop()
    output = null

func seek_beat(beat: float) -> void:
    var resume := decoder.is_playing()
    pause_song()
    decoder.seek(beat)
    if resume: play_song()

func get_song_info() -> Dictionary:
    return decoder.get_song_info()

func get_song_seconds() -> float:
    return decoder.get_song_seconds()

func get_current_lyrics() -> Dictionary:
    return decoder.get_current_lyrics()

func get_lyrics_at(seconds: float) -> Dictionary:
    return decoder.get_lyrics_at(seconds)

func _process(_delta: float) -> void:
    if not output: return
    var frames := output.get_frames_available()
    if frames > 0: output.push_buffer(decoder.render(frames))
