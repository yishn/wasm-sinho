use super::{Event, event::CustomEvent};
use crate::{
  signals::{RefSignal, Signal, SignalLike, SignalRef, SignalSetter},
  use_effect, use_ref, use_signal,
};
use js_sys::{
  Boolean, Function, JsGeneric, JsNullable, JsString, Number, Object, Undefined,
};
use std::{fmt::Debug, marker::PhantomData};
use wasm_bindgen::{JsCast, JsValue, UnwrapThrowExt, prelude::wasm_bindgen};
use web_sys::console;

#[wasm_bindgen(module = "/src/component/prop.js")]
extern "C" {
  #[wasm_bindgen(thread_local_v2, js_name = "stringAttrTransform")]
  static STRING_ATTR_TRANSFORM: Function<fn(JsString) -> JsString>;
  #[wasm_bindgen(thread_local_v2, js_name = "numberAttrTransform")]
  static NUMBER_ATTR_TRANSFORM: Function<fn(JsString) -> Number>;
  #[wasm_bindgen(thread_local_v2, js_name = "booleanAttrTransform")]
  static BOOLEAN_ATTR_TRANSFORM: Function<fn(JsString) -> Boolean>;
  #[wasm_bindgen(thread_local_v2, js_name = "jsonAttrTransform")]
  static JSON_ATTR_TRANSFORM: Function<fn(JsString) -> JsValue>;

  #[wasm_bindgen(js_name = "camelCaseToKebabCase")]
  fn camel_case_to_kebab_case(input: &JsString) -> JsString;
}

pub trait JsPropType: Sized + 'static {
  type JsType: JsCast + JsGeneric;

  fn from_js(value: Self::JsType) -> Result<Self, Self::JsType>;

  fn to_js(&self) -> Self::JsType;
}

impl JsPropType for JsValue {
  type JsType = Self;

  fn from_js(value: Self) -> Result<Self, Self> {
    Ok(value)
  }

  fn to_js(&self) -> Self {
    self.clone()
  }
}

pub trait JsPropAttributeType: JsCast + JsGeneric {
  fn attr_transform() -> Function<fn(JsString) -> Self>;
}

macro_rules! impl_for_js_cast {
  ($($T:path: $F:expr $(,)?)*) => {
    $(
      impl JsPropType for $T {
        type JsType = Self;

        fn from_js(value: Self) -> Result<Self, Self> {
          Ok(value)
        }

        fn to_js(&self) -> Self {
          self.clone()
        }
      }

      impl JsPropAttributeType for $T {
        fn attr_transform() -> Function<fn(JsString) -> Self> {
          $F.with(|x| x.clone()).dyn_into().expect_throw("type mismatch")
        }
      }
    )*
  }
}

impl_for_js_cast! {
  JsString: STRING_ATTR_TRANSFORM,
  Boolean: BOOLEAN_ATTR_TRANSFORM,
  Number: NUMBER_ATTR_TRANSFORM,
  Object: JSON_ATTR_TRANSFORM,
}

impl JsPropType for String {
  type JsType = JsString;

  fn from_js(value: Self::JsType) -> Result<Self, Self::JsType> {
    value.as_string().ok_or(value)
  }

  fn to_js(&self) -> Self::JsType {
    self.clone().into()
  }
}

impl JsPropType for bool {
  type JsType = Boolean;

  fn from_js(value: Self::JsType) -> Result<Self, Self::JsType> {
    value.as_bool().ok_or(value)
  }

  fn to_js(&self) -> Self::JsType {
    (*self).into()
  }
}

macro_rules! impl_for_numbers {
  ($($T:ident $(,)?)*) => {
    $(
      impl JsPropType for $T {
        type JsType = Number;

        fn from_js(value: Number) -> Result<Self, Number> {
          value.as_f64().map(|n| n as $T).ok_or(value)
        }

        fn to_js(&self) -> Number {
          (*self).into()
        }
      }
    )*
  }
}

impl_for_numbers! { f32, f64, i8, u8, i16, u16, i32, u32 }

impl<T> JsPropType for Option<T>
where
  T: JsPropType,
{
  type JsType = JsNullable<T::JsType>;

  fn from_js(value: Self::JsType) -> Result<Self, Self::JsType> {
    match value.into_option() {
      Some(js) => Ok(Some(T::from_js(js).map_err(JsNullable::wrap)?)),
      None => Ok(None),
    }
  }

  fn to_js(&self) -> Self::JsType {
    match self {
      Some(value) => JsNullable::wrap(value.to_js()),
      None => JsNullable::new(),
    }
  }
}

