use super::{Event, event::CustomEvent};
use crate::{
  signals::{RefSignal, SignalLike, SignalRef},
  use_effect, use_ref,
};
use js_sys::{
  Boolean, Function, JsGeneric, JsNullable, JsString, Number, Object,
};
use std::{fmt::Debug, marker::PhantomData};
use wasm_bindgen::{
  JsCast, JsError, JsValue, UnwrapThrowExt,
  prelude::{Closure, wasm_bindgen},
};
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
  static JSON_ATTR_TRANSFORM: Function<fn(JsString) -> Object>;

  #[wasm_bindgen(js_name = "camelCaseToKebabCase")]
  fn camel_case_to_kebab_case(input: &JsString) -> JsString;

  #[wasm_bindgen(js_name = "createProp")]
  fn create_prop(
    name: Option<&JsString>,
    attr_name: Option<&JsString>,
    attr_transform: Option<&Function<fn(JsString) -> JsValue>>,
    unobserved: bool,
    on_change: Function<fn(Function<fn(JsValue) -> JsValue>) -> JsValue>,
    set: Function<fn(JsValue) -> JsValue>,
  ) -> JsValue;
}

pub trait PropType: Sized + 'static {
  type JsType: JsCast + JsGeneric;

  fn from_js(value: Self::JsType) -> Result<Self, Self::JsType>;

  fn to_js(&self) -> Self::JsType;
}

impl PropType for JsValue {
  type JsType = Self;

  fn from_js(value: Self) -> Result<Self, Self> {
    Ok(value)
  }

  fn to_js(&self) -> Self {
    self.clone()
  }
}

pub trait AttributeType: JsCast + JsGeneric {
  fn attr_transform() -> Function<fn(JsString) -> Self>;
}

