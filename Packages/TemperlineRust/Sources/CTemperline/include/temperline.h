// SPDX-License-Identifier: AGPL-3.0-only

#pragma once

#include <stdarg.h>
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <stdlib.h>

#define TL_ABI_VERSION 2

#define TL_SCAN_TOP_FIRST 0

#define TL_SCAN_BOTTOM_FIRST 1

#define TL_SCAN_PROGRESSIVE 2

#define TL_DETAIL_OFF 0

#define TL_DETAIL_NATURAL 1

#define TL_DETAIL_CRISP 2

#define TL_COLOUR_TABLE_CELLS 35937

#define TL_OK 0

#define TL_END 1

#define TL_NOT_STANDARD_DEFINITION 2

#define TL_UNREADABLE 3

#define TL_COPY_PROTECTED 4

#define TL_UNSUPPORTED_CONFIGURATION 5

#define TL_INVALID_FRAME 6

#define TL_ALLOCATION_FAILED 7

#define TL_RENDER_FAILED 8

#define TL_INVALID_ARGUMENT 9

#define TL_PANIC 10

#define TL_CHANGE_BLACKS 0

#define TL_CHANGE_HIGHLIGHTS 1

#define TL_CHANGE_SHADOWS 2

#define TL_CHANGE_CONTRAST 3

#define TL_CHANGE_COLOUR 4

#define TL_CHANGE_WARMTH 5

#define TL_CHANGE_GREEN_TINT 6

#define TL_CHANGE_MAGENTA_TINT 7

#define TL_CHANGES_MAXIMUM 8

#define TL_SHAPE_FOUR_BY_THREE 1

#define TL_SHAPE_SIXTEEN_BY_NINE 2

#define TL_SCAN_SOURCE_STREAM 0

#define TL_SCAN_SOURCE_CONTENT 1

#define TL_SCAN_SOURCE_USER 2

#define TL_AUDIO_NONE 0

#define TL_AUDIO_AC3 1

#define TL_AUDIO_MPEG_LAYER2 2

#define TL_AUDIO_LPCM 3

#define TL_MAXIMUM_PARTS 4096

#define TL_FIELD_ORDER_AUTOMATIC 0

#define TL_FIELD_ORDER_TOP_FIRST 1

#define TL_FIELD_ORDER_BOTTOM_FIRST 2

#define TL_SHAPE_AUTOMATIC 0

#define TL_CODEC_HEVC 0

#define TL_CODEC_H264 1

#define TL_SIZE_ORIGINAL 0

#define TL_SIZE_HD720 1

#define TL_SIZE_HD1080 2

#define TL_MISMATCHED_PARTS 11

#define TL_UNSUPPORTED_FILM_CADENCE 12

#define TL_NO_FRAMES 13

#define TL_CANCELLED 14

#define TL_VERIFICATION_FAILED 15

#define TL_WRITE_FAILED 16

#define TL_DISK_FULL 17

#define TL_READ_FAILED 18

#define TL_ENCODE_FAILED 19

#define TL_OUTPUT_EXISTS 20

#define TL_READ_ERROR SIZE_MAX

#define TL_SIDE_BEFORE 0

#define TL_SIDE_AFTER 1

typedef struct TlAnalysis TlAnalysis;

typedef struct TlControl TlControl;

typedef struct TlEngine TlEngine;

typedef struct TlMotion TlMotion;

typedef struct TlPlayer TlPlayer;

typedef struct TlRecording TlRecording;

typedef struct TlSceneHints TlSceneHints;

typedef struct TlVideoReader TlVideoReader;

typedef struct TlConfiguration {
  size_t source_width;
  size_t source_height;
  size_t output_width;
  size_t output_height;
  uint32_t scan;
  uint32_t detail;
  bool ten_bit;
  bool draft;
  bool remaster;
} TlConfiguration;

typedef struct TlTime {
  int64_t numerator;
  int64_t denominator;
} TlTime;

typedef bool (*TlColourProvider)(void*, struct TlTime, float*, size_t);

typedef struct TlCorrection {
  float x;
  float y;
  float angle;
  float zoom;
} TlCorrection;

typedef bool (*TlCorrectionProvider)(void*, struct TlTime, struct TlCorrection*);

typedef struct TlFrameInput {
  const uint8_t *luma;
  const uint8_t *cb;
  const uint8_t *cr;
  size_t width;
  size_t height;
  int64_t time_numerator;
  int64_t time_denominator;
} TlFrameInput;

typedef size_t (*TlReadAt)(void*, uint64_t, uint8_t*, size_t);

typedef void (*TlRelease)(void*);

