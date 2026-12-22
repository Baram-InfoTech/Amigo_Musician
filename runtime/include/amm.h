#pragma once
#include <stddef.h>
#include <stdint.h>
#ifdef __cplusplus
extern "C" {
#endif
/* Accepts AMM or metrical Standard MIDI Files (types 0 and 1).
   Bytes are borrowed only during open. NULL means invalid file or sample rate.
   Serialize operations on each handle. Seek/position/end are measured in beats. */
typedef struct AmmPlayer AmmPlayer;
AmmPlayer *amm_open(const uint8_t *bytes, size_t size, uint32_t sample_rate);
typedef struct AmmLibrary AmmLibrary;
AmmLibrary *amm_library_new(void);
void amm_library_free(AmmLibrary *library);
int32_t amm_library_add(AmmLibrary *library, const uint8_t *ami, size_t size);
size_t amm_library_count(const AmmLibrary *library);
/* Borrowed UTF-8 strings, valid until the library is freed. */
const char *amm_library_name(const AmmLibrary *library, size_t index);
const char *amm_library_hash(const AmmLibrary *library, size_t index);
/* Zero-based channel and loaded instrument index. -1 restores automatic matching.
   Applies on the next linked song open; an opened player owns its sample references. */
int32_t amm_library_assign(AmmLibrary *library, size_t channel, int32_t index);
AmmPlayer *amm_library_open(const AmmLibrary *library, const uint8_t *song, size_t size, uint32_t sample_rate);
void amm_free(AmmPlayer *);
void amm_play(AmmPlayer *);
void amm_pause(AmmPlayer *);
void amm_stop(AmmPlayer *);
void amm_seek(AmmPlayer *, double beat);
void amm_volume(AmmPlayer *, uint8_t percent);
/* Voices: negative = adaptive, 0 = unlimited (default), positive = fixed budget.
   Threads include the calling thread. 0 selects automatic scheduling. */
void amm_set_engine(AmmPlayer *, int32_t voices, uint32_t threads);
double amm_position(const AmmPlayer *);
double amm_end(const AmmPlayer *);
int32_t amm_playing(const AmmPlayer *);
/* Non-owning UTF-8 slices (length in bytes, can contain NUL). Copy before freeing
   the player and serialize queries with render/seek, like all handle operations. */
typedef struct { const uint8_t *data; size_t size; } AmmUtf8;
/* Serialized access like amm_render. UTF8 views are borrowed until amm_free.
   Indices are zero based. Grid in beats: 0 immediate, -1 clip end.
   -1 track = all tracks; -1 scene = stop. Commands return 1 on acceptance. */
int32_t amm_channel_count(const AmmPlayer*);
int32_t amm_scene_count(const AmmPlayer*);
int32_t amm_scene_current(const AmmPlayer*);
int32_t amm_scene_name(const AmmPlayer*, int32_t scene, AmmUtf8 *out);
int32_t amm_channel_name(const AmmPlayer*, int32_t track, AmmUtf8 *out);
int32_t amm_launch(AmmPlayer*, int32_t scene, int32_t track, double grid);
int32_t amm_stinger(AmmPlayer*, int32_t scene, double grid);
int32_t amm_channel_xyz(AmmPlayer*,int32_t track,float x,float y,float z);
/* Poll rendered events, 0 beat, 1 four-beat bar, 2 scene (-1 stop). */
int32_t amm_poll_event(AmmPlayer*, int32_t *kind, int32_t *index, double *beat);
/* 0 gain, 1 balance, 2 mute, 3 solo, 4 intensity, 5 reset, 6 brightness,
   7 stage BPM, 8 stage instrument, 9 mid EQ dB, 10 ratio, 11 wet,
   12 send, 13 technique, 14..16 XYZ. Curves follow Easing::ALL (0..9). */
int32_t amm_channel_control(AmmPlayer*, int32_t track,int32_t control,float value,double beats,int32_t easing);
typedef struct {
    AmmUtf8 title, composer, description, lyrics, cover_png, initial_controls_json;
} AmmSongInfo;
typedef struct {
    AmmUtf8 text;
    double start_seconds, end_seconds;
    size_t line_count;
} AmmLyricCue;
typedef struct { AmmUtf8 sung, remaining; int32_t enhanced; } AmmLyricLine;
int32_t amm_song_info(const AmmPlayer *, AmmSongInfo *out);
/* Score seconds follow tempo and the rendered playhead, including backward jumps.
   A query never seeks. Returns 0 for no cue, invalid time/row/handle or NULL out.
   A timed blank cue returns 1 with empty text. The last cue holds at song end. */
double amm_song_seconds(const AmmPlayer *);
int32_t amm_lyrics_at(const AmmPlayer *, double score_seconds, AmmLyricCue *out);
int32_t amm_lyric_line_at(const AmmPlayer *, double score_seconds, size_t row, AmmLyricLine *out);
/* Writes frames * 2 interleaved L/R floats, including silence when paused. */
void amm_render(AmmPlayer *, float *stereo, size_t frames);
#ifdef __cplusplus
}
#endif
