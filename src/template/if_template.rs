use super::{Template, TemplateNode, use_renderer_state};
use crate::{
  IntoSignalLike, SignalLike,
  scope::{GenericSignalLike, use_effect_with_deps, use_memo_eq, use_subscope},
};
use std::{cell::RefCell, rc::Rc};
use wasm_bindgen::{UnwrapThrowExt, prelude::wasm_bindgen};
use web_sys::Node;

#[wasm_bindgen(module = "/src/template/element_builder.js")]
extern "C" {
  #[wasm_bindgen(js_name = createAnchor)]
  fn create_anchor() -> Node;
}

/// Conditionally renders template content.
#[derive(Clone)]
pub struct If {
  condition: GenericSignalLike<bool>,
  children: Rc<dyn Template>,
}

impl If {
  /// Creates a conditional template.
  pub fn new(condition: impl IntoSignalLike<Target = bool> + 'static) -> Self {
    Self {
      condition: condition.into_generic_signal_like(),
      children: Rc::new(()),
    }
  }

  /// Sets the content rendered when the condition is true.
  pub fn children(mut self, children: impl Template + 'static) -> Self {
    self.children = Rc::new(children);
    self
  }
}

impl Template for If {
  fn build(&self) -> TemplateNode {
    let renderer_state = use_renderer_state();
    renderer_state.get().if_conditions.borrow_mut().clear();

    ElseIf {
      condition: self.condition.clone(),
      children: self.children.clone(),
    }
    .build()
  }
}

/// Adds a conditional branch to an `If` template.
#[derive(Clone)]
pub struct ElseIf {
  condition: GenericSignalLike<bool>,
  children: Rc<dyn Template>,
}

impl ElseIf {
  /// Creates a conditional branch.
  pub fn new(condition: impl IntoSignalLike<Target = bool> + 'static) -> Self {
    Self {
      condition: condition.into_generic_signal_like(),
      children: Rc::new(()),
    }
  }

  /// Sets the content rendered when this branch is selected.
  pub fn children(mut self, children: impl Template + 'static) -> Self {
    self.children = Rc::new(children);
    self
  }
}

impl Template for ElseIf {
  fn build(&self) -> TemplateNode {
    let renderer_state = use_renderer_state();
    let prev_conditions = renderer_state.get().if_conditions.borrow().clone();
    let children = self.children.clone();

    let full_condition = use_memo_eq({
      let condition = self.condition.clone();

      move || {
        prev_conditions.iter().all(|condition| !condition()) && *condition.get()
      }
    });

    renderer_state
      .get()
      .if_conditions
      .borrow_mut()
      .push(Rc::new({
        let condition = self.condition.clone();
        move || *condition.get()
      }));

    let anchor = create_anchor();
    let subnodes = Rc::new(RefCell::new(vec![]));
    let result = TemplateNode::from(vec![
      anchor.clone().into(),
      TemplateNode::Fragment(subnodes.clone()),
    ]);

    use_effect_with_deps(
      move || {
        let (_, handle) = use_subscope(|| {
          let mut before = anchor.clone();

          if *full_condition.get() {
            children.build().into_iter().for_each(|node| {
              before.parent_node().map(|parent| {
                parent
                  .insert_before(&node, before.next_sibling().as_ref())
                  .unwrap_throw();
              });

              subnodes.borrow_mut().push(node.clone().into());
              before = node;
            });
          }
        });

        let subnodes = subnodes.clone();

        move || {
          TemplateNode::Fragment(subnodes.clone())
            .into_iter()
            .for_each(|node| {
              node.parent_node().map(|parent| parent.remove_child(&node));
            });
          subnodes.borrow_mut().clear();

          drop(handle);
        }
      },
      (full_condition,),
    );

    result
  }
}

/// Adds a fallback branch to an `If` template.
#[derive(Clone)]
pub struct Else {
  children: Rc<dyn Template>,
}

impl Else {
  /// Creates a fallback branch.
  pub fn new() -> Self {
    Self {
      children: Rc::new(()),
    }
  }

  /// Sets the content rendered when no earlier branch is selected.
  pub fn children(mut self, children: impl Template + 'static) -> Self {
    self.children = Rc::new(children);
    self
  }
}

impl Template for Else {
  fn build(&self) -> TemplateNode {
    ElseIf {
      condition: GenericSignalLike::source(true),
      children: self.children.clone(),
    }
    .build()
  }
}
