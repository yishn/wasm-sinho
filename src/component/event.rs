use super::JsConversion;
use crate::{
  Source,
  scope::{RefSignal, SignalLike, SignalRef, use_ref},
  template::use_renderer_state,
};
use js_sys::{Function, JsGeneric, JsString};
use std::{any::Any, fmt::Debug, marker::PhantomData, ops::Deref, rc::Rc};
use wasm_bindgen::{
  JsCast, JsError, JsValue, UnwrapThrowExt,
  prelude::{Closure, wasm_bindgen},
};
use web_sys::{Event, Node};

#[wasm_bindgen(module = "/src/component/event.js")]
extern "C" {
  #[wasm_bindgen(
    js_name = "RustEvent",
    reexport = "RustEvent",
    skip_typescript
  )]
  fn __RustEvent();

  #[wasm_bindgen(js_name = "RustEvent", extends = web_sys::Event)]
  #[derive(Debug, Clone, PartialEq, Eq)]
  type _RustEvent;

  #[wasm_bindgen(constructor)]
  pub fn new(
    name: &JsString,
    detail: __SinhoRustEventDetail,
    bubbles: bool,
    cancelable: bool,
    composed: bool,
  ) -> _RustEvent;

  #[wasm_bindgen(method, js_name = "_borrowDetail")]
  pub fn borrow_detail(
    this: &_RustEvent,
    f: &mut dyn FnMut(&__SinhoRustEventDetail),
  );

  #[wasm_bindgen(js_name = "createEventProp")]
  fn create_event_prop(name: Option<JsString>) -> JsValue;

  #[wasm_bindgen(js_name = "dispatchEvent")]
  fn dispatch_event(node: &Node, evt: &JsValue) -> bool;
}

/// Options supplied when dispatching an event.
#[derive(Debug, Clone)]
pub struct EventOpts<T> {
  detail: T,
  bubbles: bool,
  cancelable: bool,
  composed: bool,
}

impl<T> EventOpts<T> {
  /// Creates event options with the supplied detail value.
  pub fn new(detail: T) -> Self {
    Self {
      detail,
      bubbles: false,
      cancelable: false,
      composed: false,
    }
  }

  /// Sets whether the event bubbles.
  pub fn bubbles(mut self, value: bool) -> Self {
    self.bubbles = value;
    self
  }

  /// Sets whether the event is cancelable.
  pub fn cancelable(mut self, value: bool) -> Self {
    self.cancelable = value;
    self
  }

  /// Sets whether the event crosses shadow DOM boundaries.
  pub fn composed(mut self, value: bool) -> Self {
    self.composed = value;
    self
  }
}

#[wasm_bindgen(skip_typescript)]
#[allow(dead_code)]
struct __SinhoRustEventDetail {
  detail: Rc<dyn Any>,
  from_js: Option<
    RefSignal<Option<Box<dyn Fn(JsValue) -> Result<Rc<dyn Any>, JsValue>>>>,
  >,
  to_js: Option<RefSignal<Option<Box<dyn Fn(&dyn Any) -> JsValue>>>>,
}

#[wasm_bindgen]
#[allow(dead_code)]
impl __SinhoRustEventDetail {
  fn new<T>(
    detail: T,
    from_js: Option<
      RefSignal<Option<Box<dyn Fn(JsValue) -> Result<Rc<dyn Any>, JsValue>>>>,
    >,
    to_js: Option<RefSignal<Option<Box<dyn Fn(&dyn Any) -> JsValue>>>>,
  ) -> Self
  where
    T: 'static,
  {
    Self {
      detail: Rc::new(detail),
      from_js,
      to_js,
    }
  }

  fn detail(&self) -> Rc<dyn Any> {
    self.detail.clone()
  }

  #[wasm_bindgen(js_name = "getDetail")]
  pub fn detail_js(&self) -> Result<JsValue, JsError> {
    if let Some(to_js) = self.to_js.as_ref()
      && let Some(to_js) = &*to_js.get()
    {
      Ok(to_js(&*self.detail))
    } else {
      Err(JsError::new("cannot get detail"))
    }
  }

