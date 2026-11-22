//! Style evaluation over scoped option access, without holding a component
//! borrow across format callbacks.

use crate::format::{format_create, format_expand_cstring};
use crate::grid::grid_default_cell;
use crate::options::{options_entry, options_is_string, OptionsScope, OPTIONS_TABLE_IS_COLOUR};
use crate::shared::format::{format_tree, FORMAT_NOJOBS};
use crate::shared::grid::grid_cell;
use crate::shared::style::style;
use crate::style::{style_parse, style_parse_colour, style_set};
use std::ffi::{CStr, CString};

/// Apply a style option to a cell: fg/bg/us replace the cell's colours unless
/// default, and attributes are added.
///
/// Format callbacks may inspect or shadow an inherited option. They must keep
/// the resolved entry alive during evaluation, as required by the existing
/// option-style evaluator. No entry pointer escapes; the resolved owner
/// identifies an inherited entry even if a callback adds an override or changes
/// the receiver's parent.
pub fn style_apply_with_options(
    cell: &mut grid_cell,
    key: &CStr,
    context: Option<&mut format_tree>,
    scope: &OptionsScope,
) {
    let parsed = match context {
        Some(context) => style_resolve_with_options(key, Some(context), scope),
        None => {
            let mut owned_context = None;
            style_resolve_with_options_lazy(
                key,
                &mut owned_context,
                || format_create(None, None, 0, FORMAT_NOJOBS),
                scope,
            )
        }
    };
    apply_resolved_style(cell, parsed);
}

/// Like [`style_apply_with_options`], but constructs the `format_tree` only if
/// the resolved option contains `#{` format escapes.
pub fn style_apply_with_options_lazy(
    cell: &mut grid_cell,
    key: &CStr,
    context: &mut Option<Box<format_tree>>,
    make_context: impl FnOnce() -> Box<format_tree>,
    scope: &OptionsScope,
) {
    let parsed = style_resolve_with_options_lazy(key, context, make_context, scope);
    apply_resolved_style(cell, parsed);
}

fn apply_resolved_style(cell: &mut grid_cell, parsed: Option<style>) {
    *cell = grid_default_cell;
    let parsed = parsed.unwrap_or(crate::style::parsing::style_default);
    if parsed.gc.fg != 8 {
        cell.fg = parsed.gc.fg;
    }
    if parsed.gc.bg != 8 {
        cell.bg = parsed.gc.bg;
    }
    if parsed.gc.us != 8 {
        cell.us = parsed.gc.us;
    }
    cell.attr |= parsed.gc.attr;
}

/// Resolve a style to a value, releasing option access before format evaluation.
pub fn style_resolve_with_options(
    key: &CStr,
    context: Option<&mut format_tree>,
    scope: &OptionsScope,
) -> Option<style> {
    let resolved = scope
        .resolve(key, false)?
        .with_entry(key, style_snapshot)
        .expect("resolved style entry remains live")?;
    match resolved {
        Ok(parsed) => parsed,
        Err((value, colour)) => {
            let text = if let Some(context) = context {
                format_expand_cstring(context, &value)
            } else {
                value
            };
            style_parse_text(&text, colour)
        }
    }
}

fn style_resolve_with_options_lazy(
    key: &CStr,
    context: &mut Option<Box<format_tree>>,
    make_context: impl FnOnce() -> Box<format_tree>,
    scope: &OptionsScope,
) -> Option<style> {
    let resolved = scope
        .resolve(key, false)?
        .with_entry(key, style_snapshot)
        .expect("resolved style entry remains live")?;
    match resolved {
        Ok(parsed) => parsed,
        Err((value, colour)) => {
            let ft = context.get_or_insert_with(make_context);
            let text = format_expand_cstring(ft, &value);
            style_parse_text(&text, colour)
        }
    }
}

/// Literal values are parsed and cached in place; values containing `#{` are
/// returned for expansion once option access is released.
fn style_snapshot(entry: &mut options_entry) -> Option<Result<Option<style>, (CString, bool)>> {
    if options_is_string(entry) == 0 {
        return None;
    }
    if let Some(style) = entry.style {
        return Some(Ok(Some(style)));
    }
    let value = entry.value.string_ptr().expect("string option");
    let colour = entry
        .tableentry_ptr()
        .is_some_and(|table| table.flags & OPTIONS_TABLE_IS_COLOUR != 0);
    if value.to_bytes().windows(2).any(|bytes| bytes == b"#{") {
        return Some(Err((value.to_owned(), colour)));
    }
    let parsed = style_parse_text(value, colour);
    entry.style = parsed;
    Some(Ok(parsed))
}

fn style_parse_text(text: &CStr, colour: bool) -> Option<style> {
    let mut sy = style::default();
    style_set(&mut sy, &grid_default_cell);
    let failed = if colour {
        style_parse_colour(&mut sy, &grid_default_cell, text)
    } else {
        style_parse(&mut sy, &grid_default_cell, text)
    };
    (failed == 0).then_some(sy)
}
