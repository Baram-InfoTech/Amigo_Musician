# Disco Shark · Amigo Audio / MIT
extends Control

const INK := Color("0b1220")
const PANEL := Color("142133")
const GRID := Color("293950")
const DIM := Color("a4b6cc")
const MINT := Color("57edc2")
const GOLD := Color("ffc06a")
const LANES := [MINT, Color("86abff"), GOLD, Color("ff8886"), Color("aa93ff")]
const MIXES := ["EXPLORE", "BATTLE", "ORIGINAL"]
const KEYS := [118, 234, 350, 466, 582]
const FRAME_COUNT := 44 * 48
const EDGE_BYTES := 78 * 40 * 2
var captions: ImageTexture
var edges: PackedByteArray
var deck := AmmAudioPlayer.new()
var data: PackedByteArray
var loaded := false
var repeat := true
var beat_light := -1
var volume := 80
var drag := 0
var zoom := 1.0
var origin := Vector2.ZERO

func _ready() -> void:
    add_child(deck)
    var folder := (get_script() as Script).resource_path.get_base_dir()
    var path := folder.path_join("DiscoShark")
    data = FileAccess.get_file_as_bytes(path+".bytes")
    edges = FileAccess.get_file_as_bytes(folder.path_join("DiscoLyrics.bytes"))
    var image := Image.new()
    if edges.size() <= EDGE_BYTES or image.load_png_from_buffer(edges.slice(EDGE_BYTES)) != OK:
        push_error("Cannot open DiscoLyrics.bytes")
        return
    captions = ImageTexture.create_from_image(image)
    loaded = data.size() >= FRAME_COUNT*128 and deck.decoder.add_bank(
        FileAccess.get_file_as_bytes(folder.path_join("ArcadeBand.ami"))) and deck.load_song(path+".amm")
    if not loaded:
        push_error("Cannot open Disco Shark")
        return
    deck.decoder.set_volume(volume)
    deck.play_song()

func _process(_dt: float) -> void:
    # 한 프레임 동안 여러 박을 지나더라도 마지막으로 들어온 박을 표시한다.
    if loaded:
        for _i in 64:
            var event := deck.poll_event()
            if event.is_empty(): break
            if event.kind == AmmAudioPlayer.StageEventKind.BEAT:
                beat_light = event.index % 4
    if loaded and repeat and not deck.decoder.is_playing() and deck.decoder.position() >= deck.decoder.end_beat()-0.001:
        deck.stop_song()
        deck.play_song()
    queue_redraw()

func _toggle() -> void:
    if deck.decoder.is_playing():
        deck.pause_song()
    else:
        if deck.decoder.position() >= deck.decoder.end_beat()-0.001:
            deck.stop_song()
        deck.play_song()

func _unhandled_key_input(e: InputEvent) -> void:
    if loaded and e is InputEventKey and e.pressed and not e.echo and e.keycode == KEY_SPACE:
        _toggle()
        get_viewport().set_input_as_handled()

# 앞의 네 트랙은 선율과 화음, 뒤의 다섯 트랙은 베이스와 타악기다.
# 곡을 바꾸지 않아도 게임 상태에 따라 한 마디에 걸쳐 비중을 바꿀 수 있다.
func _mix(mode: int) -> void:
    for track in deck.channel_count():
        var gain := 1.0
        if mode == 0 and track >= 4:
            gain = 0.20
        elif mode == 1 and track < 4:
            gain = 0.22
        deck.channel_control(track, AmmAudioPlayer.ChannelControl.GAIN, gain, 4.0,
            AmmAudioPlayer.StageCurve.EASE_IN_OUT)

func _gui_input(e: InputEvent) -> void:
    if not loaded or not e is InputEventMouse:
        return
    var p: Vector2 = (e.position-origin)/zoom
    if e is InputEventMouseButton and e.button_index == MOUSE_BUTTON_LEFT:
        drag = 0
        if not e.pressed:
            return
        for i in MIXES.size():
            if Rect2(300+116*i,10,108,42).has_point(p):
                _mix(i)
                return
        if Rect2(28,414,904,34).has_point(p):
            drag = 1
        elif Rect2(748,464,188,48).has_point(p):
            drag = 2
        for i in KEYS.size():
            if Rect2(KEYS[i],464,108,46).has_point(p):
                match i:
                    0: repeat = not repeat
                    1: deck.stop_song()
                    2: deck.seek_beat(maxf(0, deck.decoder.position()-4))
                    3: _toggle()
                    4: deck.seek_beat(minf(deck.decoder.end_beat(), deck.decoder.position()+4))
    if drag == 1:
        deck.seek_beat(clampf((p.x-32)/896,0,1)*deck.decoder.end_beat())
    elif drag == 2:
        volume = roundi(clampf((p.x-758)/170,0,1)*100)
        deck.decoder.set_volume(volume)

func _box(rect: Rect2, color: Color, radius := 10) -> void:
    var style := StyleBoxFlat.new()
    style.bg_color = color
    style.set_corner_radius_all(radius)
    draw_style_box(style,rect)

func _label(x: float, y: float, caption: String, tint: Color, font_size := 15, width := -1) -> void:
    var alignment := HORIZONTAL_ALIGNMENT_LEFT if width < 0 else HORIZONTAL_ALIGNMENT_CENTER
    draw_string(ThemeDB.fallback_font,Vector2(x,y),caption,alignment,width,font_size,tint)

