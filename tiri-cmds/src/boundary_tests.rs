use std::ffi::{CStr, CString};
use std::rc::Rc;
use tiri_core::actions::{ParseOrigin, ProgramRef};
use tiri_core::arguments::{
    args, args_copy, args_parse, args_string, args_value, ArgsParseError, ParseValue,
    ARGS_PARSE_COMMANDS_OR_STRING,
};
use tiri_core::bindings::{
    key_bindings_add, key_bindings_get, key_bindings_get_table, key_bindings_remove_table,
    key_bindings_reset, key_tables,
};
use tiri_core::shared::key::{key_binding, key_bindings, key_code, KEY_BINDING_REPEAT};

fn compile(source: &CStr) -> ProgramRef {
    (crate::ENGINE.parse)(source.to_bytes(), ParseOrigin::default()).expect("valid command")
}

#[test]
fn borrowed_payloads_copy_to_owners_without_retaining_input_storage() {
    let text = CString::new(b"borrowed\xff".as_slice()).unwrap();
    let commands = compile(c"display-message -p borrowed");
    let observer = Rc::downgrade(&commands);
    let inputs = [
        ParseValue::String(c"command"),
        ParseValue::String(&text),
        ParseValue::Commands(&commands),
    ];
    let spec = args_parse {
        template: c"",
        lower: 2,
        upper: 2,
        cb: Some(|_, _| Ok(ARGS_PARSE_COMMANDS_OR_STRING)),
    };
    assert_eq!(inputs[1].as_string().unwrap().as_ptr(), text.as_ptr());
    assert_eq!(Rc::strong_count(&commands), 1);
    let stored = args_parse(&spec, &inputs).expect("valid mixed arguments");
    assert_ne!(
        stored.values[0].as_string().unwrap().as_ptr(),
        text.as_ptr()
    );
    assert!(Rc::ptr_eq(
        stored.values[1].as_commands().unwrap(),
        &commands
    ));
    assert_eq!(Rc::strong_count(&commands), 2);
    drop(text);
    drop(commands);
    assert_eq!(
        stored.values[0].as_string().unwrap().to_bytes(),
        b"borrowed\xff"
    );
    assert_eq!(observer.strong_count(), 1);
    drop(stored);
    assert!(observer.upgrade().is_none());
}

#[test]
fn borrowed_parser_command_retains_only_while_stored() {
    fn commands(_: &args, _: core::ffi::c_uint) -> Result<core::ffi::c_uint, ArgsParseError> {
        Ok(ARGS_PARSE_COMMANDS_OR_STRING)
    }

    let cmdlist = compile(c"display-message -p nested");
    let values = [
        ParseValue::String(c"command"),
        ParseValue::Commands(&cmdlist),
    ];
    let mut spec = args_parse {
        template: c"",
        lower: 1,
        upper: -1,
        cb: Some(commands),
    };
    let stored = args_parse(&spec, &values).expect("valid command argument");
    assert_eq!(Rc::strong_count(&cmdlist), 2);
    drop(stored);
    assert_eq!(Rc::strong_count(&cmdlist), 1);

    spec.lower = 2;
    assert!(args_parse(&spec, &values).is_err());
    assert_eq!(Rc::strong_count(&cmdlist), 1);
    drop(cmdlist);
}

#[test]
fn positional_command_cache_survives_array_growth_and_copy() {
    fn command_argument(
        args: &args,
        count: core::ffi::c_uint,
    ) -> Result<core::ffi::c_uint, ArgsParseError> {
        if count == 1 {
            args_string(args, 0);
        }
        Ok(ARGS_PARSE_COMMANDS_OR_STRING)
    }

    let command = c"command";
    let command_lists = [
        compile(c"display-message -p nested"),
        compile(c"display-message -p nested"),
    ];
    let values = [
        ParseValue::String(command),
        ParseValue::Commands(&command_lists[0]),
        ParseValue::Commands(&command_lists[1]),
    ];
    let spec = args_parse {
        template: c"",
        lower: 0,
        upper: -1,
        cb: Some(command_argument),
    };
    let args = args_parse(&spec, &values).expect("valid command arguments");
    drop(command_lists);

    let args_value::Commands(_, cached) = &args.values[0] else {
        panic!("command argument");
    };
    let cached = cached.get().expect("cached command text");
    assert_eq!(cached.to_bytes(), b"display-message -p nested");
    let first = cached.as_ptr();
    assert_eq!(args_string(&args, 0).map(CStr::as_ptr), Some(first));
    let second = args_string(&args, 1).map(CStr::as_ptr);
    assert_ne!(Some(first), second);

    let copied = args_copy(&args, &Vec::new());
    let copied_first = args_string(&copied, 0).map(CStr::as_ptr);
    let copied_second = args_string(&copied, 1).map(CStr::as_ptr);
    assert_ne!(copied_first, Some(first));
    assert_ne!(copied_second, second);
    drop(args);
    assert_eq!(
        args_string(&copied, 0).map(CStr::to_bytes),
        Some(c"display-message -p nested".to_bytes())
    );
    assert_eq!(
        args_string(&copied, 1).map(CStr::to_bytes),
        Some(c"display-message -p nested".to_bytes())
    );
    drop(copied);
}

