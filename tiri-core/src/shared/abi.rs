//! Platform ABI declarations shared by all translated modules.
//!
//! These aliases were emitted identically by every C2Rust
//! translation unit.  Keeping one definition prevents otherwise identical C
//! function signatures from acquiring distinct Rust type identities.
//! Platform-dependent widths come from the libc crate.

pub(crate) type __u_char = ::core::ffi::c_uchar;
pub(crate) type __u_short = ::core::ffi::c_ushort;
pub(crate) type __u_int = ::core::ffi::c_uint;
pub(crate) type __uint8_t = u8;
pub(crate) type __uint64_t = u64;
pub(crate) type __pid_t = ::libc::pid_t;
pub(crate) type __time_t = ::libc::time_t;

pub type u_char = __u_char;
pub(crate) type u_short = __u_short;
pub type u_int = __u_int;
pub type pid_t = __pid_t;
pub type time_t = __time_t;
pub type size_t = usize;
pub(crate) type uint8_t = __uint8_t;
pub type uint64_t = __uint64_t;
pub(crate) type bitstr_t = ::core::ffi::c_uchar;

pub type cc_t = ::libc::cc_t;
pub type tcflag_t = ::libc::tcflag_t;

pub(crate) type __uint16_t = u16;
pub(crate) type __uint32_t = u32;
pub type __uid_t = ::libc::uid_t;
pub(crate) type __socklen_t = ::libc::socklen_t;
pub type ssize_t = isize;
pub(crate) type socklen_t = __socklen_t;
pub type uint32_t = __uint32_t;
pub type uid_t = __uid_t;
pub(crate) type __int32_t = i32;
pub(crate) type __gid_t = ::libc::gid_t;
pub(crate) type __id_t = ::libc::id_t;
pub type id_t = __id_t;
pub(crate) type __size_t = usize;
pub(crate) type gid_t = __gid_t;
pub(crate) type __int64_t = i64;
pub(crate) type int64_t = __int64_t;
pub(crate) type __mode_t = ::libc::mode_t;
