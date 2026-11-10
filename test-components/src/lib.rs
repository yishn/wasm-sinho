use js_sys::Array;
use sinho::{
  Component, EventOpts, EventProp, JsConversion, Prop, Props, SignalLike, h,
  template::{Else, ElseIf, For, If, Template},
};
use wasm_bindgen::JsValue;
use web_sys::MouseEvent;

#[derive(Props, Debug, Clone, Copy)]
pub struct Greeting {
  name: Prop<String>,
}

impl Default for Greeting {
  fn default() -> Self {
    Self {
      name: Prop::new("World".into())
        .default_js_conversion()
        .default_attribute()
        .finish(),
    }
  }
}

impl Component for Greeting {
  fn render(self) -> impl Template {
    h!(h1).children(("Hello, ", self.name, "!"))
  }
}

#[derive(Props, Debug, Clone, Copy)]
pub struct GreetingWithAge {
  name: Prop<String>,
  age: Prop<Option<u32>>,
}

impl Default for GreetingWithAge {
  fn default() -> Self {
    Self {
      name: Prop::new("World".into())
        .default_js_conversion()
        .default_attribute()
        .finish(),
      age: Prop::new(None)
        .default_js_conversion()
        .default_attribute()
        .finish(),
    }
  }
}

impl Component for GreetingWithAge {
  fn render(self) -> impl Template {
    (
      h!(h1).children(("Hello, ", self.name, "!")),
      If::new(move || self.age.get().is_some()).children(
        //
        h!(h2).children((
          "You are ",
          move || self.age.get().unwrap(),
          " years old",
        )),
      ),
    )
  }
}

#[derive(Props, Debug, Clone, Copy)]
pub struct CustomButton {
  text: Prop<String>,
  on_button_click: EventProp<MouseEvent>,
}

impl Default for CustomButton {
  fn default() -> Self {
    Self {
      text: Prop::new("".into())
        .default_js_conversion()
        .default_attribute()
        .finish(),
      on_button_click: EventProp::new()
        .js_conversion::<MouseEvent>(|x| Ok(x), |x| x.clone())
        .finish(),
    }
  }
}

impl Component for CustomButton {
  fn render(self) -> impl Template {
    h!(button)
      .on::<MouseEvent>("click", move |evt| {
        let cont = self.on_button_click.dispatch(EventOpts::new(evt.clone()));

        if !cont {
          evt.prevent_default();
        }
      })
      .children(self.text)
  }
}

#[derive(Props, Debug, Clone, Copy)]
pub struct ExtendedMessageStrip {
  success: Prop<bool>,
  fail_message: Prop<String>,
  obj: Prop<Option<String>>,
}

impl Default for ExtendedMessageStrip {
  fn default() -> Self {
    Self {
      success: Prop::new(false).default_js_conversion().finish(),
      fail_message: Prop::new("Failure".into())
        .default_js_conversion()
        .finish(),
      obj: Prop::new(None).default_js_conversion().finish(),
    }
  }
}

impl Component for ExtendedMessageStrip {
  fn render(self) -> impl Template {
    (
      If::new(self.success).children(h!(h1).children("Success!")),
      ElseIf::new(move || self.obj.get().is_some()).children(
        h!(h1).children(self.obj.map_ref(|obj| obj.as_ref().unwrap())),
      ),
      Else::new().children(h!(h1).children(self.fail_message)),
    )
  }
}

#[derive(Debug, Default, Clone)]
struct StringVec(Vec<String>);

impl JsConversion for StringVec {
  type JsType = Array;

  fn from_js(value: Self::JsType) -> Result<Self, Self::JsType> {
    Ok(StringVec(
      value
        .to_vec()
        .into_iter()
        .filter_map(|x| x.as_string())
        .collect(),
    ))
  }

  fn to_js(&self) -> Self::JsType {
    self.0.iter().map(JsValue::from).collect()
  }
}

#[derive(Props, Debug, Clone, Copy)]
pub struct StringUl {
  list: Prop<StringVec>,
}

impl Default for StringUl {
  fn default() -> Self {
    Self {
      list: Prop::new(StringVec::default())
        .default_js_conversion()
        .finish(),
    }
  }
}

impl Component for StringUl {
  fn render(self) -> impl Template {
    h!(ul).children(
      For::each(self.list.map_ref(|list| &list.0), |item, _| item.clone())
        .children(|item, _| h!(li).children(item)),
    )
  }
}

#[derive(Props, Debug, Clone, Copy)]
pub struct NestedIfUl {
  list: Prop<StringVec>,
}

impl Default for NestedIfUl {
  fn default() -> Self {
    Self {
      list: Prop::new(StringVec::default())
        .default_js_conversion()
        .finish(),
    }
  }
}

impl Component for NestedIfUl {
  fn render(self) -> impl Template {
    h!(ul).children(
      For::each(self.list.map_ref(|list| &list.0), |item, _| item.clone())
        .children(|item, _| {
          (
            If::new(move || *item.get() == "b").children(h!(li).children(item)),
            ElseIf::new(move || *item.get() == "d")
              .children(h!(li).children("special")),
          )
        }),
    )
  }
}
