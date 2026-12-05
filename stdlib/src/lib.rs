//! LPLang Standard Library
//!
//! Most functions here are signatures only. Parameters stay unused until the
//! implementation lands.
#![allow(unused_variables)]
// The crate is a set of stubs until the runtime lands.
#![allow(dead_code)]
#![allow(clippy::new_without_default)]

pub mod collections;
pub mod core;
pub mod crypto;
pub mod data;
pub mod ffi;
pub mod io;
pub mod macros;
pub mod net;
pub mod sync;
pub mod test;
pub mod time;

/// Prelude — auto-imported in every module.
pub mod prelude {
    pub use crate::collections::*;
    pub use crate::core::*;
    pub use crate::io::*;
    pub use crate::sync::*;
    pub use crate::test::*;
}
