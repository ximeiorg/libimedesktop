//! 引擎后端：同一套内部 API，按 feature 二选一。
//!
//! * `librime`（默认）：`crates/librime` —— C++ librime 的安全绑定；
//! * `libxime`：`../../libxime/crates/api` —— 纯 Rust 引擎。
//!
//! 上层（`RimeEngine`）只跟这里的名字打交道，不直接依赖任何一方。
//! 切换写法：`cargo build --no-default-features --features libxime`。

#[cfg(all(feature = "librime", not(feature = "libxime")))]
mod librime;
#[cfg(feature = "libxime")]
mod libxime;

#[cfg(all(feature = "librime", not(feature = "libxime")))]
pub use self::librime::*;
#[cfg(feature = "libxime")]
pub use self::libxime::*;
