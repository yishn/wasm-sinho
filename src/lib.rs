extern crate self as sinho;

mod global;

pub mod component;
pub mod scope;
pub mod template;

pub use component::{
  Component, CustomEvent, CustomEventOpts, EventProp, Prop, PropAttribute, Props,
  RustEvent, use_effect, use_effect_once, use_effect_with_deps,
};
pub use scope::{
  IntoSignalLike, SignalLike, Source, flush_batch, use_batch, use_memo,
  use_memo_eq, use_ref, use_signal,
};
pub use template::{Else, ElseIf, For, If, Portal, Styles, Template};
