use crate::cmd::cmd_get_args;
use crate::cmd::invocation::{self, ExecOutcome};
use crate::shared::command::{
    CMD_AFTERHOOK, CMD_CLIENT_CANFAIL, CMD_CLIENT_TFLAG, CMD_FIND_PANE, cmd, cmd_entry,
    cmd_entry_flag,
};
use std::ffi::{CStr, CString};
use std::future::Future;
use tiri_core::actions::{Context, Target};
use tiri_core::arguments::{args_get, args_has, args_parse, args_string};
use tiri_core::file::{FileOutcome, file_read_with_completion};
use tiri_core::format::bytes::write_cstr;
use tiri_core::paste::paste_set_owned;
use tiri_core::server_client::Client as _;
use tiri_core::shared::abi::u_int;
use tiri_core::shared::client::{ClientRef, ClientWeak};
use tiri_core::shared::errno::ErrorText;
use tiri_core::tty::tty_set_selection;

pub static cmd_load_buffer_entry: cmd_entry = {
    cmd_entry {
        name: c"load-buffer",
        alias: Some(c"loadb"),
        args: args_parse {
            template: c"b:t:w",
            lower: 1 as ::core::ffi::c_int,
            upper: 1 as ::core::ffi::c_int,
            cb: None,
        },
        usage: c"[-b buffer-name] [-t target-client] path",
        source: cmd_entry_flag {
            flag: 0,
            type_0: CMD_FIND_PANE,
            flags: 0,
        },
        target: cmd_entry_flag {
            flag: 0,
            type_0: CMD_FIND_PANE,
            flags: 0,
        },
        flags: CMD_AFTERHOOK | CMD_CLIENT_TFLAG | CMD_CLIENT_CANFAIL,
        exec: Some(|cmd, ctx, client, _, target, tc, event| {
            Box::pin(cmd_load_buffer_exec(cmd, ctx, client, target, tc, event))
        }),
    }
};

fn cmd_load_buffer_done(
    name: Option<&CStr>,
    clipboard_client: Option<&ClientRef>,
    mut outcome: FileOutcome,
) -> Result<(), CString> {
    let path = outcome.path.as_deref();
    let error = outcome.error;
    let buffer = &mut outcome.buffer;
    let bdata: &[u8] = buffer.make_contiguous();
    let mut cause: Option<CString> = None;
    if error != 0 as ::core::ffi::c_int {
        let mut message = ErrorText(&std::io::Error::from_raw_os_error(error))
            .to_string()
            .into_bytes();
        message.extend_from_slice(b": ");
        message.extend_from_slice(path.unwrap_or(c"(null)").to_bytes());
        return Err(CString::new(message).expect("file error message"));
    } else if !bdata.is_empty() {
        let owned: Box<[u8]> = bdata.into();
        if paste_set_owned(owned, name, Some(&mut cause)) != 0 as ::core::ffi::c_int {
            return Err(cause.expect("paste error"));
        }
        if let Some(client) = clipboard_client
            .filter(|client| client.attached_session().upgrade().is_some() && !client.is_dead())
        {
            tty_set_selection(client, c"", bdata);
        }
    }
    Ok(())
}

async fn cmd_load_buffer_wait(
    self_0: &cmd,
    cmd_ctx: &Context,
    execution_client: &mut ClientWeak,
    on_event: &mut invocation::HandleEvent<'_>,
    done: impl Future<Output = Option<Result<(), CString>>>,
) -> ExecOutcome {
    on_event(cmd_ctx, execution_client, invocation::CommandEvent::Suspend);
    let Some(outcome) = done.await else {
        return std::future::pending().await;
    };
    if let Err(error) = outcome {
        invocation::error(self_0, execution_client, |out| {
            write_cstr(out, error.as_c_str())
        });
    }
    ExecOutcome::ok()
}

async fn cmd_load_buffer_exec(
    self_0: &cmd,
    cmd_ctx: &Context,
    execution_client: &mut ClientWeak,
    command_target: &Target,
    target_client: &ClientWeak,
    on_event: &mut invocation::HandleEvent<'_>,
) -> ExecOutcome {
    let queue_client = execution_client.upgrade();
    let args = cmd_get_args(self_0);
    let name = args_get(args, b'b').map(CStr::to_owned);
    let clipboard_client = if args_has(args, b'w') != 0 {
        target_client.upgrade()
    } else {
        None
    };
    let path = invocation::format_single(
        self_0,
        cmd_ctx,
        execution_client,
        target_client,
        command_target,
        args_string(args, 0 as u_int).unwrap_or(c""),
    );
    let wait = file_read_with_completion(queue_client.as_ref(), &path, move |outcome| {
        cmd_load_buffer_done(name.as_deref(), clipboard_client.as_ref(), outcome)
    });
    drop(queue_client);
    cmd_load_buffer_wait(self_0, cmd_ctx, execution_client, on_event, wait).await
}

