use super::{EventOpts, RustEvent};
use crate::{
  IntoSignalLike, SignalLike, Source, template::use_renderer_state, use_memo,
};
use std::{any::type_name, cell::RefCell, rc::Rc};
use wasm_bindgen::{JsCast, JsValue, UnwrapThrowExt, prelude::Closure};
use web_sys::HtmlElement;

struct ContextDetails<T>(Box<dyn Fn(Rc<dyn SignalLike<Target = Option<T>>>)>);

type ContextEvent<T> = RustEvent<ContextDetails<T>>;

fn event_name<T>() -> String {
  "sinho-context-".to_owned() + type_name::<T>()
}

pub(super) fn provide_context<T>(
  element: &HtmlElement,
  value: impl IntoSignalLike<Target = Option<T>>,
) where
  T: 'static,
{
  let signal =
    Rc::new(value.into_signal_like()) as Rc<dyn SignalLike<Target = Option<T>>>;

  let listener = Closure::<dyn FnMut(JsValue)>::new(move |evt: JsValue| {
    let evt = evt.dyn_into::<ContextEvent<T>>().unwrap_throw();

    if let Some(_) = &*signal.get() {
      evt.stop_propagation();
      (evt.detail().0)(signal.clone());
    }
  });

  element
    .add_event_listener_with_callback(
      &event_name::<T>(),
      &listener.into_js_value().unchecked_into(),
    )
    .unwrap_throw();
}

pub fn use_context<T>() -> impl SignalLike<Target = T> + Copy + 'static
where
  T: Default + 'static,
{
  let renderer = use_renderer_state();
  let element = renderer
    .get()
    .component_element
    .as_ref()
    .unwrap_throw()
    .clone();

  let signal = use_memo(move || {
    let result = Rc::new(RefCell::new(
      Rc::new(Source::new(None)) as Rc<dyn SignalLike<Target = Option<T>>>
    ));

    let evt = ContextEvent::new(
      event_name::<T>().into(),
      EventOpts::new(ContextDetails(Box::new({
        let result = result.clone();

        move |value: Rc<dyn SignalLike<Target = Option<T>>>| {
          *result.borrow_mut() = value;
        }
      })))
      .bubbles(true)
      .composed(true),
      None,
      None,
    );

    element.dispatch_event(&evt).unwrap_throw();
    drop(evt);

    if result.borrow().get().is_none() {
      *result.borrow_mut() = Rc::new(Source::new(Some(T::default())))
        as Rc<dyn SignalLike<Target = Option<T>>>;
    }

    Rc::into_inner(result).unwrap_throw().into_inner()
  });

  signal
    .and_then(|x| x.clone())
    .map_ref(|x| x.as_ref().unwrap_throw())
}
