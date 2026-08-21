use super::{JsProp, JsPropType};
use crate::{
  signals::{Signal, SignalSetter},
  use_signal,
};
use js_sys::{JsGeneric, JsString};
use std::{marker::PhantomData, ops::Deref};
use wasm_bindgen::{JsCast, JsValue, prelude::wasm_bindgen};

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
}

#[derive(Debug, Clone)]
pub struct EventOpts<E> {
  detail: E,
  bubbles: bool,
  cancelable: bool,
  composed: bool,
}

impl<E> EventOpts<E> {
  pub fn new(detail: E) -> Self {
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

pub trait Event: Deref<Target = web_sys::Event> {
  type Arg;

  fn new(name: impl Into<JsString>, arg: Self::Arg) -> Self;
}

pub struct CustomEvent<E> {
  js: web_sys::CustomEvent,
  phantom: PhantomData<E>,
}

impl<E> CustomEvent<E>
where
  E: JsPropType,
{
  pub fn detail(&self) -> Result<E, JsValue> {
    E::from_js(self.js.detail().dyn_into()?).map_err(|err| err.into())
  }
}

impl<E> Deref for CustomEvent<E> {
  type Target = web_sys::Event;

  fn deref(&self) -> &Self::Target {
    &self.js
  }
}

impl<E> Event for CustomEvent<E>
where
  E: JsPropType,
{
  type Arg = EventOpts<E>;

  fn new(name: impl Into<JsString>, opts: EventOpts<E>) -> Self {
    Self {
      js: create_custom_event(
        name.into(),
        opts.detail.to_js().into(),
        opts.bubbles,
        opts.cancelable,
        opts.composed,
      ),
      phantom: PhantomData,
    }
  }
}

pub struct JsEventProp<E, J = ()> {
  js_prop: JsProp<E>,
  phantom: PhantomData<(E, J)>,
}

impl<E, J> Default for JsEventProp<E, J>
where
  E: JsPropType,
{
  fn default() -> Self {
    Self {
      js_prop: JsProp::default().type_erased(),
      phantom: PhantomData,
    }
  }
}

impl<E, J> JsEventProp<E, J>
where
  J: JsGeneric,
{
  pub fn new(
    from_js: impl Fn(J) -> Result<E, J> + 'static,
    to_js: impl Fn(&E) -> J + 'static,
  ) -> Self {
    Self {
      js_prop: JsProp::new(from_js, to_js).type_erased(),
      phantom: PhantomData,
    }
  }

  fn type_erased(self) -> JsEventProp<E> {
    JsEventProp {
      js_prop: self.js_prop,
      phantom: PhantomData,
    }
  }
}

pub struct EventProp<E> {
  callback: SignalSetter<Option<Box<dyn FnMut(E)>>>,
  js_opts: Option<Signal<JsEventProp<E>>>,
}

impl<E> EventProp<E>
where
  E: 'static,
{
  pub fn new() -> Self {
    let (_, callback) = use_signal(None);

    Self {
      callback,
      js_opts: None,
    }
  }

  pub fn js_event<J>(
    mut self,
    name: impl Into<JsString>,
    mut opts: JsEventProp<E, J>,
  ) -> Self
  where
    J: JsGeneric,
  {
    opts.js_prop.name = Some(name.into());

    let (js_opts, _) = use_signal(opts.type_erased());
    self.js_opts = Some(js_opts);
    self
  }
}
