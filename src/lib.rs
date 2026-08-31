extern crate self as sinho;

mod global;

pub mod component;
pub mod template;
pub mod scope;

pub use component::{
  Component, CustomEvent, CustomEventOpts, Event, Prop, PropAttribute, Props,
  RustEvent, use_effect, use_effect_once, use_effect_with_deps,
};
pub use scope::{
  Source, flush_batch, use_batch, use_memo, use_ref, use_signal,
};
pub use template::*;
