use crate::cmd::invocation::{self, ExecOutcome};
use crate::cmd::parse::cmd_parse_from_buffer;
use crate::cmd::{cmd_get_args, cmd_get_parse_flags};
use crate::shared::command::{
    CMD_FIND_CANFAIL, CMD_FIND_PANE, CMD_PARSE_PARSEONLY, CMD_PARSE_QUIET, CMD_PARSE_VERBOSE,
    CMD_SOURCE_FILE_DEPTH_LIMIT, cmd, cmd_entry, cmd_entry_flag, cmd_list, cmd_parse_input,
};
use std::ffi::{CStr, CString};
use std::rc::Rc;
use tiri_core::actions::{Context, Target};
use tiri_core::arguments::{args_count, args_has, args_parse, args_string};
use tiri_core::cfg::{cfg_add_cause, cfg_finished, cfg_print_causes};
use tiri_core::file::{FileOutcome, file_read_with_completion};
use tiri_core::format::bytes::write_cstr;
use tiri_core::libc::{EINVAL, ENOENT, ENOMEM, GLOB_NOMATCH, GLOB_NOSPACE};
use tiri_core::log::{log_cstr, log_debug};
use tiri_core::server_client::Client as _;
use tiri_core::shared::abi::{u_char, u_int, uint64_t};
use tiri_core::shared::client::{CLIENT_CONTROL, ClientRef, ClientWeak};
use tiri_core::shared::errno::ErrorText;

struct SourceDepth {
    client: Option<ClientRef>,
    active: bool,
}

thread_local! {
    static SOURCE_FILE_DEPTH: std::cell::Cell<u_int> = const { std::cell::Cell::new(0) };
}

pub static cmd_source_file_entry: cmd_entry = {
    cmd_entry {
        name: c"source-file",
        alias: Some(c"source"),
        args: args_parse {
            template: c"t:Fnqv",
            lower: 1 as ::core::ffi::c_int,
            upper: -(1 as ::core::ffi::c_int),
            cb: None,
        },
        usage: c"[-Fnqv] [-t target-pane] path ...",
        source: cmd_entry_flag {
            flag: 0,
            type_0: CMD_FIND_PANE,
            flags: 0,
        },
        target: cmd_entry_flag {
            flag: b't',
            type_0: CMD_FIND_PANE,
            flags: CMD_FIND_CANFAIL,
        },
        flags: 0 as ::core::ffi::c_int,
        exec: Some(|cmd, ctx, client, _, target, tc, event| {
            Box::pin(cmd_source_file_exec(cmd, ctx, client, target, tc, event))
        }),
    }
};

impl SourceDepth {
    fn decrement_depth(&mut self) {
        if !std::mem::replace(&mut self.active, false) {
            return;
        }
        let depth = if let Some(client) = &self.client {
            client.leave_source_file()
        } else {
            let depth = SOURCE_FILE_DEPTH.get().wrapping_sub(1);
            SOURCE_FILE_DEPTH.set(depth);
            depth
        };
        log_debug(format_args!(
            "{}: depth now {}",
            "cmd_source_file_complete_cb", depth
        ));
    }
}

impl Drop for SourceDepth {
    fn drop(&mut self) {
        self.decrement_depth();
    }
}

enum SourceRead {
    Empty,
    Commands(Rc<cmd_list>, CString),
    ReadError(i32, Option<CString>),
    ParseError(CString),
}

fn parse_source_read(mut read: FileOutcome, mut input: cmd_parse_input) -> SourceRead {
    if read.error != 0 {
        return SourceRead::ReadError(read.error, read.path);
    }
    if read.buffer.is_empty() {
        return SourceRead::Empty;
    }
    input.file = read.path;
    log_debug(format_args!(
        "loading {}",
        log_cstr(input.file.as_deref().expect("file read sets the path"))
    ));
    match cmd_parse_from_buffer(read.buffer.make_contiguous(), Some(&mut input)) {
        Ok(_) if input.flags & CMD_PARSE_PARSEONLY != 0 => SourceRead::Empty,
        Ok(commands) => {
            SourceRead::Commands(commands, input.file.unwrap_or_else(|| c"(null)".to_owned()))
        }
        Err(error) => SourceRead::ParseError(error),
    }
}

