use super::{Template, TemplateNode};
use crate::{
  IntoSignalLike, SignalLike,
  scope::{
    ScopeHandle, Signal, SignalRef, SignalSetter, use_effect,
    use_effect_with_deps, use_signal, use_subscope,
  },
};
use std::{
  borrow::Borrow, collections::HashMap, fmt::Debug, hash::Hash, rc::Rc,
};
use wasm_bindgen::{UnwrapThrowExt, prelude::wasm_bindgen};
use web_sys::Node;

#[wasm_bindgen(module = "/src/template/element_builder.js")]
extern "C" {
  #[wasm_bindgen(js_name = createAnchor)]
  fn create_anchor() -> Node;
}

struct Removed<K> {
  key: Rc<K>,
  prev_index: usize,
  removed_before: usize,
}

fn get_index_map<T, K>(
  arr: &[T],
  key_f: impl Fn(&T, usize) -> K,
  prev_index_map: &HashMap<Rc<K>, usize>,
) -> (HashMap<Rc<K>, usize>, Vec<Removed<K>>)
where
  K: Eq + Hash,
{
  let mut index_map = HashMap::new();

  for i in 0..arr.len() {
    let key = Rc::new(key_f(arr.get(i).unwrap_throw(), i));

    if index_map.contains_key(&key) {
      panic!("duplicate key");
    }

    index_map.insert(key, i);
  }

  let mut removed_from_prev = vec![];
  let mut removed_before = 0;

  for (key, &i) in prev_index_map.iter() {
    if !index_map.contains_key(key) {
      removed_from_prev.push(Removed {
        key: key.clone(),
        prev_index: i,
        removed_before,
      });

      removed_before += 1;
    }
  }

  (index_map, removed_from_prev)
}

#[derive(Debug)]
enum ArrMutation<K> {
  Add(Rc<K>, usize),
  Remove(Rc<K>, usize),
  Move(Rc<K>, usize, usize),
}

fn use_arr_mutation<T, K>(
  arr: impl IntoSignalLike<Target = [T]>,
  key_f: impl Fn(&T, usize) -> K + 'static,
) -> Signal<(Vec<ArrMutation<K>>, HashMap<Rc<K>, usize>)>
where
  T: 'static,
  K: Eq + Hash + 'static,
{
  let (result, result_setter) = use_signal((vec![], HashMap::new()));
  let arr = Rc::new(arr.into_signal_like()) as Rc<dyn SignalLike<Target = [T]>>;

  use_effect_with_deps(
    {
      let arr = arr.clone();

      move || {
        let mut mutations = Vec::<ArrMutation<K>>::new();
        let result_ref = result.get();
        let prev_index_map = &result_ref.1;
        let (new_index_map, removed) =
          get_index_map(&arr.get(), &key_f, prev_index_map);

        for entry in removed {
          mutations.push(ArrMutation::Remove(
            entry.key,
            entry.prev_index - entry.removed_before,
          ));
        }

        for (key, &i) in new_index_map.iter() {
          let transform_to_old_index = |mut index: Option<usize>| {
            for mutation in &mutations {
              if let Some(i) = index {
                match mutation {
                  ArrMutation::Remove(_, j) => {
                    index = if i < *j {
                      index
                    } else if i == *j {
                      None
                    } else {
                      Some(i - 1)
                    };
                  }
                  ArrMutation::Add(_, j) => {
                    index = if i < *j { index } else { Some(i + 1) }
                  }
                  ArrMutation::Move(_, from, to) => {
                    index = if *to <= i && i < *from {
                      Some(i + 1)
                    } else if i == *from {
                      Some(*to)
                    } else {
                      index
                    };
                  }
                }
              } else {
                break;
              }
            }

            index
          };

          let prev_index =
            transform_to_old_index(prev_index_map.get(key).copied());

          if prev_index.is_none() {
            mutations.push(ArrMutation::Add(key.clone(), i));
          } else if let Some(prev_index) = prev_index
            && prev_index != i
          {
            mutations.push(ArrMutation::Move(key.clone(), prev_index, i));
          }
        }

        drop(result_ref);

        if mutations.len() > 0 {
          result_setter.set((mutations, new_index_map));
        }
      }
    },
    (arr,),
  );

  result
}

