// The Android audio thread owns the decoder between open and close.
#define _FILE_OFFSET_BITS 64
#include <fcntl.h>
#include <jni.h>
#include <math.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/stat.h>
#include <unistd.h>

typedef struct Mobile Mobile;
typedef int (*BankFd)(void *, const uint8_t *, size_t, const uint8_t *, size_t, bool);
// JNI 지역 참조는 동기식 open/seek 안에서만 유효하다.
typedef void (*Report)(void *, uint8_t);
typedef struct { JNIEnv *env; jobject value; jmethodID set; } Progress;
static Progress progress_for(JNIEnv *env, jobject value) {
    jmethodID method = value ? (*env)->GetMethodID(env, (*env)->GetObjectClass(env, value), "set", "(I)V") : NULL;
    return (Progress){env, value, method};
}
static void report(void *context, uint8_t percent) {
    Progress *progress = context;
    JNIEnv *env = progress->env;
    if (progress->set && !(*env)->ExceptionCheck(env))
        (*env)->CallVoidMethod(env, progress->value, progress->set, (jint)percent);
}
extern Mobile *mobile_open(const uint8_t *, size_t, const char *, void *, BankFd, void *, Report, bool *);
typedef struct { JNIEnv *env; jobject resolver; jmethodID method; } BankRequest;
static int bank_fd(void *ctx, const uint8_t *hint, size_t nh, const uint8_t *names, size_t nn, bool retry) {
    BankRequest *req = ctx;
    JNIEnv *env = req->env;
    if (nh > INT32_MAX || nn > INT32_MAX || (*env)->PushLocalFrame(env, 2) < 0) return -1;
    jbyteArray h = (*env)->NewByteArray(env, nh), n = (*env)->NewByteArray(env, nn);
    int fd = -1;
    if (h && n) {
        (*env)->SetByteArrayRegion(env, h, 0, nh, (const jbyte *)hint);
        (*env)->SetByteArrayRegion(env, n, 0, nn, (const jbyte *)names);
        fd = (*env)->CallIntMethod(env, req->resolver, req->method, h, n, (jboolean)retry);
    }
    (*env)->PopLocalFrame(env, NULL);
    return (*env)->ExceptionCheck(env) ? -1 : fd;
}
extern void mobile_free(Mobile *);
extern const uint8_t *mobile_metadata(const Mobile *, size_t *);
extern const uint8_t *mobile_title(const Mobile *, size_t *);
extern const uint8_t *mobile_lane_name(const Mobile *, size_t, size_t *);
extern double mobile_length(const Mobile *);
extern double mobile_position_for_seconds(const Mobile *, double);
extern void mobile_seek(Mobile *, double, void *, Report);
extern void mobile_play(Mobile *);
extern bool mobile_pause(Mobile *);
extern void mobile_prepare_cache(Mobile *, const char *);
extern void mobile_volume(Mobile *, uint8_t);
extern void mobile_output(Mobile *, uint16_t, uint32_t);
extern size_t mobile_render(Mobile *, float *, size_t, bool);
extern const float *mobile_frame(Mobile *, size_t *);

#define JNI_METHOD(name) Java_amigo_instrument_PlayerActivity_##name
#define SONG ((Mobile *)(intptr_t)handle)

JNIEXPORT jdouble JNICALL JNI_METHOD(positionForSeconds)(JNIEnv *env, jclass cls, jlong handle, jdouble seconds) {
    return mobile_position_for_seconds(SONG, seconds);
}

