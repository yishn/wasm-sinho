use super::{JsProp, JsPropType};
use crate::{
  signals::{Signal, SignalSetter},
  use_signal,
};
use js_sys::{JsGeneric, JsString};
use std::marker::PhantomData;

pub trait Event: JsPropType {
  fn constructor() -> Self::JsType;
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
