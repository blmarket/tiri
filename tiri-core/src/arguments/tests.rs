use super::number::parse_number;
use super::parse::{ARGS_PARSE_COMMANDS, ARGS_PARSE_INVALID};
use super::store::args_last_string;
use super::{
    ArgsParseError, ArgumentValueError, ParseValue, args_flags, args_parse, args_parse_type,
};

use ::core::mem::{align_of, size_of};
use std::ffi::{CStr, CString};

#[test]
fn parser_slices_preserve_optional_values_and_flag_boundaries() {
    let spec = args_parse {
        template: c"ao::r:",
        lower: 0,
        upper: -1,
        cb: None,
    };
    /// (argv, -o value, whether -a is set, remaining positional arguments)
    type ParseCase<'a> = (&'a [&'a [u8]], Option<&'a [u8]>, bool, &'a [&'a [u8]]);
    let cases: &[ParseCase] = &[
        (&[b"-o"], None, false, &[]),
        (&[b"-o", b"-a"], None, true, &[]),
        (&[b"-o", b"--", b"-a"], None, false, &[b"-a"]),
        (&[b"-o", b"-7"], Some(b"-7"), false, &[]),
        (&[b"-o", b"-"], Some(b"-"), false, &[]),
        (&[b"-o", b""], Some(b""), false, &[]),
        (
            &[b"-aoRAW\xff", b"tail"],
            Some(b"RAW\xff"),
            true,
            &[b"tail"],
        ),
        (&[b"", b"-a"], None, false, &[b"", b"-a"]),
        (&[b"-", b"-a"], None, false, &[b"-", b"-a"]),
    ];
    for &(input, optional, has_a, positional) in cases {
        let argv: Vec<_> = std::iter::once(b"test".as_slice())
            .chain(input.iter().copied())
            .map(|bytes| CString::new(bytes).unwrap())
            .collect();
        let values: Vec<_> = argv.iter().map(|text| ParseValue::String(text)).collect();
        let parsed = args_parse(&spec, &values).unwrap();
        assert_eq!(
            args_last_string(&parsed, b'o').map(CStr::to_bytes),
            optional,
            "{input:?}"
        );
        assert_eq!(
            args_flags(&parsed).any(|flag| flag == b'a'),
            has_a,
            "{input:?}"
        );
        let actual: Vec<_> = parsed
            .values
            .iter()
            .map(|value| value.as_string().expect("string argument").to_bytes())
            .collect();
        assert_eq!(actual, positional, "{input:?}");
    }
    let values = [
        ParseValue::String(c"test"),
        ParseValue::String(c"-a"),
        ParseValue::String(c"-?"),
    ];
    assert!(args_parse(&spec, &values[..2]).is_ok());
    assert!(matches!(
        args_parse(&spec, &values),
        Err(ArgsParseError::Usage)
    ));
    let required = args_parse { lower: 1, ..spec };
    assert!(args_parse(&required, &[]).is_ok());
    assert!(args_parse(&required, &values[..1]).is_err());
}

#[test]
fn argument_domains_match_translated_c_baseline() {
    assert_eq!(size_of::<args_parse_type>(), 4);
    assert_eq!(align_of::<args_parse_type>(), 4);
    assert_eq!(ARGS_PARSE_INVALID, 0);
    assert_eq!(ARGS_PARSE_COMMANDS, 3);
}

fn cstring(value: &str) -> CString {
    CString::new(value).expect("test input contains no NUL")
}

fn error_message(error: ArgumentValueError) -> &'static [u8] {
    error.message().to_bytes()
}

#[test]
fn number_helper_preserves_syntax_bounds_and_diagnostics() {
    let minimum = cstring("-9223372036854775808");
    let maximum = cstring("9223372036854775807");
    let below = cstring("-9223372036854775809");
    let above = cstring("9223372036854775808");
    let signed = cstring("  +17");
    let malformed = cstring("17x");
    let empty = cstring("");

    assert_eq!(
        parse_number(minimum.as_c_str(), i64::MIN, i64::MAX),
        Ok(i64::MIN)
    );
    assert_eq!(
        parse_number(maximum.as_c_str(), i64::MIN, i64::MAX),
        Ok(i64::MAX)
    );
    assert_eq!(
        parse_number(below.as_c_str(), i64::MIN, i64::MAX),
        Err(ArgumentValueError::TooSmall)
    );
    assert_eq!(
        parse_number(above.as_c_str(), i64::MIN, i64::MAX),
        Err(ArgumentValueError::TooLarge)
    );
    assert_eq!(parse_number(signed.as_c_str(), 0, 20), Ok(17));
    assert_eq!(
        parse_number(malformed.as_c_str(), 0, 20),
        Err(ArgumentValueError::Invalid)
    );
    assert_eq!(
        parse_number(empty.as_c_str(), 0, 20),
        Err(ArgumentValueError::Invalid)
    );
    assert_eq!(parse_number(c"\x0b\x0c-0", -1, 1), Ok(0));
    for invalid in [c"-", c" +", c"+-5", c"5 ", c"99999999999999999999x"] {
        assert_eq!(
            parse_number(invalid, i64::MIN, i64::MAX),
            Err(ArgumentValueError::Invalid)
        );
    }
    assert_eq!(parse_number(c"0", 1, 0), Err(ArgumentValueError::Invalid));

    assert_eq!(error_message(ArgumentValueError::TooSmall), b"too small");
    assert_eq!(error_message(ArgumentValueError::TooLarge), b"too large");
    assert_eq!(error_message(ArgumentValueError::Invalid), b"invalid");
}