#[cfg(test)]
mod load_buffer_tests {
    use super::{
        CStr, CString, ClientRef, FileOutcome, cmd_load_buffer_done, cmd_load_buffer_wait,
        file_read_with_completion,
    };
    use crate::cmd::run::test_harness::spawn_invocation;
    use std::rc::{Rc, Weak};
    use std::time::Duration;
    use tiri_core::paste::{paste_buffer_data, paste_get_name};
    use tiri_core::server_client::{Client as _, queue_test_clients as clients};
    use tiri_core::tiri_buffer::SegmentedBuf;

    fn buffer(name: &CStr) -> Option<Vec<u8>> {
        let pb = paste_get_name(name)?;
        let pb = pb.try_borrow().expect("live paste buffer");
        Some(paste_buffer_data(&pb).unwrap_or_default().to_vec())
    }

    fn append_load(
        runtime: &mut tiri_core::reactor::TestRuntime,
        owner: &ClientRef,
        done: impl std::future::Future<Output = Option<Result<(), CString>>> + 'static,
    ) -> Weak<()> {
        let head = spawn_invocation(Some(owner), move |cmd_ref, cmd_ctx, execution_client, _, _, _, on_event| {
            Box::pin(cmd_load_buffer_wait(cmd_ref, cmd_ctx, execution_client, on_event, done))
        });
        runtime.poll(Some(std::time::Duration::ZERO)).unwrap();
        head
    }

    #[test]
    fn a_reported_file_is_stored_before_the_command_resumes() {
        tiri_core::actions::install(&crate::ENGINE);
        let mut runtime = tiri_core::reactor::TestRuntime::new().unwrap();
        let owner = clients::with_queue();
        let (tx, rx) = tiri_core::tiri_rt::oneshot::channel();
        let head = append_load(&mut runtime, &owner, rx);
        assert!(buffer(c"loaded").is_none());
        let outcome = FileOutcome {
            path: Some(c"input".to_owned()),
            error: 0,
            buffer: SegmentedBuf::from(b"hello".to_vec()),
        };
        assert!(
            tx.send(cmd_load_buffer_done(Some(c"loaded"), None, outcome))
                .is_ok()
        );
        assert_eq!(buffer(c"loaded").as_deref(), Some(&b"hello"[..]));
        assert!(head.upgrade().is_some());
        runtime.poll(Some(std::time::Duration::ZERO)).unwrap();
        assert_eq!(buffer(c"loaded").as_deref(), Some(&b"hello"[..]));
        assert!(head.upgrade().is_none());
    }

    #[test]
    fn a_local_file_completion_is_scheduled() {
        tiri_core::actions::install(&crate::ENGINE);
        let mut runtime = tiri_core::reactor::TestRuntime::new().unwrap();
        {
            let path = std::env::temp_dir().join(format!("tiri-load-{}", std::process::id()));
            std::fs::write(&path, b"local").unwrap();
            let path = CString::new(path.into_os_string().into_encoded_bytes()).unwrap();
            let owner = clients::with_queue();
            let wait = file_read_with_completion(None, &path, move |outcome| {
                cmd_load_buffer_done(Some(c"local"), None, outcome)
            });
            assert!(buffer(c"local").is_none(), "not before polling");
            let head = append_load(&mut runtime, &owner, wait);
            runtime.poll(Some(Duration::ZERO)).unwrap();
            assert_eq!(buffer(c"local").as_deref(), Some(&b"local"[..]));
            runtime.poll(Some(std::time::Duration::ZERO)).unwrap();
            assert!(head.upgrade().is_none());
            std::fs::remove_file(path.to_str().unwrap()).unwrap();
        }
        drop(runtime);
    }

    #[test]
    fn a_dead_file_client_releases_the_target_client_and_parks() {
        tiri_core::actions::install(&crate::ENGINE);
        let mut runtime = tiri_core::reactor::TestRuntime::new().unwrap();
        let owner = clients::with_queue();
        let client = clients::with_queue();
        client.update_flags(tiri_core::shared::client::CLIENT_DEAD as u64, 0);
        let clipboard_client = owner.clone();
        let wait = file_read_with_completion(Some(&client), c"-", move |outcome| {
            cmd_load_buffer_done(Some(c"lost"), Some(&clipboard_client), outcome)
        });
        let head = append_load(&mut runtime, &owner, wait);
        runtime.poll(Some(std::time::Duration::ZERO)).unwrap();
        assert_eq!(Rc::strong_count(&owner), 1, "the data is released");
        assert!(head.upgrade().is_some(), "the command stays blocked");
        let client = Rc::downgrade(&owner);
        drop(owner);
        assert!(client.upgrade().is_none());
        assert!(head.upgrade().is_none());
        assert!(buffer(c"lost").is_none(), "the body does not run");
    }
}
