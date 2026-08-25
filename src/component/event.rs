use js_sys::JsString;
use std::{any::Any, fmt::Debug, marker::PhantomData, ops::Deref, rc::Rc};
use wasm_bindgen::{JsCast, JsValue, UnwrapThrowExt, prelude::wasm_bindgen};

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
}

pub trait Event: JsCast + AsRef<web_sys::Event> + 'static {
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

impl<T> Event for CustomEvent<T>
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

impl<T> Event for RustEvent<T>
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
