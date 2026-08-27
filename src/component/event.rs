use crate::{
  Mbs,
  scope::{RefSignal, SignalLike, SignalRef},
  use_ref,
};
use js_sys::{Boolean, Function, JsString, Undefined};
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
  fn create_event(
    name: Option<JsString>,
    set_dispatch: Function<fn(Function<fn(JsValue) -> Boolean>) -> Undefined>,
  ) -> JsValue;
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

impl<T> Debug for CustomEvent<T> {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    f.debug_struct("CustomEvent").field("js", &self.js).finish()
  }
}

impl<T> Clone for CustomEvent<T> {
  fn clone(&self) -> Self {
    Self {
      js: self.js.clone(),
      phantom: self.phantom.clone(),
    }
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
  pub(super) js_name: RefSignal<Option<JsString>>,
  pub(super) value: RefSignal<Option<Function<fn(JsValue) -> JsValue>>>,
  dispatch: RefSignal<Option<Function<fn(JsValue) -> Boolean>>>,
  phantom: PhantomData<E>,
}

impl<E> Event<E>
where
  E: EventType,
{
  pub fn new() -> Self {
    let dispatch =
      use_ref::<Option<Function<fn(JsValue) -> Boolean>>>(Mbs::new(None));
    let value = use_ref(Mbs::new(None));

    Self {
      js_name: use_ref(Mbs::new(None)),
      dispatch,
      value,
      phantom: PhantomData,
    }
  }

  pub fn js_name(self, value: impl Into<JsString>) -> Self {
    self.js_name.set(Mbs::new(Some(value.into())));
    self
  }

  pub fn finish(self) -> Self {
    self
  }

  pub fn dispatch(&self, opts: E::Options) -> bool {
    if let Some(dispatch) = self.dispatch.get().deref() {
      let cont = dispatch.call(
        &JsValue::UNDEFINED,
        (&E::new(self.js_name.get().clone().unwrap_or_default(), opts).into(),),
      );

      return cont.ok().and_then(|cont| cont.as_bool()).unwrap_or(true);
    }

    true
  }

  pub fn set<F>(&self, f: F)
  where
    F: Fn(&E) + 'static,
  {
    let closure = Closure::<dyn Fn(JsValue)>::own(move |x: JsValue| {
      f(x.dyn_ref::<E>().expect_throw("type mismatch"));
    });

    self.value.force_set(Mbs::new(Some(
      closure.into_js_value().dyn_into().unwrap_throw(),
    )));
  }

  pub fn unset(&self) {
    self.value.set(Mbs::new(None));
  }

  pub fn set_event(&self, f: Event<E>) {
    self.value.set(Mbs::signal(f));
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

impl<E> Debug for Event<E> {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    f.debug_struct("Event")
      .field("js_name", &self.js_name)
      .field("dispatch", &self.dispatch)
      .field("value", &self.value)
      .finish()
  }
}

impl<E> Clone for Event<E> {
  fn clone(&self) -> Self {
    Self {
      js_name: self.js_name.clone(),
      dispatch: self.dispatch.clone(),
      value: self.value.clone(),
      phantom: self.phantom.clone(),
    }
  }
}

impl<E> Copy for Event<E> {}

impl<E> Default for Event<E>
where
  E: EventType,
{
  fn default() -> Self {
    Self::new()
  }
}

impl<E> From<Event<E>> for JsValue
where
  E: 'static,
{
  fn from(event: Event<E>) -> Self {
    let set_dispatch =
      Closure::<dyn Fn(Function<fn(JsValue) -> Boolean>)>::own(move |f| {
        event.dispatch.set(Mbs::new(Some(f)));
      });

    create_event(
      event.js_name.get().clone(),
      set_dispatch.into_js_value().dyn_into().unwrap_throw(),
    )
  }
}
