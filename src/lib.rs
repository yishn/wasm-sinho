extern crate self as sinho;

pub mod component;
pub mod scope;

pub use component::{
  CustomEvent, CustomEventOpts, Event, Prop, PropAttribute, Props, RustEvent,
};
pub use scope::{
  flush_batch, use_batch, use_effect, use_effect_with_deps, use_memo, use_ref,
  use_ref_with_signal, use_signal,
};
