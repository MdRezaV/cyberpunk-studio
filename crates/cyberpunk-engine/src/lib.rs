//! The Cyberpunk image effects engine.
//!
//! A pure Rust port of the original Python engine: the same effects, the same
//! fixed pipeline order, the same parameter schema. No UI dependencies — the
//! engine can be driven from the desktop app, from tests or from a script.

pub mod effects;
pub mod params;
pub mod pipeline;
pub mod presets;
pub mod quantize;

pub use effects::BlendMode;
pub use params::{
    apply_preset, parse_hex, parse_palette, param_groups, spec_for, state_from_preset, EffectGroup,
    ParamKind, ParamSpec, StudioState, Value, SCHEMA_VERSION,
};
pub use pipeline::{histogram, process, process_state, seed_for, EngineParams, PipelineCache};
pub use quantize::{Dither, QuantMethod};

/// The schema of every effect group, ready to be handed to the frontend.
#[derive(Clone, Debug, serde::Serialize)]
pub struct Schema {
    pub version: &'static str,
    pub groups: Vec<EffectGroup>,
}

/// Return the full parameter schema.
pub fn schema() -> Schema {
    Schema {
        version: SCHEMA_VERSION,
        groups: param_groups(),
    }
}
