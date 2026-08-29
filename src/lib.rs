extern crate self as sinho;

mod global;

pub mod component;
pub mod renderer;
pub mod scope;

pub use component::{
  Component, CustomEvent, CustomEventOpts, Event, Prop, PropAttribute, Props,
  RustEvent,
};
pub use scope::{
  Source, flush_batch, provide_context, use_batch, use_context, use_effect,
  use_effect_once, use_effect_with_deps, use_memo, use_ref, use_signal,
};