async fn cmd_source_file_chain(
    self_0: &cmd,
    cmd_ctx: &Context,
    execution_client: &mut ClientWeak,
    command_target: &Target,
    on_event: &mut invocation::HandleEvent<'_>,
    mut files: std::vec::IntoIter<CString>,
    mut depth: SourceDepth,
    flags: i32,
    mut failed: bool,
) -> ExecOutcome {
    on_event(cmd_ctx, execution_client, invocation::CommandEvent::Suspend);
    let mut loaded = Vec::new();
    while let Some(path) = files.next() {
        let input = cmd_parse_input {
            flags,
            line: 1,
            format: Some(invocation::format(self_0, cmd_ctx, execution_client)),
            c: depth.client.as_ref().map(Rc::downgrade).unwrap_or_default(),
            ..Default::default()
        };
        let read = file_read_with_completion(depth.client.as_ref(), &path, move |read| {
            parse_source_read(read, input)
        })
        .await;
        match read {
            Some(SourceRead::Empty) => {}
            Some(SourceRead::Commands(commands, file)) => {
                loaded.push((commands, file));
            }
            Some(SourceRead::ReadError(error, path)) => {
                invocation::error(self_0, execution_client, |out| {
                    write!(
                        out,
                        "{}",
                        ErrorText(&std::io::Error::from_raw_os_error(error))
                    )?;
                    out.write_all(b": ")?;
                    write_cstr(out, path.as_deref())
                });
            }
            Some(SourceRead::ParseError(error)) => {
                cfg_add_cause(|out| write_cstr(out, error.as_c_str()));
                failed = true;
            }
            None => {
                drop(files);
                drop(loaded);
                drop(depth);
                return std::future::pending().await;
            }
        }
    }

    let depth = if !cfg_finished() {
        depth.active = false;
        drop(depth);
        None
    } else {
        if failed {
            if let Some(client) = depth.client.as_ref() {
                if client.attached_session().upgrade().is_none() {
                    client.set_return_value(1);
                }
            }
        }
        Some(depth)
    };
    if loaded.is_empty() && depth.is_none() {
        return ExecOutcome::ok();
    }
    let current = command_target.clone();
    ExecOutcome::tail(move |ctx| {
        Box::pin(async move {
            for (commands, current_file) in loaded {
                let mut sub = ctx.subcontext(Some(&current));
                sub.add_format(c"current_file", &current_file);
                let _ = crate::cmd::run::run_list(&commands, &mut sub).await;
            }
            if let Some(mut depth) = depth {
                depth.decrement_depth();
                let queue_client = ctx.client.upgrade();
                cfg_print_causes(queue_client.as_ref());
            }
        })
    })
}

fn cmd_source_file_add(files: &mut Vec<CString>, path: &CStr) {
    log_debug(format_args!(
        "{}: {}",
        "cmd_source_file_add",
        log_cstr(path)
    ));
    files.push(path.to_owned());
}

fn cmd_source_file_quote_for_glob(path: &CStr) -> CString {
    let mut quoted = Vec::new();
    for &byte in path.to_bytes() {
        if byte < 128 && !byte.is_ascii_alphanumeric() && byte != b'/' {
            quoted.push(b'\\');
        }
        quoted.push(byte);
    }
    CString::new(quoted).expect("C string path has no interior NUL")
}

