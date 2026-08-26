use crate::{
  signals::{RefSignal, Signal, SignalLike, SignalRef, SignalSetter},
  use_ref, use_signal,
};
use js_sys::{Function, JsString};
use std::{any::Any, fmt::Debug, marker::PhantomData, ops::Deref, rc::Rc};
use wasm_bindgen::{
  JsCast, JsValue, UnwrapThrowExt,
  prelude::{Closure, wasm_bindgen},
};

#[wasm_bindgen(module = "/src/component/event.js")]
extern "C" {
  #[wasm_bindgen(js_name = "createCustomEvent")]
  fn create_custom_event(
    name: JsString,
    detail: JsValue,
    bubbles: bool,
    cancelable: bool,
    composed: bool,
  ) -> web_sys::CustomEvent;

  #[wasm_bindgen(js_name = "RustEvent", extends = web_sys::CustomEvent)]
  type _RustEvent;

  #[wasm_bindgen(constructor)]
  fn create_rust_event(
    name: JsString,
    detail: RustEventDetail,
    bubbles: bool,
    cancelable: bool,
    composed: bool,
  ) -> _RustEvent;

  #[wasm_bindgen(method, js_name = "borrowDetail")]
  fn borrow_detail(this: &_RustEvent, f: &mut dyn FnMut(&RustEventDetail));

  #[wasm_bindgen(js_name = "createEvent")]
  fn create_event(name: Option<JsString>) -> JsValue;
}

pub trait EventType: JsCast + AsRef<web_sys::Event> + 'static {
  type Options;

  fn new(name: JsString, opts: Self::Options) -> Self;
}

#[derive(Debug, Clone)]
pub struct CustomEventOpts<T> {
  detail: T,
  bubbles: bool,
  cancelable: bool,
  composed: bool,
}

impl<T> CustomEventOpts<T> {
  pub fn new(detail: T) -> Self {
    Self {
      detail,
      bubbles: false,
      cancelable: false,
      composed: false,
    }
  }

  pub fn bubbles(mut self, value: bool) -> Self {
    self.bubbles = value;
    self
  }

  pub fn cancelable(mut self, value: bool) -> Self {
    self.cancelable = value;
    self
  }

  pub fn composed(mut self, value: bool) -> Self {
    self.composed = value;
    self
  }
}

#[repr(transparent)]
pub struct CustomEvent<T> {
  js: web_sys::CustomEvent,
  phantom: PhantomData<T>,
}

impl<T> CustomEvent<T>
where
  T: JsCast,
{
  pub fn detail(&self) -> T {
    T::unchecked_from_js(self.js.detail())
  }
}

impl<T> Deref for CustomEvent<T> {
  type Target = web_sys::CustomEvent;

  fn deref(&self) -> &Self::Target {
    &self.js
  }
}

impl<T> AsRef<web_sys::Event> for CustomEvent<T> {
  fn as_ref(&self) -> &web_sys::Event {
    self.js.as_ref()
  }
}

impl<T> AsRef<JsValue> for CustomEvent<T> {
  fn as_ref(&self) -> &JsValue {
    &self.js
  }
}

impl<T> From<CustomEvent<T>> for JsValue {
  fn from(value: CustomEvent<T>) -> Self {
    value.js.into()
  }
}

impl<T> JsCast for CustomEvent<T>
where
  T: JsCast,
{
  fn instanceof(val: &JsValue) -> bool {
    if !<web_sys::CustomEvent as JsCast>::instanceof(val) {
      return false;
    }

    let event = <web_sys::CustomEvent as JsCast>::unchecked_from_js_ref(val);
    T::instanceof(&event.detail())
  }

  fn unchecked_from_js(val: JsValue) -> Self {
    Self {
      js: <web_sys::CustomEvent as JsCast>::unchecked_from_js(val),
      phantom: PhantomData,
    }
  }

  fn unchecked_from_js_ref(val: &JsValue) -> &Self {
    // SAFETY: `CustomEvent<E>` is `repr(transparent)` over `web_sys::CustomEvent`;
    // `PhantomData<E>` is zero-sized, so the reference layouts are identical.
    unsafe {
      &*(<web_sys::CustomEvent as JsCast>::unchecked_from_js_ref(val)
        as *const _ as *const Self)
    }
  }
}