func _draw() -> void:
    draw_rect(Rect2(Vector2.ZERO,size), INK)
    zoom = maxf(0.001,minf(size.x/960,size.y/540))
    origin = (size-Vector2(960,540)*zoom)*0.5
    draw_set_transform(origin,0,Vector2.ONE*zoom)
    if not loaded:
        _label(32,60,"Disco Shark  /  Missing AMI, AMM or visualization data",GOLD)
        return
    var beat: float = deck.decoder.position()
    var end: float = deck.decoder.end_beat()
    var running: bool = deck.decoder.is_playing()
    for i in 5:
        var h: int = [10,20,28,14,22][i]
        draw_rect(Rect2(32+i*6,31-h*0.5,3,h),MINT)
    _label(74,38,"AMIGO   /   AUDIO", Color.WHITE,19)
    for i in MIXES.size():
        var slot := Rect2(300+116*i,10,108,42)
        var hover := slot.has_point((get_local_mouse_position()-origin)/zoom)
        _box(slot,GRID if hover else PANEL,21)
        _label(slot.position.x,37,MIXES[i],Color.WHITE,15,108)
    for i in 4:
        draw_circle(Vector2(252+i*11,31),3,MINT if running and i==beat_light else GRID)
    draw_circle(Vector2(713,31),4,MINT if running else GOLD)
    _label(727,37,("PLAYING" if running else "PAUSED")+"     /     120 BPM",DIM)
    _box(Rect2(32,62,440,148),PANEL)
    _box(Rect2(488,62,440,148),PANEL)
    _box(Rect2(32,222,896,138),PANEL)
    _label(48,88,"WAVEFORM",DIM,13)
    _label(504,88,"SPECTRUM",DIM,13)
    # 24 fps / 120 BPM = 박당 12프레임. 데모의 실제 PCM으로 미리 계산한 값이다.
    var index := clampi(int(beat*12),0,FRAME_COUNT-1)*128
    for i in 96:
        var h := data[index+i]*0.19*volume/100+1
        draw_rect(Rect2(48+i*4.25,150-h,3,h*2),MINT)
    for i in 32:
        var h := data[index+96+i]*0.39*volume/100+2
        draw_rect(Rect2(504+i*12.75,194-h,9,h),GOLD.lerp(Color("ff7b79"),i/32.0))
    for i in 5:
        draw_rect(Rect2(48,241+25*i,864,1),GRID)
    for i in range(FRAME_COUNT*128,data.size()-2,3):
        var lane := data[i] & 7
        var step := (data[i] >> 3)*256 + data[i+1]
        if lane >= 5: continue
        var a := 480+(step*0.25-beat)*108
        var b := a+data[i+2]*27-3
        if b<=48 or a>=912: continue
        var ink: Color = Color.WHITE if a<=480 and b>=480 else LANES[lane]
        draw_rect(Rect2(maxf(a,48),237+25*lane,minf(912,b)-maxf(a,48),9),ink)
    draw_rect(Rect2(479,229,2,124),Color.WHITE)
    _label(32,405,"Disco Shark",Color.WHITE,26)
    _lyrics(deck.get_current_lyrics())
    _label(788,404,"%d:%02d   /   %d:%02d" % [int(beat/120),int(beat/2)%60,int(end/120),int(end/2)%60],DIM,18)
    draw_rect(Rect2(32,428,896,5),GRID)
    draw_rect(Rect2(32,428,896*beat/end,5),MINT)
    draw_circle(Vector2(32+896*beat/end,430),8,MINT)
    var names := ["LOOP","RESET","-4 BEATS","PAUSE" if running else "PLAY","+4 BEATS"]
    for i in KEYS.size():
        var rect := Rect2(KEYS[i],464,108,46)
        var lit := i==3 or (i==0 and repeat)
        var hover := rect.has_point((get_local_mouse_position()-origin)/zoom)
        _box(rect,MINT if lit else (GRID if hover else PANEL),22)
        _label(KEYS[i],493,names[i],INK if lit else Color.WHITE,15,108)
    _label(708,493,"VOL",DIM,14)
    draw_rect(Rect2(758,484,170,6),GRID)
    draw_rect(Rect2(758,484,volume*1.7,6),MINT)
    draw_circle(Vector2(758+volume*1.7,487),8,Color.WHITE)

# 현재 AMM의 노래한 글자 수를 활자 폭으로 바꿔 영어와 한글을 따로 칠한다.
func _lyrics(cue: Dictionary) -> void:
    var lines: Array = cue.get("lines", [])
    if lines.size() != 2: return
    for i in 2:
        var row := roundi(cue.start_seconds)-8+i
        if row < 0 or row >= 78: continue
        var count := mini(39, str(lines[i].sung).length())
        var cut := mini(960,edges.decode_u16((row*40+count)*2))
        var y := 366+i*24
        if cut > 0:
            draw_texture_rect_region(captions,Rect2(240,y,cut*0.5,24),
                Rect2(0,row*48,cut,48), MINT if i==0 else GOLD)
        if cut < 960:
            draw_texture_rect_region(captions,Rect2(240+cut*0.5,y,480-cut*0.5,24),
                Rect2(cut,row*48,960-cut,48), DIM)
