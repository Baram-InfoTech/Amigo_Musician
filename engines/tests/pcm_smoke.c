/* Run with examples/first-light.amm against the target's actual AMM library. */
#include "amm.h"
#include <math.h>
#include <stdio.h>
#include <stdlib.h>

int main(int argc, char **argv) {
    if (argc != 2) return 1;
    FILE *song = fopen(argv[1], "rb");
    if (!song || fseek(song, 0, SEEK_END)) return 2;
    long size = ftell(song);
    if (size <= 0 || fseek(song, 0, SEEK_SET)) return 3;
    unsigned char *bytes = malloc((size_t)size);
    if (!bytes || fread(bytes, 1, (size_t)size, song) != (size_t)size) return 4;
    fclose(song);
    AmmPlayer *player = amm_open(bytes, (size_t)size, 48000);
    free(bytes);
    if (!player || amm_end(player) <= 2.0) return 5;
    float samples[2048];
    float peak = 0;
    amm_play(player);
    amm_render(player, samples, 1024);
    for (size_t i = 0; i < 2048; ++i) {
        if (!isfinite(samples[i])) return 6;
        if (fabsf(samples[i]) > peak) peak = fabsf(samples[i]);
    }
    if (peak < 0.001f || amm_position(player) <= 0) return 7;
    amm_pause(player);
    amm_seek(player, 2);
    amm_render(player, samples, 1024);
    for (size_t i = 0; i < 2048; ++i) if (samples[i] != 0) return 8;
    if (amm_playing(player) || amm_position(player) != 2.0) return 9;
    amm_stop(player);
    if (amm_position(player) != 0) return 10;
    amm_free(player);
    printf("AMM PCM peak %.6f; pause, seek and stop passed\n", peak);
    return 0;
}
