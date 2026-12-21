use js_sys::Array;
use sinho::{
  Component, ContextProp, EventOpts, EventProp, JsConversion, Prop, Props,
  SignalLike, Source, create_context, h,
  hooks::use_context,
  template::{Else, ElseIf, For, If, Portal, Style, Template},
};
use wasm_bindgen::{JsValue, prelude::wasm_bindgen};
use web_sys::{MouseEvent, Node};

#[wasm_bindgen(inline_js = "export function head() { return document.head; }")]
extern "C" {
  fn head() -> Node;
}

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
      For::each_with_index_key(self.list.map_ref(|list| &list.0)).children(
        |item, _| {
          (
            If::new(move || *item.get() == "b").children(h!(li).children(item)),
            ElseIf::new(move || *item.get() == "d")
              .children(h!(li).children("special")),
          )
        },
      ),
    )
  }
}

#[derive(Props, Debug, Clone, Copy)]
pub struct KeyedConditional {
  value: Prop<Option<String>>,
}

impl Default for KeyedConditional {
  fn default() -> Self {
    Self {
      value: Prop::new(None).default_js_conversion().finish(),
    }
  }
}

impl Component for KeyedConditional {
  fn render(self) -> impl Template {
    For::each(move || [self.value.get().is_some()], |value, _| *value).children(
      move |present, _| {
        (
          If::new(present).children(
            h!(div).class(move || self.value.get().as_ref().unwrap().clone()),
          ),
          Else::new().children(h!(span).class(move || {
            assert!(self.value.get().is_none());
            "empty"
          })),
        )
      },
    )
  }
}

#[derive(Props, Debug, Clone, Copy)]
pub struct IndexedStringUl {
  list: Prop<StringVec>,
}

impl Default for IndexedStringUl {
  fn default() -> Self {
    Self {
      list: Prop::new(StringVec::default())
        .default_js_conversion()
        .finish(),
    }
  }
}

impl Component for IndexedStringUl {
  fn render(self) -> impl Template {
    h!(ul).children(
      For::each(self.list.map_ref(|list| &list.0), |item, _| {
        item.split(':').next().unwrap().to_owned()
      })
      .children(|item, index| {
        h!(li).children(move || format!("{}:{}", *index.get(), *item.get()))
      }),
    )
  }
}

create_context! {
  static GREETING_CONTEXT: String = "Hello".to_string();
}

#[derive(Props, Debug, Clone, Copy)]
struct ContextConsumer {
  greeting: ContextProp<String>,
}

impl Default for ContextConsumer {
  fn default() -> Self {
    Self {
      greeting: ContextProp::new(&GREETING_CONTEXT)
        .default_js_conversion()
        .finish(),
    }
  }
}

impl Component for ContextConsumer {
  fn render(self) -> impl Template {
    let greeting = use_context(&GREETING_CONTEXT);

    greeting
  }
}

#[derive(Props, Debug, Default, Clone, Copy)]
struct MiddleComponent;

impl Component for MiddleComponent {
  fn render(self) -> impl Template {
    h!(ContextConsumer::default())
  }
}

#[derive(Props, Debug, Clone, Copy)]
struct ContextProvider {
  greeting: ContextProp<String>,
}

impl Default for ContextProvider {
  fn default() -> Self {
    Self {
      greeting: ContextProp::new(&GREETING_CONTEXT)
        .default_js_conversion()
        .default_attribute()
        .finish(),
    }
  }
}

impl Component for ContextProvider {
  fn render(self) -> impl Template {
    (
      h!(MiddleComponent::default()),
      h!(ContextConsumer::default()),
    )
  }
}

#[derive(Props, Debug, Clone, Copy)]
pub struct DynamicStyleComponent {
  css: Prop<String>,
}

impl Default for DynamicStyleComponent {
  fn default() -> Self {
    Self {
      css: Prop::new("p { color: red; }".into())
        .default_js_conversion()
        .finish(),
    }
  }
}

impl Component for DynamicStyleComponent {
  fn render(self) -> impl Template {
    (Style::new().dynamic_css(self.css), h!(p).children("styled"))
  }
}

#[derive(Props, Debug, Clone, Copy)]
pub struct DynamicLightStyleComponent {
  css: Prop<String>,
}

impl Default for DynamicLightStyleComponent {
  fn default() -> Self {
    Self {
      css: Prop::new("p { color: red; }".into())
        .default_js_conversion()
        .finish(),
    }
  }
}

impl Component for DynamicLightStyleComponent {
  fn render(self) -> impl Template {
    (
      Style::new().light().dynamic_css(self.css),
      h!(p).children("styled"),
    )
  }
}

#[derive(Props, Debug, Default, Clone, Copy)]
pub struct StaticStyleComponent;

impl Component for StaticStyleComponent {
  fn render(self) -> impl Template {
    (
      Style::new().static_css("p { color: red; }".into()),
      h!(p).children("styled"),
    )
  }
}

#[derive(Props, Debug, Default, Clone, Copy)]
pub struct StaticLightStyleComponent;

impl Component for StaticLightStyleComponent {
  fn render(self) -> impl Template {
    (
      Style::new().light().static_css("p { color: red; }".into()),
      h!(p).children("styled"),
    )
  }
}

#[derive(Props, Debug, Default, Clone, Copy)]
pub struct PortalComponent;

impl Component for PortalComponent {
  fn render(self) -> impl Template {
    (
      Portal::new(Source::new(head())).children((
        h!(p).children("first portal child"),
        h!(p).children("second portal child"),
      )),
      h!(div).children("component content"),
    )
  }
}

#[derive(Props, Debug, Default, Clone, Copy)]
pub struct SvgNamespaceComponent;

impl Component for SvgNamespaceComponent {
  fn render(self) -> impl Template {
    h!(svg).children((
      h!(circle),
      h!(foreignObject)
        .children(h!(div).children(h!(svg).children(h!(circle)))),
    ))
  }
}
