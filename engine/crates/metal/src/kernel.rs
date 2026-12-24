// SPDX-License-Identifier: AGPL-3.0-only

macro_rules! kernels {
    ($($kernel:ident => $name:literal),+ $(,)?) => {
        #[derive(Debug, Clone, Copy)]
        pub(crate) enum Kernel {
            $($kernel),+
        }

        impl Kernel {
            pub(crate) const NAMES: &[&str] = &[$($name),+];
        }
    };
}

kernels! {
    GuessLuma => "spatialGuessLuma",
    GuessChroma => "spatialGuessChroma",
    SmoothVertical => "smoothVertical",
    Downsample => "downsample",
    Search => "searchMotion",
    Fuse => "fuseFields",
    FusePair => "fuseFieldPairs",
    Calm => "calmColour",
    Steady => "steadyColour",
    Residual => "detailResidual",
    Trust => "detailTrust",
    Correct => "detailCorrect",
    Range => "detailRange",
    Limit => "detailLimit",
    Colour => "applyColour",
    Resample => "resample",
    Warp => "warp",
    Sharpen => "sharpen",
    Store => "storePlane",
}