async fn cmd_source_file_exec(
    self_0: &cmd,
    cmd_ctx: &Context,
    execution_client: &mut ClientWeak,
    command_target: &Target,
    target_client: &ClientWeak,
    on_event: &mut invocation::HandleEvent<'_>,
) -> ExecOutcome {
    let args = cmd_get_args(self_0);
    let c = execution_client.upgrade();
    let mut failed = false;
    match &c {
        None => {
            if SOURCE_FILE_DEPTH.get() >= CMD_SOURCE_FILE_DEPTH_LIMIT as u_int {
                invocation::error(self_0, execution_client, |out| {
                    out.write_all(b"too many nested files")
                });
                return ExecOutcome::err();
            }
            let depth = SOURCE_FILE_DEPTH.get().wrapping_add(1);
            SOURCE_FILE_DEPTH.set(depth);
            log_debug(format_args!(
                "{}: depth now {}",
                "cmd_source_file_exec", depth
            ));
        }
        Some(client) => {
            let Some(depth) = client.enter_source_file(CMD_SOURCE_FILE_DEPTH_LIMIT as u32) else {
                invocation::error(self_0, execution_client, |out| {
                    out.write_all(b"too many nested files")
                });
                return ExecOutcome::err();
            };
            log_debug(format_args!(
                "{}: depth now {}",
                "cmd_source_file_exec", depth
            ));
        }
    }
    let mut depth = SourceDepth {
        client: c.clone(),
        active: true,
    };
    let mut files = Vec::new();
    let mut flags = 0;
    if args_has(args, 'q' as i32 as u_char) != 0 {
        flags |= CMD_PARSE_QUIET;
    }
    if args_has(args, 'n' as i32 as u_char) != 0 {
        flags |= CMD_PARSE_PARSEONLY;
    }
    if c.is_none() || !c.as_ref().expect("live client").flags() & CLIENT_CONTROL as uint64_t != 0 {
        let parse_flags = cmd_get_parse_flags(self_0);
        if args_has(args, 'v' as i32 as u_char) != 0 || parse_flags & CMD_PARSE_VERBOSE != 0 {
            flags |= CMD_PARSE_VERBOSE;
        }
    }
    let cwd_owner =
        ClientRef::working_directory(c.as_ref(), None).expect("source working directory");
    let cwd = cmd_source_file_quote_for_glob(&cwd_owner);
    let mut i: u_int = 0;
    while i < args_count(args) {
        let mut path: &CStr = args_string(args, i).expect("argument is present");
        let expanded = if args_has(args, 'F' as i32 as u_char) != 0 {
            Some(invocation::format_single(
                self_0,
                cmd_ctx,
                execution_client,
                target_client,
                command_target,
                path,
            ))
        } else {
            None
        };
        if let Some(expanded) = expanded.as_deref() {
            path = expanded;
        }
        if path == c"-" {
            cmd_source_file_add(&mut files, c"-");
        } else {
            let pattern = if path.to_bytes().first() == Some(&b'/') {
                path.to_owned()
            } else {
                let cwd_bytes = cwd.to_bytes();
                let path_bytes = path.to_bytes();
                let mut bytes = Vec::with_capacity(cwd_bytes.len() + 1 + path_bytes.len());
                bytes.extend_from_slice(cwd_bytes);
                bytes.push(b'/');
                bytes.extend_from_slice(path_bytes);
                CString::new(bytes).expect("C strings have no interior NUL")
            };
            log_debug(format_args!(
                "{}: {}",
                "cmd_source_file_exec",
                log_cstr(&pattern)
            ));
            match tiri_core::tiri_sys::glob(pattern.as_c_str()) {
                Err(result) => {
                    if result != GLOB_NOMATCH || !flags & CMD_PARSE_QUIET != 0 {
                        let error = if result == GLOB_NOMATCH {
                            ENOENT
                        } else if result == GLOB_NOSPACE {
                            ENOMEM
                        } else {
                            EINVAL
                        };
                        invocation::error(self_0, execution_client, |out| {
                            write!(
                                out,
                                "{}",
                                ErrorText(&std::io::Error::from_raw_os_error(error))
                            )?;
                            out.write_all(b": ")?;
                            write_cstr(out, path)
                        });
                        failed = true;
                    }
                }
                Ok(matches) => {
                    for path in &matches {
                        cmd_source_file_add(&mut files, path);
                    }
                }
            }
            drop(pattern);
        }
        i = i.wrapping_add(1);
    }
    if !files.is_empty() {
        drop(c);
        return cmd_source_file_chain(
            self_0,
            cmd_ctx,
            execution_client,
            command_target,
            on_event,
            files.into_iter(),
            depth,
            flags,
            failed,
        )
        .await;
    }
    if !cfg_finished() {
        depth.active = false;
    } else {
        if failed {
            if let Some(client) = depth.client.as_ref() {
                if client.attached_session().upgrade().is_none() {
                    client.set_return_value(1);
                }
            }
        }
        depth.decrement_depth();
        cfg_print_causes(c.as_ref());
    }
    drop(depth);
    if failed {
        ExecOutcome::err()
    } else {
        ExecOutcome::ok()
    }
}