impl<T> JsPropAttributeType for JsNullable<T>
where
  T: JsPropAttributeType,
{
  fn attr_transform() -> Function<fn(JsString) -> Self> {
    T::attr_transform().dyn_into().expect_throw("type mismatch")
  }
}

pub struct JsProp<T, J = ()> {
  pub(super) name: Option<JsString>,
  from_js: Box<dyn Fn(JsValue) -> Result<T, JsValue>>,
  to_js: Box<dyn Fn(&T) -> JsValue>,
  on_change: Option<Function<fn(JsValue) -> Undefined>>,
  attr: Option<JsPropAttribute<T, J>>,
  phantom: PhantomData<J>,
}

impl<T> Default for JsProp<T, T::JsType>
where
  T: JsPropType,
{
  fn default() -> Self {
    Self::new(T::from_js, T::to_js)
  }
}

impl<T, J> JsProp<T, J>
where
  J: JsGeneric,
{
  pub fn new(
    from_js: impl Fn(J) -> Result<T, J> + 'static,
    to_js: impl Fn(&T) -> J + 'static,
  ) -> Self {
    Self {
      name: None,
      from_js: Box::new(move |value| {
        from_js(value.dyn_into()?).map_err(|err| err.into())
      }),
      to_js: Box::new(move |value| to_js(value).into()),
      on_change: None,
      attr: None,
      phantom: PhantomData,
    }
  }

  pub(super) fn type_erased(self) -> JsProp<T> {
    JsProp {
      name: self.name,
      from_js: self.from_js,
      to_js: self.to_js,
      on_change: self.on_change,
      attr: self.attr.map(|attr| attr.type_erased()),
      phantom: PhantomData,
    }
  }

  pub fn attr(mut self, mut attr: JsPropAttribute<T, J>) -> Self {
    if attr.name.is_none() {
      attr.name = self.name.as_ref().map(camel_case_to_kebab_case);
    }

    self.attr = Some(attr);
    self
  }

  pub fn default_attr(self) -> Self
  where
    J: JsPropAttributeType,
  {
    self.attr(JsPropAttribute::default())
  }
}

impl<T, J> Debug for JsProp<T, J> {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    f.debug_struct("JsProp")
      .field("name", &self.name)
      .field("on_change", &self.on_change)
      .field("attr", &self.attr)
      .finish()
  }
}

pub struct JsPropAttribute<T, J = ()> {
  transform: Function<fn(JsString) -> JsValue>,
  name: Option<JsString>,
  unobserved: bool,
  phantom: PhantomData<(T, J)>,
}

impl<T, J> Default for JsPropAttribute<T, J>
where
  J: JsPropAttributeType,
{
  fn default() -> Self {
    Self::new(J::attr_transform())
  }
}

impl<T, J> JsPropAttribute<T, J>
where
  J: JsGeneric,
{
  pub fn new(f: Function<fn(JsString) -> J>) -> Self {
    Self {
      name: None,
      unobserved: false,
      transform: f.dyn_into().unwrap_throw(),
      phantom: PhantomData,
    }
  }

  fn type_erased(self) -> JsPropAttribute<T> {
    JsPropAttribute {
      transform: self.transform,
      name: self.name,
      unobserved: self.unobserved,
      phantom: PhantomData,
    }
  }

  pub fn name(mut self, name: impl Into<JsString>) -> Self {
    self.name = Some(name.into());
    self
  }

  pub fn unobserved(mut self) -> Self {
    self.unobserved = true;
    self
  }
}

impl<T, J> Debug for JsPropAttribute<T, J> {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    f.debug_struct("JsPropAttribute")
      .field("transform", &self.transform)
      .field("name", &self.name)
      .field("unobserved", &self.unobserved)
      .finish()
  }
}

pub struct Prop<T> {
  signal: RefSignal<T>,
  js_opts: Option<Signal<JsProp<T>>>,
}

