//! Transcendental functions supplied by the host's `Math` object.
//!
//! JavaScript does not fix the last bit of these results, and engines differ.
//! Calling the host is the only way to match the game on whichever engine runs
//! it. Native builds exist for unit tests and use Rust's own functions, so
//! tests must not expect their last bit to match the game.

#[cfg(target_arch = "wasm32")]
mod imports {
    #[link(wasm_import_module = "Math")]
    unsafe extern "C" {
        pub safe fn sin(x: f64) -> f64;
        pub safe fn cos(x: f64) -> f64;
        pub safe fn exp(x: f64) -> f64;
        pub safe fn log1p(x: f64) -> f64;
        pub safe fn atan2(y: f64, x: f64) -> f64;
        pub safe fn hypot(x: f64, y: f64) -> f64;
        pub safe fn pow(base: f64, exponent: f64) -> f64;
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod imports {
    pub fn sin(x: f64) -> f64 {
        x.sin()
    }
    pub fn cos(x: f64) -> f64 {
        x.cos()
    }
    pub fn exp(x: f64) -> f64 {
        x.exp()
    }
    pub fn log1p(x: f64) -> f64 {
        x.ln_1p()
    }
    pub fn atan2(y: f64, x: f64) -> f64 {
        y.atan2(x)
    }
    pub fn hypot(x: f64, y: f64) -> f64 {
        x.hypot(y)
    }
    pub fn pow(base: f64, exponent: f64) -> f64 {
        base.powf(exponent)
    }
}

pub use imports::{atan2, cos, exp, hypot, log1p, pow, sin};
