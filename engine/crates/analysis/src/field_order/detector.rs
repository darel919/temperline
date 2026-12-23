// SPDX-License-Identifier: AGPL-3.0-only

use temperline_model::{Rational, ScanSource, ScanType, VideoFrame};

use super::FieldOrderResult;
use super::metrics::FieldMetrics;

const SAMPLE_LIMIT: usize = 32;
const HIGH_CONFIDENCE: f64 = 0.6;
const STATIC_THRESHOLD: f64 = 0.5;
const FLAG_CONFIDENCE: f64 = 0.5;
const PROGRESSIVE_SHARE: f64 = 0.75;

struct Verdict {
    scan: ScanType,
    confidence: f64,
}

pub fn detect_field_order(
    frames: &[VideoFrame],
    stream_top_field_first: Option<bool>,
) -> FieldOrderResult {
    let pairs = sample(adjacent_pairs(frames));
    let metrics: Vec<FieldMetrics> = pairs
        .into_iter()
        .filter_map(|(first, second)| FieldMetrics::measure(first, second))
        .collect();
    let Some(top) = stream_top_field_first else {
        return if metrics.is_empty() {
            unknown_result()
        } else {
            content_result(verdict(&metrics))
        };
    };
    let flagged = flagged_scan(top);
    if metrics.is_empty() {
        return stream_result(flagged, FLAG_CONFIDENCE);
    }
    let content = verdict(&metrics);
    if content.confidence >= HIGH_CONFIDENCE && content.scan != flagged {
        return content_result(content);
    }
    let confidence = if content.scan == flagged {
        FLAG_CONFIDENCE.max(content.confidence)
    } else {
        FLAG_CONFIDENCE
    };
    stream_result(flagged, confidence)
}

fn unknown_result() -> FieldOrderResult {
    FieldOrderResult {
        scan: ScanType::TopFirst,
        source: ScanSource::Content,
        confidence: 0.0,
    }
}

fn content_result(content: Verdict) -> FieldOrderResult {
    FieldOrderResult {
        scan: content.scan,
        source: ScanSource::Content,
        confidence: content.confidence,
    }
}

fn stream_result(scan: ScanType, confidence: f64) -> FieldOrderResult {
    FieldOrderResult {
        scan,
        source: ScanSource::Stream,
        confidence,
    }
}

fn flagged_scan(top_field_first: bool) -> ScanType {
    if top_field_first {
        ScanType::TopFirst
    } else {
        ScanType::BottomFirst
    }
}

#[derive(Default)]
struct Tally {
    count: usize,
    progressive: usize,
    top: usize,
    bottom: usize,
    top_margin: f64,
    bottom_margin: f64,
    motion: f64,
}

impl Tally {
    fn add(&mut self, metric: &FieldMetrics) {
        self.count += 1;
        let margin = (metric.a - metric.b).abs() / (metric.a + metric.b + 1e-9);
        if metric.is_progressive() {
            self.progressive += 1;
        } else if metric.b < metric.a {
            self.top += 1;
            self.top_margin += margin;
        } else {
            self.bottom += 1;
            self.bottom_margin += margin;
        }
        self.motion += metric.a.max(metric.b);
    }
}

fn verdict(metrics: &[FieldMetrics]) -> Verdict {
    let mut tally = Tally::default();
    for metric in metrics
        .iter()
        .filter(|metric| metric.motion > STATIC_THRESHOLD)
    {
        tally.add(metric);
    }
    if tally.count == 0 {
        return Verdict {
            scan: ScanType::TopFirst,
            confidence: 0.0,
        };
    }
    let count = tally.count as f64;
    let progressive_share = tally.progressive as f64 / count;
    if progressive_share >= PROGRESSIVE_SHARE {
        return Verdict {
            scan: ScanType::Progressive,
            confidence: progressive_share,
        };
    }
    let scan = if tally.bottom > tally.top {
        ScanType::BottomFirst
    } else {
        ScanType::TopFirst
    };
    let agreement = tally.top.abs_diff(tally.bottom) as f64 / count;
    let margin_quality = ((tally.top_margin + tally.bottom_margin) / count * 4.0).min(1.0);
    let motion_quality = (tally.motion / count / 6.0).min(1.0);
    let confidence =
        agreement * margin_quality.max(0.3) * motion_quality * (1.0 - progressive_share);
    Verdict { scan, confidence }
}

pub fn adjacent_pairs(frames: &[VideoFrame]) -> Vec<(&VideoFrame, &VideoFrame)> {
    let Some(frame_period) = frame_period(frames) else {
        return Vec::new();
    };
    frames
        .windows(2)
        .filter(|pair| {
            !pair[0].is_damaged
                && !pair[1].is_damaged
                && pair[1].presentation_time - pair[0].presentation_time == frame_period
        })
        .map(|pair| (&pair[0], &pair[1]))
        .collect()
}

fn frame_period(frames: &[VideoFrame]) -> Option<Rational> {
    frames
        .windows(2)
        .map(|pair| pair[1].presentation_time - pair[0].presentation_time)
        .filter(|delta| *delta > Rational::ZERO)
        .min()
}

fn sample<T: Copy>(pairs: Vec<T>) -> Vec<T> {
    if pairs.len() <= SAMPLE_LIMIT {
        return pairs;
    }
    let last = (pairs.len() - 1) as f64;
    (0..SAMPLE_LIMIT)
        .map(|index| {
            let position = index as f64 * last / (SAMPLE_LIMIT - 1) as f64;
            pairs[position.round() as usize]
        })
        .collect()
}
