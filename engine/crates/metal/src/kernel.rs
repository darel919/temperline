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
    FuseCells => "fuseCells",
    FuseChroma => "fuseChroma",
    Calm => "calmColour",
    Steady => "steadyColour",
    SteadyLuma => "steadyLuma",
    Residual => "detailResidual",
    Trust => "detailTrust",
    Correct => "detailCorrect",
    Range => "detailRange",
    Limit => "detailLimit",
    Colour => "applyColour",
    ScaleWeights => "scaleWeights",
    ScaleAcross => "scaleAcross",
    ScaleDown => "scaleDown",
    Warp => "warp",
    Sharpen => "sharpen",
    Store => "storePlane",
    StorePair => "storePair",
    Blend => "blendUpscale",
}
