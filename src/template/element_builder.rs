use super::{
  InlineStyle, RendererState, Template, TemplateNode, provide_renderer_state,
  use_renderer_state,
};
use crate::{
  Component, Source, component,
  scope::{
    IntoSignalLike, RefSignal, Scope, SignalLike, use_batch, use_effect,
    use_effect_once,
  },
};
use js_sys::{Boolean, Function, JsString, Number, Object};
use std::{borrow::Borrow, rc::Rc};
use wasm_bindgen::{
  JsCast, JsValue, UnwrapThrowExt,
  convert::FromWasmAbi,
  prelude::{Closure, wasm_bindgen},
};
use web_sys::{Event, Node};

#[wasm_bindgen(module = "/src/template/element_builder.js")]
extern "C" {
  #[wasm_bindgen(js_name = createAnchor)]
  pub(super) fn create_anchor() -> Node;

  #[wasm_bindgen(js_name = createElement)]
  fn _create_element(tag_name: &JsString, svg: bool) -> Node;

  #[wasm_bindgen(js_name = addEventListener)]
  pub(crate) fn add_event_listener(
    node: &Node,
    name: &JsString,
    listener: &Function,
  );

  #[wasm_bindgen(js_name = removeEventListener)]
  fn remove_event_listener(node: &Node, name: &JsString, listener: &Function);

  #[wasm_bindgen(js_name = setProp)]
  fn set_prop(node: &Node, name: &JsString, value: &JsValue, heuristic: bool);

  #[wasm_bindgen(js_name = "setStyle")]
  pub(super) fn set_style(element: &Node, style: &JsString, value: &JsValue);
}

/// Converts a value to JavaScript for a DOM property or style.
pub trait ToJsValue {
  /// Converts this value to its JavaScript representation.
  fn to_js(&self) -> JsValue;
}

impl ToJsValue for str {
  fn to_js(&self) -> JsValue {
    self.into()
  }
}

impl ToJsValue for &str {
  fn to_js(&self) -> JsValue {
    (*self).into()
  }
}

impl ToJsValue for String {
  fn to_js(&self) -> JsValue {
    (&*self).into()
  }
}

macro_rules! impl_for_clone {
  ($($T:ty $(,)?)*) => {
    $(
      impl ToJsValue for $T {
        fn to_js(&self) -> JsValue {
          self.clone().into()
        }
      }
    )*
  }
}

impl_for_clone! {
  bool,
  f32, f64, i8, u8, i16, u16, i32, u32,
  JsValue, JsString, Boolean, Number, Object,
}

impl<T> ToJsValue for Option<T>
where
  T: ToJsValue,
{
  fn to_js(&self) -> JsValue {
    match self {
      Some(x) => x.to_js(),
      None => JsValue::NULL,
    }
  }
}

/// Builds a DOM element, component, or transparent template node.
pub struct ElementBuilder {
  create_element: Box<dyn Fn() -> Node>,
  element_updaters: Vec<Box<dyn Fn(&Node)>>,
  transparent: bool,
  children: Box<dyn Template>,
  children_svg: Option<bool>,
  set_prop_heuristic: bool,
}

impl ElementBuilder {
  /// Creates a builder backed by an existing node.
  pub fn transparent(f: impl Fn() -> Node + 'static) -> Self {
    Self {
      create_element: Box::new(f),
      element_updaters: vec![],
      transparent: true,
      children: Box::new(()),
      children_svg: None,
      set_prop_heuristic: true,
    }
  }

  /// Creates a builder for an HTML or SVG tag.
  pub fn tag(tag_name: &str) -> Self {
    let children_svg = {
      if tag_name == "svg" {
        Some(true)
      } else if tag_name == "foreignObject" {
        Some(false)
      } else {
        None
      }
    };

    Self {
      create_element: Box::new({
        let tag_name = tag_name.to_owned().into();

        move || {
          let renderer_state = use_renderer_state();
          let svg = {
            if tag_name == "svg" {
              true
            } else {
              renderer_state.get().svg
            }
          };

          _create_element(&tag_name, svg)
        }
      }),
      element_updaters: vec![],
      transparent: false,
      children: Box::new(()),
      children_svg,
      set_prop_heuristic: true,
    }
  }

