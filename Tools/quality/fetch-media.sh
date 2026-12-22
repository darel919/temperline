#!/bin/sh
# SPDX-License-Identifier: AGPL-3.0-only
set -eu
cd "$(dirname "$0")"
mkdir -p media samples
bytes=$((66 * 608262 + 128))
for name in soccer ice crew city; do
    [ -f "media/${name}_4cif.y4m" ] || curl -sSfL -r "0-$bytes" -o "media/${name}_4cif.y4m" \
        "https://media.xiph.org/video/derf/y4m/${name}_4cif.y4m"
done
[ -f samples/mpeg2_field_encoding.ts ] || curl -sSfL -o samples/mpeg2_field_encoding.ts \
    https://fate-suite.ffmpeg.org/mpeg2/mpeg2_field_encoding.ts
[ -f samples/sony-ct3.bs ] || curl -sSfL -o samples/sony-ct3.bs https://fate-suite.ffmpeg.org/mpeg2/sony-ct3.bs
shasum -a 256 -c checksums.txt
ffmpeg -v error -y -nostdin -i samples/mpeg2_field_encoding.ts -map 0:v -c copy -f vob samples/field.mpg
ffmpeg -v error -y -nostdin -r 25 -i samples/sony-ct3.bs -c copy -f vob samples/ct3.mpg
ffmpeg -v error -y -nostdin -f lavfi -i testsrc2=size=720x576:rate=50:duration=60 \
    -vf tinterlace=interleave_top,fieldorder=tff,noise=alls=12:allf=t -pix_fmt yuv420p \
    -target pal-dvd -b:v 9M -flags +ilme+ildct samples/speed.mpg
