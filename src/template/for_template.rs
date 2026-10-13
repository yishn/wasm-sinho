use super::{
  Template, TemplateNode,
  arr_mutation::{ArrMutation, use_arr_mutation},
};
use crate::{
  IntoSignalLike, SignalLike,
  scope::{
    GenericSignalLike, ScopeHandle, Signal, SignalRef, use_effect,
    use_effect_with_deps, use_signal, use_subscope,
  },
};
use std::{
  borrow::Borrow, cell::RefCell, collections::HashMap, hash::Hash, rc::Rc,
};
use wasm_bindgen::prelude::wasm_bindgen;
use web_sys::Node;

#[wasm_bindgen(module = "/src/template/element_builder.js")]
extern "C" {
  #[wasm_bindgen(js_name = createAnchor)]
  fn create_anchor() -> Node;
}

/// Renders a keyed reactive collection.
pub struct For<T, K> {
  arr: GenericSignalLike<[T]>,
  key_f: Rc<dyn Fn(&T, usize) -> K>,
  children: Rc<dyn Fn(ItemSignal<T>, Signal<usize>) -> Box<dyn Template>>,
}

impl<T, K> For<T, K>
where
  T: 'static,
  K: Eq + Hash + 'static,
{
  /// Creates a keyed collection template.
  pub fn each<A>(
    arr: impl IntoSignalLike<Target = A>,
    key_f: impl Fn(&T, usize) -> K + 'static,
  ) -> Self
  where
    A: Borrow<[T]> + 'static + ?Sized,
  {
    let arr = arr.into_signal_like().map_ref(|arr| arr.borrow());

    Self {
      arr: GenericSignalLike::from(arr),
      key_f: Rc::new(key_f),
      children: Rc::new(|_, _| Box::new(())),
    }
  }

  /// Sets the template generated for each item and its index.
  pub fn children<U>(
    mut self,
    children: impl Fn(ItemSignal<T>, Signal<usize>) -> U + 'static,
  ) -> Self
  where
    U: Template + 'static,
  {
    self.children = Rc::new(move |item, index| Box::new(children(item, index)));
    self
  }
}

impl<T> For<T, usize>
where
  T: 'static,
{
  /// Creates a collection template keyed by each item's index.
  pub fn each_with_index_key<A>(arr: impl IntoSignalLike<Target = A>) -> Self
  where
    A: Borrow<[T]> + 'static + ?Sized,
  {
    Self::each(arr, |_, i| i)
  }
}

impl<T, K> Clone for For<T, K> {
  fn clone(&self) -> Self {
    Self {
      arr: self.arr.clone(),
      key_f: self.key_f.clone(),
      children: self.children.clone(),
    }
  }
}

/// A signal for the current value of a collection item.
pub struct ItemSignal<T> {
  trigger: Signal<()>,
  arr: Signal<GenericSignalLike<[T]>>,
  index: Signal<usize>,
}

impl<T> Clone for ItemSignal<T> {
  fn clone(&self) -> Self {
    Self {
      trigger: self.trigger.clone(),
      arr: self.arr.clone(),
      index: self.index.clone(),
    }
  }
}

impl<T> Copy for ItemSignal<T> {}

impl<T> SignalLike for ItemSignal<T>
where
  T: 'static,
{
  type Target = T;

  fn get(&self) -> SignalRef<Self::Target> {
    let index = self.index;

    self.trigger.get();
    self
      .arr
      .peek()
      .clone()
      .map_ref(move |arr| &arr[*index.peek()])
      .peek()
  }
}

struct KeyMeta {
  nodes: TemplateNode,
  _handle: ScopeHandle,
}

impl<T, K> Template for For<T, K>
where
  T: 'static,
  K: Eq + Hash + 'static,
{
  fn build(&self) -> TemplateNode {
    let arr = self.arr.clone();
    let key_f = self.key_f.clone();
    let children = self.children.clone();

    let anchor = create_anchor();
    let item_nodes = Rc::new(RefCell::new(vec![]));
    let result = TemplateNode::from(vec![
      anchor.clone().into(),
      TemplateNode::Fragment(item_nodes.clone()),
    ]);

    let mut key_map = HashMap::<Rc<K>, KeyMeta>::new();
    let mutation_result =
      use_arr_mutation(self.arr.clone(), move |x, i| key_f(x, i));

    use_effect_with_deps(
      move || {
        for mutation in &mutation_result.get().0 {
          match mutation {
            ArrMutation::Remove(key, i) => {
              let i = *i;
              let key_meta = key_map.remove(key);

              item_nodes.borrow_mut().remove(i);

              if let Some(key_meta) = key_meta {
                for node in &key_meta.nodes {
                  node.parent_node().map(|parent| parent.remove_child(&node));
                }
              }
            }
            ArrMutation::Add(key, i) => {
              let (nodes, handle) = use_subscope(|| {
                let i = *i;
                let (index, index_setter) = use_signal(i);
                let (item_trigger, item_trigger_setter) = use_signal(());
                let item = ItemSignal {
                  trigger: item_trigger,
                  arr: use_signal(arr.clone()).0,
                  index,
                };

                use_effect({
                  let arr = arr.clone();

                  move || {
                    if *index.get() < arr.get().len() {
                      item_trigger_setter.set(());
                    }
                  }
                });

                use_effect({
                  let key = key.clone();

                  move || {
                    let index = mutation_result.get().1.get(&key).copied();

                    if let Some(index) = index {
                      index_setter.set_eq(index);
                    }
                  }
                });

                let result = children(item, index).build();

                item_nodes.borrow_mut().insert(i, result.clone());

                let mut item_anchor = if i > 0 {
                  TemplateNode::Fragment(item_nodes.clone()).last(Some(i - 1))
                } else {
                  None
                }
                .unwrap_or_else(|| anchor.clone());

                for node in &result {
                  item_anchor.parent_node().map(|parent| {
                    parent
                      .insert_before(&node, item_anchor.next_sibling().as_ref())
                  });
                  item_anchor = node;
                }

                result
              });

              key_map.insert(
                key.clone(),
                KeyMeta {
                  nodes,
                  _handle: handle,
                },
              );
            }
            ArrMutation::Move(key, from, to) => {
              let (from, to) = (*from, *to);
              let key_meta = key_map.get(key);

              item_nodes.borrow_mut().remove(from);
              item_nodes.borrow_mut().insert(
                to,
                key_meta.map(|meta| meta.nodes.clone()).unwrap_or_default(),
              );

              let mut item_anchor = if to > 0 {
                TemplateNode::Fragment(item_nodes.clone()).last(Some(to - 1))
              } else {
                None
              }
              .unwrap_or_else(|| anchor.clone());

              if let Some(key_meta) = key_meta {
                for node in &key_meta.nodes {
                  item_anchor.parent_node().map(|parent| {
                    parent
                      .insert_before(&node, item_anchor.next_sibling().as_ref())
                  });
                  item_anchor = node;
                }
              }
            }
          }
        }
      },
      (mutation_result,),
    );

    result
  }
}
