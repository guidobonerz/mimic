/*
 * mimicrec: the recorder library behind `mimic-record`.
 *
 * A small C layer over FFmpeg's libraries (libavformat, libavcodec,
 * libswscale; H.264 through libx264, AAC with FFmpeg's own encoder), built
 * into one DLL / shared object with the libraries linked in statically
 * (`tools/build-mimicrec.sh`). `mimic-record` loads it at run time; without
 * it the emulator runs as before and recording reports that it is missing.
 *
 * The picture comes in as RGBA frames of the output size, the sound as
 * interleaved signed 16-bit samples; everything about scaling and what to
 * record is decided on the Rust side.
 *
 * This file is the project's own. The library it is linked with is not:
 * FFmpeg with libx264 is under the GPL, so the built mimicrec library is
 * too. It is never committed.
 *
 * Sources: FFmpeg's API documentation (the headers' doc comments:
 * avformat.h, avcodec.h, swscale.h; doc/examples/mux.c for the order of
 * calls).
 */
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include <libavcodec/avcodec.h>
#include <libavformat/avformat.h>
#include <libavutil/avstring.h>
#include <libavutil/channel_layout.h>
#include <libavutil/opt.h>
#include <libswscale/swscale.h>

#if defined(MIMICREC_STATIC)
/* Linked into the program (the Rust crate's `static` feature). */
#define API
#elif defined(_WIN32)
#define API __declspec(dllexport)
#else
#define API __attribute__((visibility("default")))
#endif

/* The interface's version; `mimic-record` refuses another one. */
#define MIMICREC_VERSION 1

#define FLAG_VIDEO 1
#define FLAG_AUDIO 2

typedef struct MimicRec {
    AVFormatContext *fmt;
    AVCodecContext *venc, *aenc;
    AVStream *vst, *ast;
    struct SwsContext *sws;
    AVFrame *vframe, *aframe;
    AVPacket *pkt;
    int64_t vpts, apts;
    /* Sound waiting for a full encoder frame: interleaved, in frames. */
    int16_t *abuf;
    int abuf_len, abuf_cap;
    int channels;
} MimicRec;

static void set_err(char *err, int errlen, const char *what, int code)
{
    char msg[128] = "";
    if (!err || errlen <= 0)
        return;
    if (code < 0)
        av_strerror(code, msg, sizeof msg);
    snprintf(err, errlen, "%s%s%s", what, code < 0 ? ": " : "", msg);
}

/* The container by the file name's ending. */
static const char *container(const char *path)
{
    const char *dot = strrchr(path, '.');
    if (dot) {
        if (!av_strcasecmp(dot, ".mkv") || !av_strcasecmp(dot, ".mka"))
            return "matroska";
        if (!av_strcasecmp(dot, ".flv"))
            return "flv";
    }
    return "mp4"; /* .mp4, .m4a, .mov and anything else */
}

static void release(MimicRec *r)
{
    if (!r)
        return;
    if (r->fmt && r->fmt->pb)
        avio_closep(&r->fmt->pb);
    avcodec_free_context(&r->venc);
    avcodec_free_context(&r->aenc);
    if (r->fmt)
        avformat_free_context(r->fmt);
    sws_freeContext(r->sws);
    av_frame_free(&r->vframe);
    av_frame_free(&r->aframe);
    av_packet_free(&r->pkt);
    free(r->abuf);
    free(r);
}

/* Write what the encoder has ready. */
static int drain(MimicRec *r, AVCodecContext *enc, AVStream *st)
{
    for (;;) {
        int e = avcodec_receive_packet(enc, r->pkt);
        if (e == AVERROR(EAGAIN) || e == AVERROR_EOF)
            return 0;
        if (e < 0)
            return e;
        av_packet_rescale_ts(r->pkt, enc->time_base, st->time_base);
        r->pkt->stream_index = st->index;
        e = av_interleaved_write_frame(r->fmt, r->pkt);
        if (e < 0)
            return e;
    }
}