pub struct For<T, K> {
  arr: Rc<dyn SignalLike<Target = [T]>>,
  key_f: Rc<dyn Fn(&T, usize) -> K>,
  children: Rc<dyn Fn(ItemSignal<T>, Signal<usize>) -> Box<dyn Template>>,
}

impl<T, K> For<T, K>
where
  T: 'static,
  K: Eq + Hash + 'static,
{
  pub fn each<U>(
    arr: impl IntoSignalLike<Target = U>,
    key_f: impl Fn(&T, usize) -> K + 'static,
  ) -> Self
  where
    U: Borrow<[T]> + 'static,
  {
    let arr = arr.into_signal_like();
    let arr = arr.map(|arr| arr.borrow());

    Self {
      arr: Rc::new(arr),
      key_f: Rc::new(key_f),
      children: Rc::new(|_, _| Box::new(())),
    }
  }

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
  pub fn each_with_index_key<U>(arr: impl IntoSignalLike<Target = U>) -> Self
  where
    U: Borrow<[T]> + 'static,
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

pub struct ItemSignal<T> {
  arr: Signal<Rc<dyn SignalLike<Target = [T]>>>,
  index: (Signal<usize>, SignalSetter<usize>),
}

impl<T> Clone for ItemSignal<T> {
  fn clone(&self) -> Self {
    Self {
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
    let index = self.index.0;
    self
      .arr
      .get()
      .clone()
      .map(move |arr| &arr[*index.get()])
      .get()
  }
}

struct KeyMeta {
  nodes: Signal<TemplateNode>,
  _handle: ScopeHandle,
}

impl<T, K> Template for For<T, K>
where
  T: 'static,
  K: Eq + Hash + 'static,
{
  fn build(&self) -> Signal<TemplateNode> {
    let arr = self.arr.clone();
    let key_f = self.key_f.clone();
    let children = self.children.clone();

    let anchor_node = create_anchor();
    let (anchor, _) = use_signal::<TemplateNode>(anchor_node.clone().into());
    let (subnodes, subnodes_setter) = use_signal::<TemplateNode>(vec![].into());
    let (nodes, _) = use_signal::<TemplateNode>(vec![anchor, subnodes].into());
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

              subnodes_setter.update_mut(move |subnodes| {
                let TemplateNode::Fragment(subnodes) = subnodes else {
                  panic!()
                };
                subnodes.remove(i);
              });

              if let Some(key_meta) = key_meta {
                for node in key_meta.nodes.get().into_iter() {
                  node.parent_node().map(|parent| parent.remove_child(&node));
                }
              }
            }
            ArrMutation::Add(key, i) => {
              let (nodes, handle) = use_subscope(|| {
                let i = *i;
                let (index, index_setter) = use_signal(i);
                let item = ItemSignal {
                  arr: use_signal(arr.clone()).0,
                  index: use_signal(i),
                };

                use_effect({
                  let arr = arr.clone();

                  move || {
                    if *index.get() < arr.get().len() {
                      item.index.1.set(*index.get());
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

                subnodes_setter.update_mut(move |subnodes| {
                  let TemplateNode::Fragment(subnodes) = subnodes else {
                    panic!()
                  };

                  subnodes.insert(i, result);
                });

                let mut item_anchor = if i > 0 {
                  subnodes.get().last(Some(i - 1))
                } else {
                  None
                }
                .unwrap_or_else(|| anchor_node.clone());

                for node in result.get().into_iter() {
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
              let nodes = key_meta.map(|key_meta| key_meta.nodes);

              subnodes_setter.update_mut(move |subnodes| {
                let TemplateNode::Fragment(subnodes) = subnodes else {
                  panic!();
                };

                subnodes.remove(from);
              });

              let mut item_anchor = if to > 0 {
                subnodes.get().last(Some(to - 1))
              } else {
                None
              }
              .unwrap_or_else(|| anchor_node.clone());

              if let Some(nodes) = nodes {
                for node in nodes.get().into_iter() {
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

    nodes
  }
}