  /// Creates a builder for a component.
  pub fn component<C>(component: impl Fn() -> C + 'static) -> Self
  where
    C: Component,
  {
    let component = Rc::new(component);

    Self {
      create_element: Box::new(move || {
        let component = component.clone();
        component::create_component(move || component()).into()
      }),
      element_updaters: vec![],
      transparent: false,
      children: Box::new(()),
      children_svg: None,
      set_prop_heuristic: false,
    }
  }

  /// Assigns the element node to `dom_ref` while it is mounted.
  pub fn dom_ref(mut self, dom_ref: RefSignal<Option<Node>>) -> Self {
    self.element_updaters.push(Box::new(move |node| {
      use_effect_once(move || {
        dom_ref.set(Source::new(Some(node.clone())));

        move || dom_ref.set(Source::new(None))
      });
    }));
    self
  }

  /// Sets the element's reactive `class` property.
  pub fn class<T>(self, value: impl IntoSignalLike<Target = T>) -> Self
  where
    T: Borrow<str> + 'static,
  {
    self.set("class", value.into_signal_like().map_ref(|s| s.borrow()))
  }

  /// Applies inline styles to the element.
  pub fn style(mut self, value: InlineStyle) -> Self {
    let element_updaters = value.element_updaters;

    self.element_updaters.push(Box::new(move |node| {
      for f in &element_updaters {
        f(node);
      }
    }));
    self
  }

  /// Sets a reactive DOM property.
  pub fn set<T>(
    mut self,
    prop: impl Into<JsString>,
    value: impl IntoSignalLike<Target = T>,
  ) -> Self
  where
    T: ToJsValue + ?Sized + 'static,
  {
    let prop = prop.into();
    let value = Rc::new(value.into_signal_like());

    self.element_updaters.push(Box::new(move |node| {
      let node = node.clone();
      let prop = prop.clone();
      let value = value.clone();

      use_effect(move || {
        set_prop(&node, &prop, &value.get().to_js(), self.set_prop_heuristic);
      });
    }));
    self
  }

  /// Registers an event listener.
  pub fn on<E>(
    mut self,
    event: impl Into<JsString>,
    f: impl Fn(E) + 'static,
  ) -> Self
  where
    E: FromWasmAbi + AsRef<Event>,
  {
    let event = event.into();
    let f = Rc::new(f);

    self.element_updaters.push(Box::new(move |node| {
      let node = node.clone();
      let event = event.clone();
      let f = f.clone();

      use_effect_once(move || {
        let scope_id = Scope::with_current_scope(|scope| scope.id);
        let listener = Closure::<dyn FnMut(E)>::own(move |evt| {
          Scope::run(scope_id, || use_batch(|| f(evt)));
        })
        .into_js_value()
        .unchecked_into::<Function>();

        add_event_listener(&node, &event, &listener);

        move || remove_event_listener(&node, &event, &listener)
      });
    }));
    self
  }

  /// Adds child template content.
  pub fn children(mut self, children: impl Template) -> Self {
    if self.transparent {
      self.children = Box::new(children);
    } else {
      self.element_updaters.push(Box::new(move |node| {
        for child in children.build().into_iter() {
          node.append_child(&child).unwrap_throw();
        }
      }));
    }

    self
  }
}

impl Template for ElementBuilder {
  fn build(&self) -> TemplateNode {
    let node = (self.create_element)();

    provide_renderer_state(
      |state| RendererState {
        component_element: state.component_element.clone(),
        svg: self.children_svg.unwrap_or(state.svg),
        if_conditions: vec![].into(),
      },
      || {
        for update in &self.element_updaters {
          update(&node);
        }
      },
    );

    if self.transparent {
      self.children.build()
    } else {
      TemplateNode::Node(node)
    }
  }
}

/// Builds a template element or component.
#[macro_export]
macro_rules! h {
  (self) => {
    $crate::template::ElementBuilder::transparent(|| {
      let renderer_state = $crate::template::use_renderer_state();

      ::wasm_bindgen::UnwrapThrowExt::expect_throw(
        $crate::SignalLike::get(&renderer_state).component_element.clone(),
        "no component found"
      ).into()
    })
  };
  ($tag:ident) => {
    $crate::template::ElementBuilder::tag(stringify!($tag))
  };
  ($tag:literal) => {
    $crate::template::ElementBuilder::tag($tag)
  };
  ($($tt:tt)*) => {
    $crate::template::ElementBuilder::component(move || $($tt)*)
  };
}