#[test]
fn rejected_command_argument_keeps_source_value_ownership() {
    let command = c"command";
    let command_list = compile(c"display-message -p nested");
    let values = [
        ParseValue::String(command),
        ParseValue::Commands(&command_list),
    ];
    let spec = args_parse {
        template: c"",
        lower: 0,
        upper: -1,
        cb: None,
    };
    let error = args_parse(&spec, &values)
        .err()
        .expect("command value must be rejected");
    let error = match error {
        ArgsParseError::Message(error) => error,
        ArgsParseError::Usage => panic!("expected a diagnostic"),
    };
    assert_eq!(error.to_bytes(), b"argument 1 must be \"string\"");
    drop(command_list);
}

fn binding(key: key_code) -> Box<key_binding> {
    Box::new(key_binding {
        key,
        commands: compile(c"display-message -p binding"),
        note: None,
        tablename: None,
        flags: 0,
    })
}

#[test]
fn index_owns_bindings_and_keeps_addresses_stable() {
    let mut index = key_bindings::default();
    let first = binding(8);
    let address = std::ptr::from_ref(&*first);
    let commands = Rc::downgrade(&first.commands);
    index.insert(first);
    index.insert(binding(2));
    index.insert(binding(13));
    assert_eq!(
        index.iter().map(|bd| bd.key).collect::<Vec<_>>(),
        [2, 8, 13]
    );
    assert_eq!(std::ptr::from_ref(index.get(8).unwrap()), address);
    let detached = index.remove(8).unwrap();
    assert_eq!(std::ptr::from_ref(&*detached), address);
    assert!(index.get(8).is_none());
    assert!(commands.upgrade().is_some());
    drop(detached);
    assert!(commands.upgrade().is_none());
    drop(index.remove(2));
    drop(index.remove(13));
    assert!(key_tables::snapshot().is_empty());
}

#[test]
fn defaults_restore_notes_flags_and_command_ownership() {
    let name = c"binding-owner-defaults";
    let original = compile(c"display-message -p original");
    let original_lifetime = Rc::downgrade(&original);
    key_bindings_add(name, 65, Some(c"original"), 1, Some(original.clone()));
    let table_owner = key_bindings_get_table(name, 0).unwrap();
    table_owner
        .borrow_mut()
        .default_key_bindings
        .insert(Box::new(key_binding {
            key: 65,
            commands: original,
            note: Some(c"original".to_owned()),
            tablename: None,
            flags: KEY_BINDING_REPEAT,
        }));
    assert_eq!(original_lifetime.strong_count(), 2);
    let replacement = compile(c"display-message -p replacement");
    let replacement_lifetime = Rc::downgrade(&replacement);
    key_bindings_add(name, 65, Some(c"replacement"), 0, Some(replacement));
    assert_eq!(original_lifetime.strong_count(), 1);
    key_bindings_reset(name, 65);
    assert!(replacement_lifetime.upgrade().is_none());
    let table_borrow = table_owner.borrow();
    let bd = key_bindings_get(&table_borrow, 65).unwrap();
    assert_eq!(bd.note.as_deref(), Some(c"original"));
    assert_eq!(bd.flags, KEY_BINDING_REPEAT);
    assert!(std::rc::Weak::ptr_eq(
        &Rc::downgrade(bd.cmdlist()),
        &original_lifetime
    ));
    assert_eq!(original_lifetime.strong_count(), 2);
    drop(table_borrow);
    key_bindings_add(name, 65, Some(c"note only"), 0, None);
    assert!(std::rc::Weak::ptr_eq(
        &Rc::downgrade(
            key_bindings_get(&table_owner.borrow(), 65)
                .unwrap()
                .cmdlist()
        ),
        &original_lifetime
    ));
    assert_eq!(original_lifetime.strong_count(), 2);
    key_bindings_add(
        name,
        66,
        None,
        0,
        Some(compile(c"display-message -p binding")),
    );
    key_bindings_reset(name, 66);
    assert!(key_bindings_get(&table_owner.borrow(), 66).is_none());
    drop(table_owner);
    key_bindings_remove_table(name);
    assert!(original_lifetime.upgrade().is_none());
}

#[test]
fn dispatch_snapshot_survives_binding_replacement_and_table_removal() {
    let name = c"binding-owner-dispatch";
    let original = compile(c"display-message -p original");
    let original_lifetime = Rc::downgrade(&original);
    key_bindings_add(name, 65, None, 1, Some(original));
    let table_owner = key_bindings_get_table(name, 0).unwrap();
    let table_lifetime = Rc::downgrade(&table_owner);
    let retained_table = table_lifetime.upgrade().unwrap();
    let command = key_bindings_get(&table_owner.borrow(), 65)
        .unwrap()
        .command();
    key_bindings_add(
        name,
        65,
        None,
        0,
        Some(compile(c"display-message -p binding")),
    );
    assert!(std::rc::Weak::ptr_eq(
        &Rc::downgrade(command.cmdlist()),
        &original_lifetime
    ));
    assert_eq!(command.key, 65);
    assert_eq!(command.flags, KEY_BINDING_REPEAT);
    assert_eq!(original_lifetime.strong_count(), 1);
    drop(table_owner);
    key_bindings_remove_table(name);
    assert!(key_bindings_get_table(name, 0).is_none());
    assert!(table_lifetime.upgrade().is_some());
    drop(retained_table);
    assert!(table_lifetime.upgrade().is_none());
    assert!(original_lifetime.upgrade().is_some());
    drop(command);
    assert!(original_lifetime.upgrade().is_none());
}
