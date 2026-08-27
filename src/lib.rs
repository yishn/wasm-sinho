extern crate self as sinho;

pub mod component;
pub mod renderer;
pub mod scope;
mod global;

pub use component::{
  CustomEvent, CustomEventOpts, Event, Prop, PropAttribute, Props, RustEvent,
};
pub use scope::{
  MaybeSignal, Mbs, flush_batch, use_batch, use_effect, use_effect_with_deps,
  use_memo, use_ref, use_signal,
};