extern char *mobile_score_summary(int);
extern void mobile_free_text(char *);
JNIEXPORT jbyteArray JNICALL JNI_METHOD(scoreSummary)(JNIEnv *env, jclass cls, jint fd) {
    char *text = mobile_score_summary(fd);
    if (!text) return NULL;
    size_t n = strlen(text);
    jbyteArray result = n <= INT32_MAX ? (*env)->NewByteArray(env, (jsize)n) : NULL;
    if (result) (*env)->SetByteArrayRegion(env, result, 0, (jsize)n, (const jbyte *)text);
    mobile_free_text(text);
    return result;
}
JNIEXPORT jlong JNICALL JNI_METHOD(openSong)(JNIEnv *env, jclass cls, jstring path, jbyteArray display, jobject resolver, jobject value) {
    Progress progress = progress_for(env, value);
    jclass type = (*env)->GetObjectClass(env, resolver);
    BankRequest request = {env, resolver, (*env)->GetMethodID(env, type, "openBank", "([B[BZ)I")};
    if (!request.method) return 0;
    const char *name = (*env)->GetStringUTFChars(env, path, NULL);
    if (!name) return 0;
    int fd = open(name, O_RDONLY);
    (*env)->ReleaseStringUTFChars(env, path, name);
    if (fd < 0) return 0;
    struct stat st;
    void *data = MAP_FAILED;
    if (fstat(fd, &st) == 0 && st.st_size > 0 && (uintmax_t)st.st_size <= PTRDIFF_MAX)
        data = mmap(NULL, st.st_size, PROT_READ, MAP_PRIVATE, fd, 0);
    close(fd);
    if (data == MAP_FAILED) return 0;
    // Java supplies a NUL-terminated UTF-8 display name, independent of the temporary path.
    jbyte *filename = (*env)->GetByteArrayElements(env, display, NULL);
    bool newer_format = false;
    Mobile *s = filename ? mobile_open(data, st.st_size, (const char *)filename,&request,bank_fd,&progress,report,&newer_format) : NULL;
    if (filename) (*env)->ReleaseByteArrayElements(env, display, filename, JNI_ABORT);
    munmap(data, st.st_size);
    // 결과는 이번 요청에만 전달한다. 미리 읽는 곡과 직접 여는 곡 사이에 오류가 섞이지 않는다.
    if (newer_format && !(*env)->ExceptionCheck(env)) {
        jfieldID field = (*env)->GetFieldID(env, type, "newerFormat", "Z");
        if (field) (*env)->SetBooleanField(env, resolver, field, JNI_TRUE);
    }
    return (jlong)(intptr_t)s;
}
JNIEXPORT void JNICALL JNI_METHOD(closeSong)(JNIEnv *env, jclass cls, jlong handle) { mobile_free(SONG); }
JNIEXPORT jdouble JNICALL JNI_METHOD(length)(JNIEnv *env, jclass cls, jlong handle) {
    return mobile_length(SONG);
}
JNIEXPORT void JNICALL JNI_METHOD(seek)(JNIEnv *env, jclass cls, jlong handle, jdouble at, jobject value) {
    Progress progress = progress_for(env, value);
    mobile_seek(SONG, at, &progress, report);
}
JNIEXPORT void JNICALL JNI_METHOD(prepareCache)(JNIEnv *env, jclass cls, jlong handle, jstring directory) {
    const char *path = (*env)->GetStringUTFChars(env, directory, NULL);
    if (!path) return;
    mobile_prepare_cache(SONG, path);
    (*env)->ReleaseStringUTFChars(env, directory, path);
}
JNIEXPORT jboolean JNICALL JNI_METHOD(pauseSong)(JNIEnv *env, jclass cls, jlong handle) {
    return mobile_pause(SONG) ? JNI_TRUE : JNI_FALSE;
}
JNIEXPORT void JNICALL JNI_METHOD(startSong)(JNIEnv *env, jclass cls, jlong handle) { mobile_play(SONG); }
JNIEXPORT void JNICALL JNI_METHOD(setVolume)(JNIEnv *env, jclass cls, jlong handle, jint percent) {
    mobile_volume(SONG, (uint8_t)percent);
}
JNIEXPORT void JNICALL JNI_METHOD(setOutput)(JNIEnv *env, jclass cls, jlong handle, jint channels, jint rate) {
    mobile_output(SONG, channels, rate);
}
JNIEXPORT jbyteArray JNICALL JNI_METHOD(songTitle)(JNIEnv *env, jclass cls, jlong handle) {
    size_t n;
    const uint8_t *title = mobile_title(SONG, &n);
    jbyteArray result = (*env)->NewByteArray(env, n);
    if (result) (*env)->SetByteArrayRegion(env, result, 0, n, (const jbyte *)title);
    return result;
}
JNIEXPORT jbyteArray JNICALL JNI_METHOD(songMetadata)(JNIEnv *env, jclass cls, jlong handle) {
    size_t n;
    const uint8_t *data = mobile_metadata(SONG, &n);
    if (n > INT32_MAX) return NULL;
    jbyteArray result = (*env)->NewByteArray(env, (jsize)n);
    if (result) (*env)->SetByteArrayRegion(env, result, 0, (jsize)n, (const jbyte *)data);
    return result;
}
JNIEXPORT jfloatArray JNICALL JNI_METHOD(frame)(JNIEnv *env, jclass cls, jlong handle) {
    size_t n;
    const float *v = mobile_frame(SONG, &n);
    jfloatArray result = (*env)->NewFloatArray(env, n);
    if (result) (*env)->SetFloatArrayRegion(env, result, 0, n, v);
    return result;
}
JNIEXPORT jint JNICALL JNI_METHOD(render)(JNIEnv *env, jclass cls, jlong handle, jfloatArray pcm, jboolean repeat) {
    float block[512 * 8];
    int capacity = (*env)->GetArrayLength(env, pcm);
    int n = (int)mobile_render(SONG, block, capacity < 512 * 8 ? capacity : 512 * 8, repeat);
    if (n) (*env)->SetFloatArrayRegion(env, pcm, 0, n, block);
    return n;
}

JNIEXPORT jbyteArray JNICALL JNI_METHOD(laneName)(JNIEnv *env, jclass cls, jlong handle, jint index) {
    size_t n;
    const uint8_t *name = mobile_lane_name(SONG, index, &n);
    jbyteArray result = (*env)->NewByteArray(env, n);
    if (result) (*env)->SetByteArrayRegion(env, result, 0, n, (const jbyte *)name);
    return result;
}