impl<T> Prop<T>
where
  T: 'static,
{
  pub fn new(default_value: T) -> Self {
    Self {
      signal: use_ref(default_value),
      js_opts: None,
    }
  }

  #[allow(private_bounds)]
  pub fn js_prop<J>(
    mut self,
    name: impl Into<JsString>,
    mut opts: JsProp<T, J>,
  ) -> Self
  where
    J: JsGeneric,
  {
    opts.name = Some(name.into());

    let (js_opts, _) = use_signal(opts.type_erased());
    self.js_opts = Some(js_opts);

    use_effect(move || {
      js_opts.get().on_change.as_ref().map(|on_change| {
        on_change
          .call(&JsValue::UNDEFINED, (&(js_opts.get().to_js)(&self.get()),))
          .expect_throw("on_change error");
      });
    });

    self
  }

  pub fn default_js_prop(self, name: impl Into<JsString>) -> Self
  where
    T: JsPropType,
  {
    self.js_prop(name, JsProp::default())
  }

  pub fn default_js_prop_and_attr(self, name: impl Into<JsString>) -> Self
  where
    T: JsPropType,
    T::JsType: JsPropAttributeType,
  {
    self.js_prop(name, JsProp::default().default_attr())
  }

  pub fn get(&self) -> SignalRef<T> {
    self.signal.get()
  }

  pub fn set(&self, value: T) {
    self.signal.force_set(value);
  }

  pub fn set_signal(&self, signal: impl SignalLike<Target = T> + 'static) {
    self.signal.force_set_signal(signal);
  }
}

impl<T> SignalLike for Prop<T>
where
  T: 'static,
{
  type Target = <RefSignal<T> as SignalLike>::Target;

  fn get(&self) -> SignalRef<Self::Target> {
    self.signal.get()
  }
}

impl<T> Debug for Prop<T>
where
  T: 'static,
{
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    f.debug_struct("Prop")
      .field("signal", &self.signal)
      .field("js", &self.js_opts.as_ref().map(|js_opts| js_opts.get()))
      .finish()
  }
}

impl<T> Clone for Prop<T> {
  fn clone(&self) -> Self {
    Self {
      signal: self.signal.clone(),
      js_opts: self.js_opts.clone(),
    }
  }
}

impl<T> Copy for Prop<T> {}

pub struct EventProp<E> {
  name: JsString,
  evt: (Signal<Option<(E, bool)>>, SignalSetter<Option<(E, bool)>>),
  listener: RefSignal<Option<Box<dyn Fn(&E)>>>,
}

impl<E> Debug for EventProp<E> {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    f.debug_struct("Event")
      .field("name", &self.name)
      .field("evt", &self.evt)
      .field("listener", &self.listener)
      .finish()
  }
}

impl<E> EventProp<E>
where
  E: Event,
{
  pub fn new(name: impl Into<JsString>) -> Self {
    Self {
      name: name.into(),
      evt: use_signal(None),
      listener: use_ref(None),
    }
  }

  pub fn dispatch(&self, arg: E::Options) -> bool {
    self
      .evt
      .1
      .force_set(Some((E::new(self.name.clone(), arg), true)));
    let result = self.evt.0.get().as_ref().unwrap_throw().1;
    self.evt.1.force_set(None);

    result
  }

  pub fn set<F>(&self, f: F)
  where
    F: Fn(&E) + 'static,
  {
    self.listener.set(Some(Box::new(f)));
  }

  pub fn unset(&self) {
    self.listener.set(None);
  }

  pub fn set_event(&self, f: EventProp<E>) {
    self.listener.set_signal(f);
  }
}

impl<E> SignalLike for EventProp<E>
where
  E: 'static,
{
  type Target = Option<Box<dyn Fn(&E)>>;

  fn get(&self) -> SignalRef<Self::Target> {
    self.listener.get()
  }
}

#[wasm_bindgen(start)]
fn start() {
  #[derive(Debug)]
  struct Counter {
    greeting: Prop<String>,
    count: Prop<(i32, i32)>,
    on_change: EventProp<CustomEvent<Number>>,
  }

  impl Default for Counter {
    fn default() -> Self {
      Self {
        greeting: Prop::new("Hello".into())
          .default_js_prop_and_attr("greeting"),
        count: Prop::new((0, 0)).js_prop(
          "count",
          JsProp::<_, Number>::new(
            |value| value.clone().as_f64().map(|x| (x as i32, 0)).ok_or(value),
            |value| (value.0 - value.1).into(),
          )
          .default_attr(),
        ),
        on_change: EventProp::new("change"),
      }
    }
  }

  let counter = Counter::default();

  console::log_1(&format!("{:#?}", counter).into());
}
