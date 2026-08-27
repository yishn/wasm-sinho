
use crate::scope::SignalLike;
use std::{cell::RefCell, thread::LocalKey};
use web_sys::HtmlElement;

#[derive(Default)]
pub(super) struct RendererState {
  component: Option<HtmlElement>,
  svg: bool,
  if_condition: Vec<Box<dyn SignalLike<Target = bool>>>,
}

thread_local! {
  static _RENDERER_STATE: RefCell<RendererState> = RefCell::new(RendererState::default());
}

pub(super) static RENDERER_STATE: &'static LocalKey<RefCell<RendererState>> =
  &_RENDERER_STATE;
