use crate::{
  signals::{RefSignal, SignalLike},
  use_ref,
};
use js_sys::Function;
use std::any::Any;
use wasm_bindgen::JsValue;

#[derive(Debug, Clone, Copy, Default, Hash)]
struct Unknown;

pub trait Prop: Sized + 'static {
  fn from_js(value: JsValue) -> Self;

  fn to_js(&self) -> JsValue;
}

pub trait AttributeProp: Prop {
  fn transform() -> Function;
}

#[derive(Debug, Clone)]
pub struct AttributeOpts {
  name: String,
  r#static: bool,
  transform: Function,
}

pub struct Property {
  name: String,
  attr: Option<AttributeOpts>,
  signal: RefSignal<Unknown>,
  set: Box<dyn Fn(JsValue) -> Box<dyn Any>>,
  get: Box<dyn Fn() -> JsValue>,
}

impl Property {
  pub fn new<T>(
    name: &str,
    value: T,
    set: impl Fn(JsValue) -> T + 'static,
    get: impl Fn(&T) -> JsValue + 'static,
  ) -> Self
  where
    T: 'static,
  {
    let ref_value = use_ref(value);

    Self {
      name: name.into(),
      attr: None,
      signal: ref_value.transmute(),
      set: Box::new(move |js_val| Box::new(set(js_val))),
      get: Box::new(move || get(&ref_value.get())),
    }
  }
}

pub trait Props: Sized {
  fn describe() -> Vec<Property>;
}
