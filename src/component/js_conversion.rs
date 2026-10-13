use js_sys::{Boolean, JsGeneric, JsNullable, JsString, Number, Object};
use wasm_bindgen::{JsCast, JsValue};

/// Conversion between a Rust value and JavaScript.
pub trait JsConversion: Sized + 'static {
  type JsType: JsCast + JsGeneric;

  /// Converts a JavaScript value into this Rust value.
  fn from_js(value: Self::JsType) -> Result<Self, Self::JsType>;

  /// Converts this Rust value into its JavaScript representation.
  fn to_js(&self) -> Self::JsType;
}

impl JsConversion for JsValue {
  type JsType = Self;

  fn from_js(value: Self) -> Result<Self, Self> {
    Ok(value)
  }

  fn to_js(&self) -> Self {
    self.clone()
  }
}

impl JsConversion for String {
  type JsType = JsString;

  fn from_js(value: Self::JsType) -> Result<Self, Self::JsType> {
    value.as_string().ok_or(value)
  }

  fn to_js(&self) -> Self::JsType {
    self.clone().into()
  }
}

impl JsConversion for bool {
  type JsType = Boolean;

  fn from_js(value: Self::JsType) -> Result<Self, Self::JsType> {
    value.as_bool().ok_or(value)
  }

  fn to_js(&self) -> Self::JsType {
    (*self).into()
  }
}

macro_rules! impl_for_numbers {
  ($($T:ty $(,)?)*) => {
    $(
      impl JsConversion for $T {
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

macro_rules! impl_for_js_cast {
  ($($T:path),* $(,)?) => {
    $(
      impl JsConversion for $T {
        type JsType = Self;

        fn from_js(value: Self) -> Result<Self, Self> {
          Ok(value)
        }

        fn to_js(&self) -> Self {
          self.clone()
        }
      }

    )*
  }
}

impl_for_js_cast! {
  JsString, Boolean, Number, Object,
}

impl<T> JsConversion for Option<T>
where
  T: JsConversion,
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