macro_rules! impl_for_js_cast {
  ($($T:path: $F:expr $(,)?)*) => {
    $(
      impl PropType for $T {
        type JsType = Self;

        fn from_js(value: Self) -> Result<Self, Self> {
          Ok(value)
        }

        fn to_js(&self) -> Self {
          self.clone()
        }
      }

      impl AttributeType for $T {
        fn attr_transform() -> Function<fn(JsString) -> Self> {
          $F.with(|x| x.clone())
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

impl PropType for String {
  type JsType = JsString;

  fn from_js(value: Self::JsType) -> Result<Self, Self::JsType> {
    value.as_string().ok_or(value)
  }

  fn to_js(&self) -> Self::JsType {
    self.clone().into()
  }
}

impl PropType for bool {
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
      impl PropType for $T {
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

impl<T> PropType for Option<T>
where
  T: PropType,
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

impl<T> AttributeType for JsNullable<T>
where
  T: AttributeType,
{
  fn attr_transform() -> Function<fn(JsString) -> Self> {
    T::attr_transform().dyn_into().expect_throw("type mismatch")
  }
}

pub struct PropAttribute<T, J = ()> {
  name: Option<JsString>,
  transform: Function<fn(JsString) -> JsValue>,
  unobserved: bool,
  phantom: PhantomData<(T, J)>,
}

impl<T, J> PropAttribute<T, J>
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

  pub fn name(mut self, name: impl Into<JsString>) -> Self {
    self.name = Some(name.into());
    self
  }

  pub fn unobserved(mut self) -> Self {
    self.unobserved = true;
    self
  }

  fn type_erased(self) -> PropAttribute<T> {
    PropAttribute {
      name: self.name,
      transform: self.transform,
      unobserved: self.unobserved,
      phantom: PhantomData,
    }
  }
}

impl<T, J> Debug for PropAttribute<T, J> {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    f.debug_struct("PropAttribute")
      .field("name", &self.name)
      .field("transform", &self.transform)
      .field("unobserved", &self.unobserved)
      .finish()
  }
}

pub struct Prop<T, J = ()> {
  value: RefSignal<T>,
  js_name: RefSignal<Option<JsString>>,
  from_js: RefSignal<Option<Box<dyn Fn(JsValue) -> Result<T, JsValue>>>>,
  to_js: RefSignal<Option<Box<dyn Fn(&T) -> JsValue>>>,
  on_change: RefSignal<Option<Function<fn(JsValue) -> JsValue>>>,
  attr: RefSignal<Option<PropAttribute<T>>>,
  phantom: PhantomData<J>,
}

impl<T> Prop<T>
where
  T: 'static,
{
  pub fn new(default_value: T) -> Self {
    let value = use_ref(default_value);
    let js_name = use_ref(None);
    let from_js =
      use_ref::<Option<Box<dyn Fn(JsValue) -> Result<T, JsValue>>>>(None);
    let to_js = use_ref::<Option<Box<dyn Fn(&T) -> JsValue>>>(None);
    let on_change = use_ref::<Option<Function<fn(JsValue) -> JsValue>>>(None);
    let attr = use_ref(None);

    use_effect(move || {
      if let (Some(on_change), Some(to_js)) =
        (on_change.get().as_ref(), to_js.get().as_ref())
      {
        on_change
          .call(&JsValue::UNDEFINED, (&(to_js)(&*value.get()),))
          .expect_throw("on_change error");
      }
    });

    Self {
      value,
      js_name,
      from_js,
      to_js,
      on_change,
      attr,
      phantom: PhantomData,
    }
  }

  pub fn default_js_conversion(
    self,
    js_name: impl Into<JsString>,
  ) -> Prop<T, T::JsType>
  where
    T: PropType,
  {
    self.js_name.set(Some(js_name.into()));
    self.from_js.set(Some(Box::new(|x| {
      T::from_js(x.clone().dyn_into::<T::JsType>()?).map_err(|_| x)
    })));
    self.to_js.set(Some(Box::new(|x| x.to_js().into())));

    Prop {
      value: self.value,
      js_name: self.js_name,
      from_js: self.from_js,
      to_js: self.to_js,
      on_change: self.on_change,
      attr: self.attr,
      phantom: PhantomData,
    }
  }

  pub fn js_conversion<J>(
    self,
    js_name: impl Into<JsString>,
    from_js: impl Fn(J) -> Result<T, J> + 'static,
    to_js: impl Fn(&T) -> J + 'static,
  ) -> Prop<T, J>
  where
    J: JsGeneric,
  {
    self.js_name.set(Some(js_name.into()));
    self.from_js.set(Some(Box::new(move |x| {
      from_js(x.clone().dyn_into::<J>()?).map_err(|_| x)
    })));
    self.to_js.set(Some(Box::new(move |x| to_js(x).into())));

    Prop {
      value: self.value,
      js_name: self.js_name,
      from_js: self.from_js,
      to_js: self.to_js,
      on_change: self.on_change,
      attr: self.attr,
      phantom: PhantomData,
    }
  }

  pub fn set(&self, value: T) {
    self.value.force_set(value);
  }

  pub fn set_signal(&self, signal: impl SignalLike<Target = T> + 'static) {
    self.value.force_set_signal(signal);
  }
}

impl<T, J> Prop<T, J>
where
  T: 'static,
  J: JsGeneric,
{
  pub fn default_attribute(self, name: impl Into<JsString>) -> Self
  where
    J: AttributeType,
  {
    let mut attr = PropAttribute::new(J::attr_transform());
    attr.name = Some(name.into());
    self.attr.set(Some(attr.type_erased()));
    self
  }

  pub fn attribute(
    self,
    name: impl Into<JsString>,
    mut attr: PropAttribute<T, J>,
  ) -> Self {
    attr.name = Some(name.into());
    self.attr.set(Some(attr.type_erased()));
    self
  }

  pub fn finish(self) -> Prop<T> {
    Prop {
      value: self.value,
      js_name: self.js_name,
      from_js: self.from_js,
      to_js: self.to_js,
      on_change: self.on_change,
      attr: self.attr,
      phantom: PhantomData,
    }
  }
}

impl<T> SignalLike for Prop<T>
where
  T: 'static,
{
  type Target = <RefSignal<T> as SignalLike>::Target;

  fn get(&self) -> SignalRef<Self::Target> {
    self.value.get()
  }
}

impl<T> From<Prop<T>> for JsValue
where
  T: 'static,
{
  fn from(value: Prop<T>) -> Self {
    let on_change = Closure::<
      dyn Fn(Function<fn(JsValue) -> JsValue>) -> JsValue,
    >::own(move |f| {
      value.on_change.set(Some(f));
      JsValue::UNDEFINED
    });

    let set =
      Closure::<dyn Fn(JsValue) -> Result<(), JsError>>::own(move |x| {
        if let Some(from_js) = &*value.from_js.get() {
          value.set(from_js(x).map_err(|_| JsError::new("type mismatch"))?);
        } else {
          return Err(JsError::new("cannot set prop"));
        }

        Ok(())
      });

    create_prop(
      value.js_name.get().as_ref(),
      value
        .attr
        .get()
        .as_ref()
        .and_then(|attr| attr.name.as_ref()),
      value.attr.get().as_ref().map(|attr| &attr.transform),
      value
        .attr
        .get()
        .as_ref()
        .map(|attr| attr.unobserved)
        .unwrap_or_default(),
      on_change.into_js_value().dyn_into().unwrap_throw(),
      set.into_js_value().dyn_into().unwrap_throw(),
    )
  }
}

impl<T, J> Debug for Prop<T, J> {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    f.debug_struct("Prop")
      .field("signal", &self.value)
      .field("name", &self.js_name)
      .field("from_js", &self.from_js)
      .field("to_js", &self.to_js)
      .field("on_change", &self.on_change)
      .field("attr", &self.attr)
      .finish()
  }
}

impl<T, J> Clone for Prop<T, J> {
  fn clone(&self) -> Self {
    Self {
      value: self.value.clone(),
      js_name: self.js_name.clone(),
      from_js: self.from_js.clone(),
      to_js: self.to_js.clone(),
      on_change: self.on_change.clone(),
      attr: self.attr.clone(),
      phantom: PhantomData,
    }
  }
}

impl<T, J> Copy for Prop<T, J> {}

#[wasm_bindgen(start)]
fn start() {
  struct Person;

  #[derive(Debug)]
  struct Counter {
    greeting: Prop<String>,
    count: Prop<(i32, i32)>,
    person: Prop<Person>,
    on_change: Event<CustomEvent<Number>>,
  }

  impl Default for Counter {
    fn default() -> Self {
      Self {
        greeting: Prop::new("Hello".into())
          .default_js_conversion("greeting")
          .finish(),
        count: Prop::new((0, 0))
          .js_conversion::<Number>(
            "count",
            |value| value.clone().as_f64().map(|x| (x as i32, 0)).ok_or(value),
            |value| (value.0 - value.1).into(),
          )
          .default_attribute("count")
          .finish(),
        person: Prop::new(Person),
        on_change: Event::new("change"),
      }
    }
  }

  let counter = Counter::default();

  console::log_1(&format!("{:#?}", counter).into());
}
