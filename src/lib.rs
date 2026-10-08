extern crate self as sinho;

mod global;

pub mod component;
pub mod scope;
pub mod template;

pub use component::{
  Component, EventOpts, EventProp, Prop, PropAttribute, Props, RustEvent,
  use_effect, use_effect_once, use_effect_with_deps,
};
pub use scope::{
  Context, IntoSignalLike, SignalLike, Source, flush_batch, provide_context,
  use_batch, use_context, use_memo, use_memo_eq, use_ref, use_ref_from_signal,
  use_signal,
};
pub use template::{
  Else, ElseIf, For, If, InlineStyle, Portal, Style, Template,
};

use wasm_bindgen::prelude::wasm_bindgen;

#[wasm_bindgen(typescript_custom_section)]
const TYPES: &'static str = include_str!("./types.d.ts");
