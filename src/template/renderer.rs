use crate::{
  Source,
  scope::{Context, SignalLike, provide_context, use_context},
};
use std::{cell::RefCell, rc::Rc};
use web_sys::HtmlElement;

/// Internal rendering context propagated through templates.
#[doc(hidden)]
#[derive(Default, Clone)]
pub struct RendererState {
  /// The host element of the current component, when available.
  pub component_element: Option<HtmlElement>,
  /// Whether descendants are currently rendered in SVG mode.
  pub svg: bool,
  pub(crate) if_conditions: RefCell<Vec<Rc<dyn Fn() -> bool>>>,
}

/// Returns the internal rendering context.
#[doc(hidden)]
pub fn use_renderer_state() -> Context<RendererState> {
  use_context()
}

pub(crate) fn provide_renderer_state<U>(
  renderer: impl FnOnce(&RendererState) -> RendererState,
  f: impl FnOnce() -> U,
) -> U {
  provide_context(Source::new(renderer(&*use_renderer_state().get())), f)
}
