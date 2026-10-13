extern crate self as sinho;

mod component;
mod scope;

/// Template primitives and utilities for building component output.
pub mod template;

/// Hooks and reactive primitives for component state and effects.
pub mod hooks {
  pub use super::component::{
    use_context, use_effect, use_effect_once, use_effect_with_deps,
  };

  pub use super::scope::{
    Cleanup, Deps, RefSignal, Signal, SignalAndThen, SignalMap, SignalMapRef,
    SignalRef, SignalSetter, flush_batch, use_batch, use_memo, use_memo_eq,
    use_ref, use_ref_from_signal, use_signal,
  };
}

pub use component::{
  AttributeType, Component, Context, ContextProp, EventOpts, EventProp,
  EventPropGeneric, JsConversion, Prop, PropAttribute, Props, RustEvent, Setup,
  export_component,
};
pub use scope::{GenericSignalLike, IntoSignalLike, SignalLike, Source};

use wasm_bindgen::prelude::wasm_bindgen;

#[wasm_bindgen(typescript_custom_section)]
const TYPES: &'static str = include_str!("./types.d.ts");
