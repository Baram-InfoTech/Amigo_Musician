#include "amm.h"
#include <godot_cpp/classes/ref_counted.hpp>
#include <godot_cpp/core/class_db.hpp>
#include <godot_cpp/godot.hpp>
#include <godot_cpp/variant/array.hpp>
#include <godot_cpp/variant/dictionary.hpp>
#include <godot_cpp/variant/vector3.hpp>
#include <algorithm>
#include <vector>

using namespace godot;

static String text(AmmUtf8 s) {
    return s.size ? String::utf8(reinterpret_cast<const char *>(s.data), s.size) : String();
}

class AmmDecoder : public RefCounted {
    GDCLASS(AmmDecoder, RefCounted)
    AmmLibrary *library = amm_library_new();
    AmmPlayer *player = nullptr;
    std::vector<float> scratch;

protected:
    static void _bind_methods() {
        ClassDB::bind_method(D_METHOD("add_bank", "ami"), &AmmDecoder::add_bank);
        ClassDB::bind_method(D_METHOD("instrument_count"), &AmmDecoder::instrument_count);
        ClassDB::bind_method(D_METHOD("instrument_name", "index"), &AmmDecoder::instrument_name);
        ClassDB::bind_method(D_METHOD("instrument_hash", "index"), &AmmDecoder::instrument_hash);
        ClassDB::bind_method(D_METHOD("assign_instrument", "channel", "index"), &AmmDecoder::assign_instrument);
        ClassDB::bind_method(D_METHOD("load_bytes", "data", "mix_rate"), &AmmDecoder::load_bytes);
        ClassDB::bind_method(D_METHOD("play"), &AmmDecoder::play);
        ClassDB::bind_method(D_METHOD("pause"), &AmmDecoder::pause);
        ClassDB::bind_method(D_METHOD("stop"), &AmmDecoder::stop);
        ClassDB::bind_method(D_METHOD("seek", "beat"), &AmmDecoder::seek);
        ClassDB::bind_method(D_METHOD("set_volume", "percent"), &AmmDecoder::set_volume);
        ClassDB::bind_method(D_METHOD("position"), &AmmDecoder::position);
        ClassDB::bind_method(D_METHOD("end_beat"), &AmmDecoder::end_beat);
        ClassDB::bind_method(D_METHOD("is_playing"), &AmmDecoder::is_playing);
        ClassDB::bind_method(D_METHOD("get_song_info"), &AmmDecoder::get_song_info);
        ClassDB::bind_method(D_METHOD("get_song_seconds"), &AmmDecoder::get_song_seconds);
        ClassDB::bind_method(D_METHOD("get_current_lyrics"), &AmmDecoder::get_current_lyrics);
        ClassDB::bind_method(D_METHOD("get_lyrics_at", "seconds"), &AmmDecoder::get_lyrics_at);
        ClassDB::bind_method(D_METHOD("poll_event"), &AmmDecoder::poll_event);
        ClassDB::bind_method(D_METHOD("scene_count"), &AmmDecoder::scene_count);
        ClassDB::bind_method(D_METHOD("current_scene_index"), &AmmDecoder::current_scene_index);
        ClassDB::bind_method(D_METHOD("channel_count"), &AmmDecoder::channel_count);
        ClassDB::bind_method(D_METHOD("scene_name", "index"), &AmmDecoder::scene_name);
        ClassDB::bind_method(D_METHOD("channel_name", "index"), &AmmDecoder::channel_name);
        ClassDB::bind_method(D_METHOD("launch", "scene", "track", "grid"), &AmmDecoder::launch);
        ClassDB::bind_method(D_METHOD("stinger", "scene", "grid"), &AmmDecoder::stinger);
        ClassDB::bind_method(D_METHOD("channel_control", "track", "control", "value", "beats", "easing"), &AmmDecoder::channel_control);
        ClassDB::bind_method(D_METHOD("channel_xyz", "track", "xyz"), &AmmDecoder::channel_xyz);
        ClassDB::bind_method(D_METHOD("render", "frames"), &AmmDecoder::render);
    }
public:
    ~AmmDecoder() { amm_free(player); amm_library_free(library); }
    bool add_bank(const PackedByteArray &data) { return amm_library_add(library, data.ptr(), data.size()) != 0; }
    int instrument_count() const { return amm_library_count(library); }
    String instrument_name(int i) const { auto *s = amm_library_name(library, i); return s ? String::utf8(s) : String(); }
    String instrument_hash(int i) const { auto *s = amm_library_hash(library, i); return s ? String::utf8(s) : String(); }
    bool assign_instrument(int channel, int index) { return channel >= 0 && amm_library_assign(library, channel, index); }
    bool load_bytes(const PackedByteArray &data, int rate) {
        auto *next = amm_library_open(library, data.ptr(), data.size(), rate);
        if (!next) return false;
        amm_free(player);
        player = next;
        return true;
    }
    void play() { amm_play(player); }
    void pause() { amm_pause(player); }
    void stop() { amm_stop(player); }
    void seek(double beat) { amm_seek(player, beat); }
    void set_volume(int percent) { amm_volume(player, std::clamp(percent, 0, 200)); }
    double position() const { return amm_position(player); }
    double end_beat() const { return amm_end(player); }
    bool is_playing() const { return amm_playing(player); }
    double get_song_seconds() const { return amm_song_seconds(player); }
    Dictionary get_song_info() const {
        Dictionary result;
        AmmSongInfo info;
        if (amm_song_info(player, &info)) {
            result["title"] = text(info.title);
            result["composer"] = text(info.composer);
            result["description"] = text(info.description);
            result["lyrics"] = text(info.lyrics);
            result["cover_png"] = text(info.cover_png);
            result["initial_controls_json"] = text(info.initial_controls_json);
        }
        return result;
    }
    Dictionary get_lyrics_at(double seconds) const {
        Dictionary result;
        AmmLyricCue cue;
        if (!amm_lyrics_at(player, seconds, &cue)) return result;
        result["text"] = text(cue.text);
        result["start_seconds"] = cue.start_seconds;
        result["end_seconds"] = cue.end_seconds;
        Array lines;
        for (size_t i = 0; i < cue.line_count; ++i) {
            AmmLyricLine line;
            if (!amm_lyric_line_at(player, seconds, i, &line)) break;
            Dictionary row;
            row["sung"] = text(line.sung);
            row["remaining"] = text(line.remaining);
            row["enhanced"] = line.enhanced != 0;
            lines.append(row);
        }
        result["lines"] = lines;
        return result;
    }
    Dictionary get_current_lyrics() const { return get_lyrics_at(get_song_seconds()); }
    Dictionary poll_event() {
        Dictionary event;
        int32_t kind, index;
        double beat;
        if (amm_poll_event(player, &kind, &index, &beat)) {
            event["kind"] = kind;
            event["index"] = index;
            event["beat"] = beat;
        }
        return event;
    }
    int scene_count() const { return amm_scene_count(player); }
    int current_scene_index() const { return amm_scene_current(player); }
    int channel_count() const { return amm_channel_count(player); }
    String scene_name(int i) const {
        AmmUtf8 name{};
        return amm_scene_name(player, i, &name) ? text(name) : String();
    }
    String channel_name(int i) const {
        AmmUtf8 name{};
        return amm_channel_name(player, i, &name) ? text(name) : String();
    }
    bool launch(int scene, int track, double grid) { return amm_launch(player, scene, track, grid) != 0; }
    bool stinger(int scene, double grid) { return amm_stinger(player, scene, grid) != 0; }
    bool channel_control(int track, int control, float value, double beats, int easing) {
        return amm_channel_control(player, track, control, value, beats, easing) != 0;
    }
    bool channel_xyz(int track, Vector3 xyz) {
        return amm_channel_xyz(player, track, xyz.x, xyz.y, xyz.z) != 0;
    }
    PackedVector2Array render(int frames) {
        PackedVector2Array output;
        if (frames <= 0 || frames > 65536) return output;
        output.resize(frames);
        scratch.resize(2 * frames);
        amm_render(player, scratch.data(), frames);
        auto *dst = output.ptrw();
        for (int i = 0; i < frames; ++i) dst[i] = Vector2(scratch[2*i], scratch[2*i+1]);
        return output;
    }
};

extern "C" GDExtensionBool GDE_EXPORT amm_godot_init(
        GDExtensionInterfaceGetProcAddress get_proc, GDExtensionClassLibraryPtr library,
        GDExtensionInitialization *init) {
    GDExtensionBinding::InitObject binding(get_proc, library, init);
    binding.register_initializer([](ModuleInitializationLevel level) {
        if (level == MODULE_INITIALIZATION_LEVEL_SCENE) GDREGISTER_CLASS(AmmDecoder);
    });
    binding.set_minimum_library_initialization_level(MODULE_INITIALIZATION_LEVEL_SCENE);
    return binding.init();
}
