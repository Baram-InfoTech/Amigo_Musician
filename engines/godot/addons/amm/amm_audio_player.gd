class_name AmmAudioPlayer
extends AudioStreamPlayer

enum StageEventKind { BEAT, BAR, SCENE }
enum ChannelControl {
    GAIN, BALANCE, MUTE, SOLO, INTENSITY, RESET, BRIGHTNESS, TEMPO, INSTRUMENT,
    EQ_GAIN, COMPRESSOR_RATIO, DELAY_MIX, FIRST_SEND, ARTICULATION, POSITION_X, POSITION_Y, POSITION_Z
}
enum StageCurve { LINEAR, EASE, EASE_IN, EASE_OUT, EASE_IN_OUT, SPRING, ELASTIC, BOUNCE, BACK, JUMP }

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

# 이벤트를 한 개 소비한다. 대기 중인 이벤트가 없으면 빈 사전을 반환한다.
func poll_event() -> Dictionary:
    return decoder.poll_event()

func scene_count() -> int:
    return decoder.scene_count()

func current_scene_index() -> int:
    return decoder.current_scene_index()

func channel_count() -> int:
    return decoder.channel_count()

func scene_name(index: int) -> String:
    return decoder.scene_name(index)

func channel_name(index: int) -> String:
    return decoder.channel_name(index)

# 렌더된 PCM 뒤의 실행 시점을 엔진이 예약한다. 화면의 경과 시간으로 다시 양자화하지 않는다.
func launch(scene: int, track: int = -1, grid: float = 4.0) -> bool:
    return decoder.launch(scene, track, grid)

func set_music_state(state_name: String, grid: float = 4.0) -> bool:
    for i in scene_count():
        if scene_name(i) == state_name:
            return launch(i, -1, grid)
    return false

func stinger(scene: int, grid: float = 0.0) -> bool:
    return decoder.stinger(scene, grid)

func channel_control(track: int, control: ChannelControl, value: float, beats: float = 0.0, easing: StageCurve = StageCurve.LINEAR) -> bool:
    return decoder.channel_control(track, control, value, beats, easing)

func channel_xyz(track: int, xyz: Vector3) -> bool:
    return decoder.channel_xyz(track, xyz)

func _process(_delta: float) -> void:
    if not output: return
    var frames := output.get_frames_available()
    if frames > 0: output.push_buffer(decoder.render(frames))