static int open_video(MimicRec *r, int width, int height, int fps_num, int fps_den, int crf)
{
    char num[16];
    int e;
    const AVCodec *codec = avcodec_find_encoder_by_name("libx264");
    if (!codec)
        return AVERROR_ENCODER_NOT_FOUND;
    r->vst = avformat_new_stream(r->fmt, NULL);
    r->venc = avcodec_alloc_context3(codec);
    if (!r->vst || !r->venc)
        return AVERROR(ENOMEM);
    r->venc->width = width;
    r->venc->height = height;
    r->venc->pix_fmt = AV_PIX_FMT_YUV420P;
    r->venc->time_base = (AVRational){fps_den, fps_num};
    r->venc->framerate = (AVRational){fps_num, fps_den};
    r->venc->gop_size = 2 * fps_num / fps_den;
    /* The matrix swscale converts with by default. */
    r->venc->colorspace = AVCOL_SPC_SMPTE170M;
    r->venc->color_range = AVCOL_RANGE_MPEG;
    if (r->fmt->oformat->flags & AVFMT_GLOBALHEADER)
        r->venc->flags |= AV_CODEC_FLAG_GLOBAL_HEADER;
    snprintf(num, sizeof num, "%d", crf);
    av_opt_set(r->venc->priv_data, "preset", "veryfast", 0);
    av_opt_set(r->venc->priv_data, "crf", num, 0);
    e = avcodec_open2(r->venc, codec, NULL);
    if (e < 0)
        return e;
    e = avcodec_parameters_from_context(r->vst->codecpar, r->venc);
    if (e < 0)
        return e;
    r->vst->time_base = r->venc->time_base;
    r->vst->avg_frame_rate = r->venc->framerate;

    r->vframe = av_frame_alloc();
    if (!r->vframe)
        return AVERROR(ENOMEM);
    r->vframe->format = AV_PIX_FMT_YUV420P;
    r->vframe->width = width;
    r->vframe->height = height;
    e = av_frame_get_buffer(r->vframe, 0);
    if (e < 0)
        return e;
    r->sws = sws_getContext(width, height, AV_PIX_FMT_RGBA, width, height, AV_PIX_FMT_YUV420P,
                            SWS_BILINEAR, NULL, NULL, NULL);
    return r->sws ? 0 : AVERROR(ENOMEM);
}

static int open_audio(MimicRec *r, int sample_rate, int channels)
{
    int e;
    const AVCodec *codec = avcodec_find_encoder(AV_CODEC_ID_AAC);
    if (!codec)
        return AVERROR_ENCODER_NOT_FOUND;
    r->ast = avformat_new_stream(r->fmt, NULL);
    r->aenc = avcodec_alloc_context3(codec);
    if (!r->ast || !r->aenc)
        return AVERROR(ENOMEM);
    r->aenc->sample_fmt = AV_SAMPLE_FMT_FLTP;
    r->aenc->sample_rate = sample_rate;
    r->aenc->bit_rate = 96000 * channels;
    r->aenc->time_base = (AVRational){1, sample_rate};
    av_channel_layout_default(&r->aenc->ch_layout, channels);
    if (r->fmt->oformat->flags & AVFMT_GLOBALHEADER)
        r->aenc->flags |= AV_CODEC_FLAG_GLOBAL_HEADER;
    e = avcodec_open2(r->aenc, codec, NULL);
    if (e < 0)
        return e;
    e = avcodec_parameters_from_context(r->ast->codecpar, r->aenc);
    if (e < 0)
        return e;
    r->ast->time_base = r->aenc->time_base;
    r->channels = channels;

    r->aframe = av_frame_alloc();
    if (!r->aframe)
        return AVERROR(ENOMEM);
    r->aframe->format = AV_SAMPLE_FMT_FLTP;
    r->aframe->sample_rate = sample_rate;
    r->aframe->nb_samples = r->aenc->frame_size;
    e = av_channel_layout_copy(&r->aframe->ch_layout, &r->aenc->ch_layout);
    if (e < 0)
        return e;
    return av_frame_get_buffer(r->aframe, 0);
}

API int mimicrec_version(void)
{
    return MIMICREC_VERSION;
}

/*
 * Begin a recording into `path` (UTF-8; the container by its ending: .mp4,
 * .m4a, .mkv, .mka, .flv). `flags`: 1 a picture of width x height (both
 * even) at fps_num/fps_den frames a second, H.264 with quality `crf` (0 the
 * best, 51 the worst; 18 looks lossless); 2 sound of `channels` channels at
 * `sample_rate`, AAC. Returns NULL and a message in `err` when it fails.
 */
