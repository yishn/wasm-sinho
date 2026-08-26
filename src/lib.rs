extern crate self as sinho;

pub mod component;
pub mod signals;

pub use component::{
  CustomEvent, CustomEventOpts, Event, Prop, PropAttribute, Props, RustEvent,
  Setup,
};
pub use signals::{
  flush_batch, use_batch, use_effect, use_effect_with_deps, use_memo, use_ref,
  use_ref_with_signal, use_signal,
};
pub use sinho_proc_macros::Props;

#[doc(hidden)]
pub mod __private {
  pub use js_sys::JsString;
}
