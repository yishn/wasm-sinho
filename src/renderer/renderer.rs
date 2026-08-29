use crate::{
  Source, provide_context,
  scope::{Context, SignalLike},
  use_context,
};
use std::cell::RefCell;
use web_sys::HtmlElement;

#[derive(Default)]
pub(super) struct RendererState {
  pub(super) component: Option<HtmlElement>,
  pub(super) svg: bool,
  pub(super) if_conditions: RefCell<Vec<Box<dyn SignalLike<Target = bool>>>>,
}

pub(super) fn use_renderer() -> Context<RendererState> {
  use_context()
}

pub(super) fn provide_renderer<U>(
  renderer: impl FnOnce(&RendererState) -> RendererState,
  f: impl FnOnce() -> U,
) -> U {
  provide_context(Source(renderer(&*use_renderer().get())), f)
}