  #[wasm_bindgen(js_name = "setDetail")]
  pub fn set_detail_js(&mut self, detail: JsValue) -> Result<(), JsError> {
    if let Some(from_js) = self.from_js.as_ref()
      && let Some(from_js) = &*from_js.get()
    {
      self.detail =
        from_js(detail).map_err(|_| JsError::new("cannot set detail"))?;
      Ok(())
    } else {
      Err(JsError::new("cannot set detail"))
    }
  }
}

/// An event value represented in Rust.
#[repr(transparent)]
pub struct RustEvent<T> {
  js: _RustEvent,
  phantom: PhantomData<T>,
}

impl<T> RustEvent<T>
where
  T: 'static,
{
  pub(super) fn new(
    name: &JsString,
    opts: EventOpts<T>,
    from_js: Option<
      RefSignal<Option<Box<dyn Fn(JsValue) -> Result<Rc<dyn Any>, JsValue>>>>,
    >,
    to_js: Option<RefSignal<Option<Box<dyn Fn(&dyn Any) -> JsValue>>>>,
  ) -> Self {
    let js = _RustEvent::new(
      name,
      __SinhoRustEventDetail::new(opts.detail, from_js, to_js),
      opts.bubbles,
      opts.cancelable,
      opts.composed,
    );

    Self {
      js,
      phantom: PhantomData,
    }
  }

  /// Returns the event detail value.
  pub fn detail(&self) -> Rc<T> {
    let mut detail = None;

    self.js.borrow_detail(&mut |d| {
      detail = Some(
        d.detail()
          .downcast::<T>()
          .expect_throw("type mismatch")
          .clone(),
      );
    });

    detail.expect_throw("event detail not found")
  }
}

impl<T> Debug for RustEvent<T> {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    f.debug_struct("Event").field("js", &self.js).finish()
  }
}

impl<T> Clone for RustEvent<T> {
  fn clone(&self) -> Self {
    Self {
      js: self.js.clone(),
      phantom: self.phantom.clone(),
    }
  }
}

impl<T> Deref for RustEvent<T> {
  type Target = Event;

  fn deref(&self) -> &Self::Target {
    &self.js
  }
}

impl<T> AsRef<_RustEvent> for RustEvent<T> {
  fn as_ref(&self) -> &_RustEvent {
    self.js.as_ref()
  }
}

impl<T> AsRef<JsValue> for RustEvent<T> {
  fn as_ref(&self) -> &JsValue {
    &self.js
  }
}

impl<T> From<RustEvent<T>> for JsValue {
  fn from(value: RustEvent<T>) -> Self {
    value.js.into()
  }
}

impl<T> JsCast for RustEvent<T> {
  fn instanceof(val: &JsValue) -> bool {
    <_RustEvent as JsCast>::instanceof(val)
  }

  fn unchecked_from_js(val: JsValue) -> Self {
    Self {
      js: <_RustEvent as JsCast>::unchecked_from_js(val),
      phantom: PhantomData,
    }
  }

  fn unchecked_from_js_ref(val: &JsValue) -> &Self {
    // SAFETY: `RustEvent` is `repr(transparent)` over `_RustEvent`;
    // `PhantomData` is zero-sized, so the reference layouts are identical.
    unsafe {
      &*(<_RustEvent as JsCast>::unchecked_from_js_ref(val) as *const _
        as *const Self)
    }
  }
}

/// A typed event property for component communication.
pub struct EventProp<T> {
  pub(super) js_name: RefSignal<Option<JsString>>,
  pub(super) value: RefSignal<Option<Function<fn(JsValue) -> JsValue>>>,
  pub(super) from_js:
    RefSignal<Option<Box<dyn Fn(JsValue) -> Result<Rc<dyn Any>, JsValue>>>>,
  pub(super) to_js: RefSignal<Option<Box<dyn Fn(&dyn Any) -> JsValue>>>,
  phantom: PhantomData<T>,
}

