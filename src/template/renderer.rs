use crate::{
  Source,
  scope::{Context, SignalLike, provide_context, use_context},
};
use std::{cell::RefCell, rc::Rc};
use web_sys::HtmlElement;

#[derive(Default, Clone)]
pub(crate) struct RendererState {
  pub(crate) html_element: Option<HtmlElement>,
  pub(crate) svg: bool,
  pub(crate) if_conditions: RefCell<Vec<Rc<dyn Fn() -> bool>>>,
}

pub(crate) fn use_renderer_state() -> Context<RendererState> {
  use_context()
}

pub(crate) fn provide_renderer_state<U>(
  renderer: impl FnOnce(&RendererState) -> RendererState,
  f: impl FnOnce() -> U,
) -> U {
  provide_context(Source(renderer(&*use_renderer_state().get())), f)
}