API MimicRec *mimicrec_open(const char *path, int flags, int width, int height, int fps_num,
                            int fps_den, int crf, int sample_rate, int channels, char *err,
                            int errlen)
{
    int e;
    MimicRec *r;
    if (!path || !(flags & (FLAG_VIDEO | FLAG_AUDIO))) {
        set_err(err, errlen, "nothing to record", 0);
        return NULL;
    }
    if ((flags & FLAG_VIDEO) &&
        (width <= 0 || height <= 0 || (width & 1) || (height & 1) || fps_num <= 0 || fps_den <= 0)) {
        set_err(err, errlen, "bad picture size or frame rate", 0);
        return NULL;
    }
    if ((flags & FLAG_AUDIO) && (sample_rate <= 0 || channels < 1 || channels > 2)) {
        set_err(err, errlen, "bad sound format", 0);
        return NULL;
    }
    av_log_set_level(AV_LOG_ERROR);
    r = calloc(1, sizeof *r);
    if (!r) {
        set_err(err, errlen, "out of memory", 0);
        return NULL;
    }
    e = avformat_alloc_output_context2(&r->fmt, NULL, container(path), path);
    if (e < 0 || !r->fmt) {
        set_err(err, errlen, "container", e);
        release(r);
        return NULL;
    }
    r->pkt = av_packet_alloc();
    if (!r->pkt) {
        set_err(err, errlen, "out of memory", 0);
        release(r);
        return NULL;
    }
    if (flags & FLAG_VIDEO) {
        e = open_video(r, width, height, fps_num, fps_den, crf);
        if (e < 0) {
            set_err(err, errlen, "H.264 encoder", e);
            release(r);
            return NULL;
        }
    }
    if (flags & FLAG_AUDIO) {
        e = open_audio(r, sample_rate, channels);
        if (e < 0) {
            set_err(err, errlen, "AAC encoder", e);
            release(r);
            return NULL;
        }
    }
    e = avio_open(&r->fmt->pb, path, AVIO_FLAG_WRITE);
    if (e < 0) {
        set_err(err, errlen, "cannot write the file", e);
        release(r);
        return NULL;
    }
    e = avformat_write_header(r->fmt, NULL);
    if (e < 0) {
        set_err(err, errlen, "file header", e);
        release(r);
        return NULL;
    }
    return r;
}

/* One picture: RGBA rows of `stride` bytes, the size given at open. */
API int mimicrec_video(MimicRec *r, const uint8_t *rgba, int stride)
{
    const uint8_t *src[4] = {rgba, NULL, NULL, NULL};
    int strides[4] = {stride, 0, 0, 0};
    int e;
    if (!r || !r->venc || !rgba)
        return -1;
    e = av_frame_make_writable(r->vframe);
    if (e < 0)
        return e;
    sws_scale(r->sws, src, strides, 0, r->venc->height, r->vframe->data, r->vframe->linesize);
    r->vframe->pts = r->vpts++;
    e = avcodec_send_frame(r->venc, r->vframe);
    if (e < 0)
        return e;
    return drain(r, r->venc, r->vst);
}

/* Encode `n` frames from the front of the waiting sound. */
static int encode_audio(MimicRec *r, int n)
{
    int e, c, i;
    e = av_frame_make_writable(r->aframe);
    if (e < 0)
        return e;
    r->aframe->nb_samples = n;
    for (c = 0; c < r->channels; c++) {
        float *dst = (float *)r->aframe->data[c];
        for (i = 0; i < n; i++)
            dst[i] = r->abuf[i * r->channels + c] / 32768.0f;
    }
    r->aframe->pts = r->apts;
    r->apts += n;
    r->abuf_len -= n;
    memmove(r->abuf, r->abuf + (size_t)n * r->channels,
            (size_t)r->abuf_len * r->channels * sizeof(int16_t));
    e = avcodec_send_frame(r->aenc, r->aframe);
    if (e < 0)
        return e;
    return drain(r, r->aenc, r->ast);
}

/* Sound: `frames` frames of interleaved signed 16-bit samples. */
API int mimicrec_audio(MimicRec *r, const int16_t *samples, int frames)
{
    int e;
    if (!r || !r->aenc || (!samples && frames > 0) || frames < 0)
        return -1;
    if (r->abuf_len + frames > r->abuf_cap) {
        int cap = (r->abuf_len + frames) * 2;
        int16_t *p = realloc(r->abuf, (size_t)cap * r->channels * sizeof(int16_t));
        if (!p)
            return AVERROR(ENOMEM);
        r->abuf = p;
        r->abuf_cap = cap;
    }
    memcpy(r->abuf + (size_t)r->abuf_len * r->channels, samples,
           (size_t)frames * r->channels * sizeof(int16_t));
    r->abuf_len += frames;
    while (r->abuf_len >= r->aenc->frame_size) {
        e = encode_audio(r, r->aenc->frame_size);
        if (e < 0)
            return e;
    }
    return 0;
}

/* Finish the file and free everything; `r` is gone afterwards. */
API int mimicrec_close(MimicRec *r, char *err, int errlen)
{
    int e = 0, f;
    if (!r)
        return -1;
    if (r->aenc) {
        if (r->abuf_len > 0)
            e = encode_audio(r, r->abuf_len);
        f = avcodec_send_frame(r->aenc, NULL);
        if (f >= 0)
            f = drain(r, r->aenc, r->ast);
        if (e >= 0)
            e = f;
    }
    if (r->venc) {
        f = avcodec_send_frame(r->venc, NULL);
        if (f >= 0)
            f = drain(r, r->venc, r->vst);
        if (e >= 0)
            e = f;
    }
    f = av_write_trailer(r->fmt);
    if (e >= 0)
        e = f;
    if (e < 0)
        set_err(err, errlen, "finishing the file", e);
    release(r);
    return e < 0 ? e : 0;
}
