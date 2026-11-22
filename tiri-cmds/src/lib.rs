#![deny(clippy::await_holding_refcell_ref)]
#![allow(non_camel_case_types)]
#![allow(non_snake_case)]
#![allow(non_upper_case_globals)]
#![allow(static_mut_refs)]
#![allow(unused_assignments)]
#![allow(unused_mut)]
#![allow(clippy::eq_op)]
#![allow(clippy::self_assignment)]
#![allow(clippy::while_immutable_condition)]

mod arguments;
mod catalog;
mod cmd;
mod engine;
mod entries;
mod shared;

pub use engine::ENGINE;

pub fn argv_starts_server(argv: &[std::ffi::CString]) -> bool {
    cmd::parse::cmd_parse_from_argv(argv)
        .is_ok_and(|commands| cmd::cmd_list_starts_server(&commands))
}

#[cfg(test)]
mod boundary_tests;

#[cfg(test)]
mod command_registration;

#[cfg(test)]
mod test_runtime;