impl<T> EventProp<T>
where
  T: 'static,
{
  /// Creates an event property.
  pub fn new() -> Self {
    let value = use_ref(None);

    Self {
      js_name: use_ref(None),
      value,
      from_js: use_ref(None),
      to_js: use_ref(None),
      phantom: PhantomData,
    }
  }

  /// Sets the JavaScript event name.
  pub fn js_name(self, value: impl Into<JsString>) -> Self {
    self.js_name.set(Source::new(Some(value.into())));
    self
  }

  /// Configures the event detail's default JavaScript conversion.
  pub fn default_js_conversion(self) -> Self
  where
    T: JsConversion,
  {
    self.from_js.set(Source::new(Some(Box::new(|x: JsValue| {
      T::from_js(x.clone().unchecked_into::<T::JsType>())
        .map(|x| Rc::new(x) as Rc<dyn Any>)
        .map_err(|_| x)
    })
      as Box<dyn Fn(JsValue) -> Result<Rc<dyn Any>, JsValue>>)));
    self.to_js.set(Source::new(Some(Box::new(|x: &dyn Any| {
      x.downcast_ref::<T>().unwrap().to_js().into()
    })
      as Box<dyn Fn(&dyn Any) -> JsValue>)));
    self
  }

  /// Configures custom JavaScript conversions for the event detail.
  pub fn js_conversion<J>(
    self,
    from_js: impl Fn(J) -> Result<T, J> + 'static,
    to_js: impl Fn(&T) -> J + 'static,
  ) -> Self
  where
    J: JsGeneric,
  {
    self
      .from_js
      .set(Source::new(Some(Box::new(move |x: JsValue| {
        from_js(x.clone().unchecked_into::<J>())
          .map(|x| Rc::new(x) as Rc<dyn Any>)
          .map_err(|_| x)
      })
        as Box<dyn Fn(JsValue) -> Result<Rc<dyn Any>, JsValue>>)));
    self
      .to_js
      .set(Source::new(Some(Box::new(move |x: &dyn Any| {
        to_js(x.downcast_ref::<T>().unwrap()).into()
      })
        as Box<dyn Fn(&dyn Any) -> JsValue>)));

    self
  }

  /// Completes event-property configuration.
  pub fn finish(self) -> Self {
    self
  }

  /// Dispatches this event with the supplied options.
  pub fn dispatch(&self, opts: EventOpts<T>) -> bool {
    let renderer_state = use_renderer_state();

    if let Some(html_element) = renderer_state.get().component_element.as_ref()
    {
      let evt = RustEvent::new(
        &self.js_name.get().clone().unwrap_or_default(),
        opts,
        Some(self.from_js),
        Some(self.to_js),
      );

      dispatch_event(html_element, &evt)
    } else {
      true
    }
  }

  /// Sets this event's listener.
  pub fn set(&self, f: impl Fn(&RustEvent<T>) + 'static) {
    let closure = Closure::<dyn Fn(JsValue)>::own(move |x: JsValue| {
      f(x.dyn_ref::<RustEvent<T>>().expect_throw("type mismatch"));
    });

    self
      .value
      .force_set(Source::new(Some(closure.into_js_value().unchecked_into())));
  }

  /// Removes this event's listener.
  pub fn unset(&self) {
    self.value.set(Source::new(None));
  }

  /// Uses another event property as this property's listener.
  pub fn set_event(&self, prop: EventProp<T>) {
    self.value.set(prop);
  }
}

impl<T> SignalLike for EventProp<T>
where
  T: 'static,
{
  type Target = Option<Function<fn(JsValue) -> JsValue>>;

  fn get(&self) -> SignalRef<Self::Target> {
    self.value.get()
  }
}

impl<T> Debug for EventProp<T> {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    f.debug_struct("Event")
      .field("js_name", &self.js_name)
      .field("value", &self.value)
      .field("from_js", &self.from_js)
      .field("to_js", &self.to_js)
      .finish()
  }
}

impl<T> Clone for EventProp<T> {
  fn clone(&self) -> Self {
    Self {
      js_name: self.js_name.clone(),
      value: self.value.clone(),
      from_js: self.from_js.clone(),
      to_js: self.to_js.clone(),
      phantom: self.phantom.clone(),
    }
  }
}

impl<T> Copy for EventProp<T> {}

impl<T> Default for EventProp<T>
where
  T: 'static,
{
  fn default() -> Self {
    Self::new()
  }
}

impl<T> From<EventProp<T>> for JsValue
where
  T: 'static,
{
  fn from(event: EventProp<T>) -> Self {
    create_event_prop(event.js_name.get().clone())
  }
}

#[doc(hidden)]
/// A generic event property.
pub trait EventPropGeneric {
  type Generic;
}

impl<T> EventPropGeneric for EventProp<T> {
  type Generic = T;
}
