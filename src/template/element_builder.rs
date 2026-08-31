use super::{IntoTemplate, Template, use_renderer_state};
use crate::{
  Component, Source, component,
  scope::{RefSignal, SignalLike, use_batch, use_effect, use_effect_once},
};
use js_sys::{Function, JsString};
use wasm_bindgen::{
  JsCast, JsValue, UnwrapThrowExt,
  convert::FromWasmAbi,
  prelude::{Closure, wasm_bindgen},
};
use web_sys::{Event, Node};

#[wasm_bindgen(module = "/src/template/element_builder.js")]
extern "C" {
  #[wasm_bindgen(js_name = createElement)]
  fn _create_element(tag_name: &JsString, svg: bool) -> Node;

  #[wasm_bindgen(js_name = addEventListener)]
  fn add_event_listener(node: &Node, name: &JsString, listener: &Function);

  #[wasm_bindgen(js_name = removeEventListener)]
  fn remove_event_listener(node: &Node, name: &JsString, listener: &Function);

  #[wasm_bindgen(js_name = setStyle)]
  fn set_style(node: &Node, key: JsString, value: JsValue);

  #[wasm_bindgen(js_name = setProp)]
  fn set_prop(node: &Node, name: &JsString, value: &JsValue, heuristic: bool);
}

pub struct ElementBuilder {
  create_element: Box<dyn FnOnce() -> Node>,
  update_element: Box<dyn FnOnce(&Node)>,
  set_prop_heuristic: bool,
}

impl ElementBuilder {
  pub fn tag(tag_name: impl Into<JsString>) -> Self {
    let renderer_state = use_renderer_state();
    let tag_name = tag_name.into();

    Self {
      create_element: Box::new(move || {
        _create_element(&tag_name, renderer_state.get().svg)
      }),
      update_element: Box::new(|_| ()),
      set_prop_heuristic: true,
    }
  }

  pub fn component<C>(component: impl FnOnce() -> C + 'static) -> Self
  where
    C: Component,
  {
    Self {
      create_element: Box::new(move || {
        component::create_html_element(component).into()
      }),
      update_element: Box::new(|_| ()),
      set_prop_heuristic: false,
    }
  }

  pub fn dom_ref(mut self, dom_ref: RefSignal<Option<Node>>) -> Self {
    let update_element = self.update_element;

    self.update_element = Box::new(move |node| {
      update_element(node);

      use_effect_once(move || {
        dom_ref.set(Source(Some(node.clone())));

        move || dom_ref.set(Source(None))
      });
    });
    self
  }

  pub fn set(
    mut self,
    prop: impl Into<JsString>,
    value: impl SignalLike<Target = JsValue> + 'static,
  ) -> Self {
    let update_element = self.update_element;
    let prop = prop.into();

    self.update_element = Box::new(move |node| {
      update_element(node);

      let node = node.clone();
      let prop = prop.clone();

      use_effect(move || {
        set_prop(&node, &prop, &*value.get(), self.set_prop_heuristic);
      });
    });
    self
  }

  pub fn on<E>(
    mut self,
    event: impl Into<JsString>,
    mut f: impl FnMut(E) + 'static,
  ) -> Self
  where
    E: FromWasmAbi + AsRef<Event>,
  {
    let update_element = self.update_element;
    let event = event.into();

    self.update_element = Box::new(move |node| {
      update_element(node);

      let node = node.clone();
      let event = event.clone();

      use_effect_once(move || {
        let listener = Closure::own(move |evt| use_batch(|| f(evt)))
          .into_js_value()
          .dyn_into::<Function>()
          .unwrap_throw();

        add_event_listener(&node, &event, &listener);

        move || remove_event_listener(&node, &event, &listener)
      });
    });
    self
  }

  pub fn children(mut self, children: impl IntoTemplate) -> Self {
    let template = children.into_template();
    let update_element = self.update_element;

    self.update_element = Box::new(move |node| {
      update_element(node);

      for child in template.build() {
        node.append_child(&child).unwrap_throw();
      }
    });
    self
  }
}

impl IntoTemplate for ElementBuilder {
  fn into_template(self) -> Template {
    Template::Node(Box::new(move || {
      let node = (self.create_element)();
      (self.update_element)(&node);
      node
    }))
  }
}

#[macro_export]
macro_rules! h {
  ($tag:ident) => {
    $crate::template::ElementBuilder::tag(stringify!($tag))
  };
  ($tag:literal) => {
    $crate::template::ElementBuilder::tag($tag)
  };
  ($expr:expr) => {
    $crate::template::ElementBuilder::component(move || $expr)
  };
}