impl<T> EventType for CustomEvent<T>
where
  T: JsCast + 'static,
{
  type Options = CustomEventOpts<T>;

  fn new(name: JsString, opts: Self::Options) -> Self {
    Self {
      js: create_custom_event(
        name,
        opts.detail.into(),
        opts.bubbles,
        opts.cancelable,
        opts.composed,
      ),
      phantom: PhantomData,
    }
  }
}

#[wasm_bindgen]
#[derive(Debug, Clone)]
struct RustEventDetail(Rc<dyn Any>);

impl RustEventDetail {
  pub fn new<T>(value: T) -> Self
  where
    T: 'static,
  {
    Self(Rc::new(value))
  }
}

#[repr(transparent)]
pub struct RustEvent<T> {
  js: _RustEvent,
  phantom: PhantomData<T>,
}

impl<T> RustEvent<T>
where
  T: 'static,
{
  pub fn detail(&self) -> Rc<T> {
    let mut detail_clone = None;

    self.js.borrow_detail(&mut |detail| {
      detail_clone = Some(detail.clone());
    });

    Rc::downcast(detail_clone.unwrap_throw().0).expect_throw("type mismatch")
  }
}

impl<T> Deref for RustEvent<T> {
  type Target = web_sys::CustomEvent;

  fn deref(&self) -> &Self::Target {
    &self.js
  }
}

impl<T> AsRef<web_sys::Event> for RustEvent<T> {
  fn as_ref(&self) -> &web_sys::Event {
    self.js.deref().as_ref()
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
    // SAFETY: `RustEvent<E>` is `repr(transparent)` over `_RustEvent`;
    // `PhantomData<E>` is zero-sized, so the reference layouts are identical.
    unsafe {
      &*(<_RustEvent as JsCast>::unchecked_from_js_ref(val) as *const _
        as *const Self)
    }
  }
}

impl<T> EventType for RustEvent<T>
where
  T: 'static,
{
  type Options = CustomEventOpts<T>;

  fn new(name: JsString, opts: Self::Options) -> Self {
    Self {
      js: _RustEvent::create_rust_event(
        name,
        RustEventDetail::new(opts.detail),
        opts.bubbles,
        opts.cancelable,
        opts.composed,
      ),
      phantom: PhantomData,
    }
  }
}

pub struct Event<E> {
  name: RefSignal<Option<JsString>>,
  evt: (Signal<Option<(E, bool)>>, SignalSetter<Option<(E, bool)>>),
  value: RefSignal<Option<Function<fn(JsValue) -> JsValue>>>,
}

impl<E> Debug for Event<E> {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    f.debug_struct("Event")
      .field("name", &self.name)
      .field("evt", &self.evt)
      .field("listener", &self.value)
      .finish()
  }
}

impl<E> Clone for Event<E> {
  fn clone(&self) -> Self {
    Self {
      name: self.name.clone(),
      evt: self.evt.clone(),
      value: self.value.clone(),
    }
  }
}

impl<E> Copy for Event<E> {}

impl<E> Event<E>
where
  E: EventType,
{
  pub fn new() -> Self {
    Self {
      name: use_ref(None),
      evt: use_signal(None),
      value: use_ref(None),
    }
  }

  pub fn js_name(self, value: impl Into<JsString>) -> Self {
    self.name.set(Some(value.into()));
    self
  }

  pub fn finish(self) -> Self {
    self
  }

  pub fn dispatch(&self, arg: E::Options) -> bool {
    self.evt.1.force_set(Some((
      E::new(self.name.get().clone().unwrap_or_default(), arg),
      true,
    )));
    let result = self.evt.0.get().as_ref().unwrap_throw().1;
    self.evt.1.force_set(None);

    result
  }

  pub fn set<F>(&self, f: F)
  where
    F: Fn(&E) + 'static,
  {
    let closure = Closure::<dyn Fn(JsValue)>::own(move |x: JsValue| {
      f(x.dyn_ref::<E>().expect_throw("type mismatch"));
    });

    self
      .value
      .set(Some(closure.into_js_value().dyn_into().unwrap_throw()));
  }

  pub fn unset(&self) {
    self.value.set(None);
  }

  pub fn set_event(&self, f: Event<E>) {
    self.value.set_signal(f);
  }
}

impl<E> SignalLike for Event<E>
where
  E: 'static,
{
  type Target = Option<Function<fn(JsValue) -> JsValue>>;

  fn get(&self) -> SignalRef<Self::Target> {
    self.value.get()
  }
}

impl<E> From<Event<E>> for JsValue
where
  E: 'static,
{
  fn from(event: Event<E>) -> Self {
    create_event(event.name.get().clone())
  }
}
