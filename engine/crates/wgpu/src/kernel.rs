// SPDX-License-Identifier: AGPL-3.0-only

macro_rules! shader {
    ($name:literal) => {
        concat!(
            include_str!("../../../shaders/common.wgsl"),
            include_str!(concat!("../../../shaders/", $name, ".wgsl"))
        )
    };
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Kernel {
    GuessLuma,
    GuessChroma,
    SmoothVertical,
    Downsample,
    Search,
    Fuse,
    CombCheck,
    Calm,
    Accumulate,
    Begin,
    Resolve,
    Residual,
    Trust,
    Correct,
    Spread,
    Limit,
    Colour,
    Resample,
    Warp,
    Sharpen,
    Pack,
}

pub(crate) struct Source {
    pub text: &'static str,
    pub entry: &'static str,
    pub inputs: usize,
}

impl Kernel {
    pub fn source(self) -> Source {
        let (text, entry, inputs) = match self {
            Self::GuessLuma => (shader!("deinterlace"), "guess_luma", 1),
            Self::GuessChroma => (shader!("deinterlace"), "guess_chroma", 1),
            Self::SmoothVertical => (shader!("deinterlace"), "smooth_vertical", 1),
            Self::Downsample => (shader!("deinterlace"), "downsample", 1),
            Self::Search => (shader!("search"), "search", 9),
            Self::Fuse => (shader!("fusion"), "fuse", 13),
            Self::CombCheck => (shader!("comb"), "comb_check", 2),
            Self::Calm => (shader!("calm"), "calm", 3),
            Self::Accumulate => (shader!("steady"), "accumulate", 8),
            Self::Begin => (shader!("accumulator"), "begin", 2),
            Self::Resolve => (shader!("accumulator"), "resolve", 2),
            Self::Residual => (shader!("residual"), "residual", 3),
            Self::Trust => (shader!("trust"), "trust", 1),
            Self::Correct => (shader!("correct"), "correct", 15),
            Self::Spread => (shader!("limit"), "spread", 2),
            Self::Limit => (shader!("limit"), "limit", 2),
            Self::Colour => (shader!("colour"), "apply", 4),
            Self::Resample => (shader!("resample"), "resample", 1),
            Self::Warp => (shader!("resample"), "warp", 1),
            Self::Sharpen => (shader!("sharpen"), "sharpen", 1),
            Self::Pack => (shader!("pack"), "pack", 1),
        };
        Source {
            text,
            entry,
            inputs,
        }
    }

    #[cfg(test)]
    pub const ALL: [Self; 21] = [
        Self::GuessLuma,
        Self::GuessChroma,
        Self::SmoothVertical,
        Self::Downsample,
        Self::Search,
        Self::Fuse,
        Self::CombCheck,
        Self::Calm,
        Self::Accumulate,
        Self::Begin,
        Self::Resolve,
        Self::Residual,
        Self::Trust,
        Self::Correct,
        Self::Spread,
        Self::Limit,
        Self::Colour,
        Self::Resample,
        Self::Warp,
        Self::Sharpen,
        Self::Pack,
    ];

    pub fn loads_unfiltered(self, binding: usize) -> bool {
        self == Self::Colour && binding == 3
    }
}

#[cfg(test)]
mod tests {
    use naga::back::glsl;
    use naga::valid::{Capabilities, ValidationFlags, Validator};

    use super::Kernel;

    fn translate(kernel: Kernel, stage: naga::ShaderStage, entry: &str) -> String {
        let module = naga::front::wgsl::parse_str(kernel.source().text).unwrap();
        let info = Validator::new(ValidationFlags::all(), Capabilities::empty())
            .validate(&module)
            .unwrap();
        let options = glsl::Options {
            version: glsl::Version::new_gles(300),
            ..Default::default()
        };
        let pipeline = glsl::PipelineOptions {
            shader_stage: stage,
            entry_point: entry.to_string(),
            multiview: None,
        };
        let mut output = String::new();
        let policies = naga::proc::BoundsCheckPolicies::default();
        glsl::Writer::new(&mut output, &module, &info, &options, &pipeline, policies)
            .unwrap()
            .write()
            .unwrap();
        output
    }

    #[test]
    fn every_kernel_translates_to_webgl2_glsl() {
        for kernel in Kernel::ALL {
            let entry = kernel.source().entry;
            for (stage, entry) in [
                (naga::ShaderStage::Vertex, "full"),
                (naga::ShaderStage::Fragment, entry),
            ] {
                let glsl = translate(kernel, stage, entry);
                assert!(glsl.starts_with("#version 300 es"), "{kernel:?}");
                assert!(
                    glsl.matches("uniform highp sampler2D").count() <= 16,
                    "{kernel:?}"
                );
            }
        }
    }
}
