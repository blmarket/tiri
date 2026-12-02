//! Authoritative vis declarations.

pub const VIS_OCTAL: ::core::ffi::c_int = 0x1 as ::core::ffi::c_int;

pub const VIS_CSTYLE: ::core::ffi::c_int = 0x2 as ::core::ffi::c_int;

pub const VIS_TAB: ::core::ffi::c_int = 0x8 as ::core::ffi::c_int;

pub const VIS_NL: ::core::ffi::c_int = 0x10 as ::core::ffi::c_int;

pub(crate) const VIS_DQ: ::core::ffi::c_int = 0x200 as ::core::ffi::c_int;

pub(crate) const VIS_SAFE: ::core::ffi::c_int = 0x20 as ::core::ffi::c_int;

pub(crate) const VIS_NOSLASH: ::core::ffi::c_int = 0x40 as ::core::ffi::c_int;

pub(crate) const VIS_SP: ::core::ffi::c_int = 0x4 as ::core::ffi::c_int;

pub(crate) const VIS_ALL: ::core::ffi::c_int = 0x400 as ::core::ffi::c_int;

pub(crate) const VIS_GLOB: ::core::ffi::c_int = 0x100 as ::core::ffi::c_int;