typedef struct TlVideoInfo {
  size_t width;
  size_t height;
  size_t chroma_width;
  size_t chroma_height;
  int64_t time_numerator;
  int64_t time_denominator;
  bool top_field_first;
  bool repeat_first_field;
  bool is_progressive;
  bool is_damaged;
} TlVideoInfo;

typedef struct TlSource {
  void *context;
  uint64_t length;
  TlReadAt read;
  TlRelease release;
} TlSource;

typedef struct TlClipInfo {
  size_t width;
  size_t height;
  struct TlTime frame_rate;
  struct TlTime duration;
  uint32_t shape;
  uint32_t scan;
  uint32_t scan_source;
  uint32_t audio_codec;
  uint32_t audio_sample_rate;
  uint16_t audio_channels;
  uint16_t audio_bits_per_sample;
  bool uses_repeat_first_field;
} TlClipInfo;

typedef void (*TlSceneHintProvider)(void*, const struct TlFrameInput*, size_t, struct TlSceneHints*);

typedef struct TlColourChange {
  uint32_t kind;
  double percent;
} TlColourChange;

typedef struct TlClipSettings {
  uint32_t field_order;
  uint32_t shape;
  double amount;
  double brightness;
  double contrast;
  double warmth;
  double colour;
  double trim_start;
  double trim_end;
  double stabilisation;
  bool has_trim_start;
  bool has_trim_end;
  bool has_stabilisation;
  bool auto_colour;
  bool remaster;
} TlClipSettings;

typedef struct TlOutputSettings {
  uint32_t codec;
  uint32_t size;
  uint32_t detail;
} TlOutputSettings;

typedef struct TlConversionRequest {
  struct TlClipSettings clip;
  struct TlOutputSettings output;
  const char *path;
  int64_t recorded_at_unix_seconds;
  uint32_t sample_seconds;
  bool has_recorded_at;
  bool has_sample_seconds;
} TlConversionRequest;

typedef struct TlProgress {
  uint64_t frames_done;
  uint64_t frames_total;
  const uint8_t *luma;
  size_t luma_length;
  const uint8_t *chroma;
  size_t chroma_length;
  size_t width;
  size_t height;
  struct TlTime time;
  bool ten_bit;
} TlProgress;

typedef void (*TlProgressCallback)(void*, const struct TlProgress*);

typedef struct TlConversionResult {
  uint64_t frames;
  uint64_t expected_frames;
  struct TlTime duration;
  uint32_t codec;
  uint16_t audio_channels;
  bool ten_bit;
  bool hardware;
  bool repaired_damage;
} TlConversionResult;

typedef struct TlPlayerChange {
  bool rebuilt;
  bool needs_motion;
} TlPlayerChange;

typedef struct TlPlayerFrame {
  size_t width;
  size_t height;
  struct TlTime time;
} TlPlayerFrame;

typedef struct TlAudioPacket {
  const uint8_t *data;
  size_t length;
  struct TlTime time;
  struct TlTime duration;
  size_t samples;
  uint32_t codec;
  uint32_t sample_rate;
  uint16_t channels;
  uint16_t bits_per_sample;
} TlAudioPacket;

uint32_t tl_abi_version(void);

int32_t tl_engine_create(const struct TlConfiguration *configuration, struct TlEngine **out);

int32_t tl_engine_set_colour(struct TlEngine *engine,
                             void *context,
                             TlColourProvider provider,
                             void (*release)(void*));

int32_t tl_engine_set_stabilisation(struct TlEngine *engine,
                                    void *context,
                                    TlCorrectionProvider provider,
                                    void (*release)(void*));

int32_t tl_engine_set_noise(struct TlEngine *engine, float level);

int32_t tl_engine_process(struct TlEngine *engine,
                          const struct TlFrameInput *input,
                          struct TlTime frame_period,
                          bool has_limit,
                          struct TlTime limit);

int32_t tl_engine_finish(struct TlEngine *engine, bool has_limit, struct TlTime limit);

int32_t tl_engine_reset(struct TlEngine *engine);

int32_t tl_engine_render_original(struct TlEngine *engine, const struct TlFrameInput *input);

int32_t tl_engine_render_last_again(struct TlEngine *engine);

size_t tl_engine_frame_count(const struct TlEngine *engine);

int32_t tl_engine_copy_frame(const struct TlEngine *engine,
                             size_t index,
                             struct TlTime *time,
                             uint8_t *luma,
                             size_t luma_stride,
                             uint8_t *chroma,
                             size_t chroma_stride);

void tl_engine_destroy(struct TlEngine *engine);

int32_t tl_video_open(void *context,
                      uint64_t length,
                      TlReadAt read,
                      TlRelease release,
                      uint64_t position,
                      bool has_origin,
                      int64_t origin,
                      struct TlVideoReader **out);

int32_t tl_video_next(struct TlVideoReader *reader, struct TlVideoInfo *info);

