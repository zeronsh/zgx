//! OpenType GPOS lookups.

use crate::hb::ot_layout_gsubgpos::OT::hb_ot_apply_context_t;
use read_fonts::{tables::gpos::ValueFormat, FontData};

mod cursive;
mod mark;
mod pair;
mod single;

#[allow(unused_assignments)]
fn apply_value(
    ctx: &mut hb_ot_apply_context_t,
    idx: usize,
    data: &FontData,
    mut offset: usize,
    format: ValueFormat,
) -> Option<bool> {
    let pos = &mut ctx.buffer.pos[idx];
    let is_horizontal = ctx.buffer.direction.is_horizontal();
    let mut worked = false;
    macro_rules! read_value {
        () => {{
            let value = data.read_at::<i16>(offset).ok()? as i32;
            worked |= value != 0;
            offset += 2;
            value
        }};
    }
    if format.contains(ValueFormat::X_PLACEMENT) {
        pos.x_offset += read_value!();
    }
    if format.contains(ValueFormat::Y_PLACEMENT) {
        pos.y_offset += read_value!();
    }
    if format.contains(ValueFormat::X_ADVANCE) {
        if is_horizontal {
            pos.x_advance += read_value!();
        } else {
            offset += 2;
        }
    }
    if format.contains(ValueFormat::Y_ADVANCE) {
        if !is_horizontal {
            pos.y_advance -= read_value!();
        } else {
            offset += 2;
        }
    }
    if !format.intersects(ValueFormat::ANY_DEVICE_OR_VARIDX) {
        return Some(worked);
    }
    if ctx.face.ot_tables.var_store.is_some() {
        // zgx: each delta in 16.16 fixed point (`OtTables::delta_fixed`),
        // rounded to whole units as before but for the advance's, which
        // keeps its fraction (`GlyphPosition::zgx_add_delta`).
        macro_rules! read_fixed {
            () => {{
                let rec_offset = data.read_at::<u16>(offset).ok()? as usize;
                offset += 2;
                let mut value = 0;
                // Offset is nullable
                if rec_offset != 0 {
                    let format = data.read_at::<u16>(rec_offset + 4).ok()?;
                    // DeltaFormat specifier for a VariationIndex table
                    // See <https://learn.microsoft.com/en-us/typography/opentype/spec/chapter2#device-and-variationindex-tables>
                    const VARIATION_INDEX_FORMAT: u16 = 0x8000;
                    if format == VARIATION_INDEX_FORMAT {
                        let outer = data.read_at::<u16>(rec_offset).ok()?;
                        let inner = data.read_at::<u16>(rec_offset + 2).ok()?;
                        // zgx: kept once worked out (`OtTables::delta_fixed`).
                        value = ctx.face.ot_tables.delta_fixed(outer, inner);
                    }
                }
                value
            }};
        }
        macro_rules! read_delta {
            () => {{
                let value = ((i64::from(read_fixed!()) + 0x8000) >> 16) as i32;
                worked |= value != 0;
                value
            }};
        }
        if format.contains(ValueFormat::X_PLACEMENT_DEVICE) {
            pos.x_offset += read_delta!();
        }
        if format.contains(ValueFormat::Y_PLACEMENT_DEVICE) {
            pos.y_offset += read_delta!();
        }
        if format.contains(ValueFormat::X_ADVANCE_DEVICE) {
            if is_horizontal {
                let whole = pos.zgx_add_delta(read_fixed!());
                worked |= whole != 0;
                pos.x_advance += whole;
            } else {
                offset += 2;
            }
        }
        if format.contains(ValueFormat::Y_ADVANCE_DEVICE) {
            if !is_horizontal {
                pos.y_advance -= read_delta!();
            } else {
                offset += 2;
            }
        }
    }
    Some(worked)
}
