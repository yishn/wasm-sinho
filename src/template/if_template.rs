use super::{Template, TemplateNode, use_renderer_state};
use crate::{
  SignalLike,
  scope::{Signal, use_memo_eq, use_subscope},
  use_effect_with_deps, use_signal,
};
use std::rc::Rc;
use wasm_bindgen::{UnwrapThrowExt, prelude::wasm_bindgen};
use web_sys::Node;

#[wasm_bindgen(module = "/src/template/element_builder.js")]
extern "C" {
  #[wasm_bindgen(js_name = createAnchor)]
  fn create_anchor() -> Node;
}

#[derive(Debug)]
pub struct If<S, T> {
  condition: Rc<S>,
  children: Option<Rc<T>>,
}

impl<S, T> If<S, T>
where
  S: SignalLike<Target = bool> + 'static,
  T: Template,
{
  pub fn new(condition: S) -> Self {
    Self {
      condition: Rc::new(condition),
      children: None,
    }
  }

  pub fn children(mut self, children: T) -> Self {
    self.children = Some(Rc::new(children));
    self
  }
}

impl<S, T> Template for If<S, T>
where
  S: SignalLike<Target = bool> + 'static,
  T: Template,
{
  fn build(&self) -> Signal<TemplateNode> {
    let renderer_state = use_renderer_state();
    renderer_state.get().if_conditions.borrow_mut().clear();

    ElseIf {
      condition: self.condition.clone(),
      children: self.children.clone(),
    }
    .build()
  }
}

#[derive(Debug)]
pub struct ElseIf<S, T> {
  condition: Rc<S>,
  children: Option<Rc<T>>,
}

impl<S, T> ElseIf<S, T>
where
  S: SignalLike<Target = bool> + 'static,
  T: Template,
{
  pub fn new(condition: S) -> Self {
    Self {
      condition: Rc::new(condition),
      children: None,
    }
  }

  pub fn children(mut self, children: T) -> Self {
    self.children = Some(Rc::new(children));
    self
  }
}

impl<S, T> Template for ElseIf<S, T>
where
  S: SignalLike<Target = bool> + 'static,
  T: Template,
{
  fn build(&self) -> Signal<TemplateNode> {
    let renderer_state = use_renderer_state();
    let prev_conditions = renderer_state.get().if_conditions.borrow().clone();

    let full_condition = use_memo_eq({
      let condition = self.condition.clone();

      move || {
        prev_conditions.iter().all(|condition| !condition())
          && *(&*condition).get()
      }
    });

    renderer_state
      .get()
      .if_conditions
      .borrow_mut()
      .push(Rc::new({
        let condition = self.condition.clone();
        move || *(&*condition).get()
      }));

    let anchor_node = create_anchor();
    let (anchor, _) = use_signal::<TemplateNode>(anchor_node.clone().into());
    let (subnodes, subnodes_setter) = use_signal(vec![].into());
    let (nodes, _) = use_signal(vec![anchor, subnodes].into());
    let children = self.children.clone();

    use_effect_with_deps(
      move || {
        let (_, handle) = use_subscope(|| {
          if let Some(children) = &children {
            let mut before = anchor_node.clone();
            let mut subnodes = vec![];

            if *full_condition.get() {
              children.build().get().into_iter().for_each(|node| {
                before.parent_node().map(|parent| {
                  parent
                    .insert_before(&node, before.next_sibling().as_ref())
                    .unwrap_throw();
                });

                subnodes.push(node.clone());
                before = node;
              });

              subnodes_setter.set(
                subnodes
                  .into_iter()
                  .map(|node| use_signal(node.into()).0)
                  .collect::<Vec<_>>()
                  .into(),
              );
            }
          }
        });

        move || {
          subnodes.get().into_iter().for_each(|node| {
            node.parent_node().map(|parent| parent.remove_child(&node));
          });
          subnodes_setter.set(vec![].into());

          drop(handle);
        }
      },
      (full_condition,),
    );

    nodes
  }
}

#[derive(Debug)]
pub struct Else<T> {
  children: Option<Rc<T>>,
}

impl<T> Else<T>
where
  T: Template,
{
  pub fn new() -> Self {
    Self { children: None }
  }

  pub fn children(mut self, children: T) -> Self {
    self.children = Some(Rc::new(children));
    self
  }
}

impl<T> Template for Else<T>
where
  T: Template,
{
  fn build(&self) -> Signal<TemplateNode> {
    ElseIf {
      condition: Rc::new(true),
      children: self.children.clone(),
    }
    .build()
  }
}
