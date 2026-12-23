// SPDX-License-Identifier: AGPL-3.0-only

#pragma once

#include <stdarg.h>
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <stdlib.h>

#define TL_ABI_VERSION 1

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

typedef struct TlEngine TlEngine;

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