int32_t tl_video_copy(const struct TlVideoReader *reader,
                      uint8_t *luma,
                      size_t luma_length,
                      uint8_t *cb,
                      uint8_t *cr,
                      size_t chroma_length);

void tl_video_close(struct TlVideoReader *reader);

const char *tl_last_error_message(void);

struct TlControl *tl_control_create(void);

int32_t tl_control_pause(const struct TlControl *control);

int32_t tl_control_resume(const struct TlControl *control);

int32_t tl_control_cancel(const struct TlControl *control);

void tl_control_destroy(struct TlControl *control);

int32_t tl_probe(const struct TlSource *source, struct TlClipInfo *out);

int32_t tl_recording_open(const struct TlSource *sources, size_t count, struct TlRecording **out);

int32_t tl_recording_info(const struct TlRecording *recording, struct TlClipInfo *out);

void tl_recording_close(struct TlRecording *recording);

int32_t tl_scene_hints_add_label(struct TlSceneHints *hints, const char *label);

int32_t tl_scene_hints_set_faces(struct TlSceneHints *hints,
                                 size_t face_count,
                                 bool has_skin_tint,
                                 float skin_cb,
                                 float skin_cr);

int32_t tl_analyse(const struct TlRecording *recording,
                   const struct TlControl *control,
                   void *context,
                   TlSceneHintProvider provider,
                   struct TlAnalysis **out);

size_t tl_analysis_encode(const struct TlAnalysis *analysis, uint8_t *buffer, size_t capacity);

int32_t tl_analysis_decode(const uint8_t *bytes, size_t length, struct TlAnalysis **out);

int32_t tl_analysis_info(const struct TlAnalysis *analysis,
                         struct TlClipInfo *info,
                         double *confidence);

uint32_t tl_analysis_reason(const struct TlAnalysis *analysis);

size_t tl_analysis_changes(const struct TlAnalysis *analysis,
                           double seconds,
                           double amount,
                           struct TlColourChange *changes,
                           size_t capacity);

int32_t tl_output_size(const struct TlAnalysis *analysis,
                       const struct TlClipSettings *clip,
                       const struct TlOutputSettings *output,
                       size_t *width,
                       size_t *height);

void tl_analysis_destroy(struct TlAnalysis *analysis);

int32_t tl_convert(const struct TlRecording *recording,
                   const struct TlAnalysis *analysis,
                   const struct TlConversionRequest *request,
                   const struct TlControl *control,
                   void *context,
                   TlProgressCallback progress,
                   struct TlConversionResult *out);

int32_t tl_motion_analyse(const struct TlRecording *recording,
                          const struct TlAnalysis *analysis,
                          const struct TlClipSettings *clip,
                          const struct TlControl *control,
                          struct TlMotion **out);

size_t tl_motion_encode(const struct TlMotion *motion, uint8_t *buffer, size_t capacity);

int32_t tl_motion_decode(const uint8_t *bytes, size_t length, struct TlMotion **out);

void tl_motion_destroy(struct TlMotion *motion);

int32_t tl_player_create(const struct TlRecording *recording, struct TlPlayer **out);

int32_t tl_player_configure(struct TlPlayer *player,
                            const struct TlAnalysis *analysis,
                            const struct TlClipSettings *clip,
                            const struct TlOutputSettings *output,
                            bool full_quality,
                            struct TlPlayerChange *change);

int32_t tl_player_set_motion(struct TlPlayer *player, const struct TlMotion *motion);

int32_t tl_player_still(struct TlPlayer *player, struct TlTime at);

int32_t tl_player_refresh(struct TlPlayer *player, struct TlTime at);

int32_t tl_player_start(struct TlPlayer *player, struct TlTime at);

int32_t tl_player_step(struct TlPlayer *player);

int32_t tl_player_stop(struct TlPlayer *player);

int32_t tl_player_next_audio(struct TlPlayer *player,
                             struct TlTime until,
                             struct TlAudioPacket *packet);

size_t tl_player_frame_count(const struct TlPlayer *player, uint32_t side);

int32_t tl_player_frame(const struct TlPlayer *player,
                        uint32_t side,
                        size_t index,
                        struct TlPlayerFrame *frame);

int32_t tl_player_copy_frame(const struct TlPlayer *player,
                             uint32_t side,
                             size_t index,
                             struct TlTime *time,
                             uint8_t *luma,
                             size_t luma_stride,
                             uint8_t *chroma,
                             size_t chroma_stride);

void tl_player_destroy(struct TlPlayer *player);

int32_t tl_thumbnail(const struct TlRecording *recording,
                     size_t maximum_width,
                     uint8_t *rgba,
                     size_t capacity,
                     size_t *width,
                     size_t *height);
