use super::{EventOpts, RustEvent};
use crate::{
  GenericSignalLike, IntoSignalLike, SignalLike, template::use_renderer_state,
  scope::use_memo,
};
use js_sys::{Function, JsString};
use std::{cell::RefCell, rc::Rc, thread::LocalKey};
use wasm_bindgen::{
  JsCast, JsValue, UnwrapThrowExt,
  prelude::{Closure, wasm_bindgen},
};
use web_sys::{HtmlElement, Node};

#[wasm_bindgen(module = "/src/component/component.js")]
extern "C" {
  #[wasm_bindgen(js_name = "randomUUID")]
  fn random_uuid() -> JsString;
}

#[wasm_bindgen(module = "/src/template/element_builder.js")]
extern "C" {
  #[wasm_bindgen(js_name = addEventListener)]
  fn add_event_listener(node: &Node, name: &JsString, listener: &Function);
}

/// A value provided to descendant components through context.
pub struct Context<T> {
  name: JsString,
  default_value: Box<dyn Fn() -> T>,
}

impl<T> Context<T>
where
  T: 'static,
{
  /// Creates a context with a lazily evaluated default value.
  pub fn new(default_value: impl Fn() -> T + 'static) -> Self {
    Self {
      name: random_uuid(),
      default_value: Box::new(default_value),
    }
  }
}

/// Declares one or more thread-local component contexts.
#[macro_export]
macro_rules! create_context {
  {
    $(
      $( #[$meta:meta] )*
      $vis:vis static $name:ident: $T:ty = $expr:expr;
    )*
  } => {
    thread_local! {
      $(
        $( #[$meta] )*
        $vis static $name: $crate::component::Context<$T>
          = $crate::component::Context::new(|| $expr);
      )*
    }
  };
}

struct ContextDetails<T>(Box<dyn Fn(GenericSignalLike<Option<T>>)>);

type ContextEvent<T> = RustEvent<ContextDetails<T>>;

pub(super) fn provide_context<T>(
  element: &HtmlElement,
  context: &'static LocalKey<Context<T>>,
  value: impl IntoSignalLike<Target = Option<T>>,
) where
  T: 'static,
{
  let signal = value.into_generic_signal_like();

  let listener = Closure::<dyn FnMut(JsValue)>::new(move |evt: JsValue| {
    let evt = evt.dyn_into::<ContextEvent<T>>().unwrap_throw();

    if let Some(_) = &*signal.get() {
      evt.stop_propagation();
      (evt.detail().0)(signal.clone());
    }
  });

  add_event_listener(
    &element,
    &context.with(|context| context.name.clone()),
    &listener.into_js_value().unchecked_into(),
  );
}

/// Reads a value from the current component context.
pub fn use_context<T>(
  context: &'static LocalKey<Context<T>>,
) -> impl SignalLike<Target = T> + Copy + 'static
where
  T: 'static,
{
  let renderer = use_renderer_state();
  let element = renderer
    .get()
    .component_element
    .as_ref()
    .unwrap_throw()
    .clone();

  let signal = use_memo(move || {
    let result = Rc::new(RefCell::new(GenericSignalLike::source(None)));

    let evt = ContextEvent::new(
      &context.with(|context| context.name.clone()),
      EventOpts::new(ContextDetails(Box::new({
        let result = result.clone();

        move |value: GenericSignalLike<Option<T>>| {
          *result.borrow_mut() = value;
        }
      })))
      .bubbles(true)
      .composed(true),
      None,
      None,
    );

    element.dispatch_event(&evt).unwrap_throw();

    if result.borrow().get().is_none() {
      let default_value = context.with(|context| (context.default_value)());
      *result.borrow_mut() = GenericSignalLike::source(Some(default_value));
    }

    result.borrow().clone()
  });

  signal.flatten().map_ref(|x| x.as_ref().unwrap_throw())
}
