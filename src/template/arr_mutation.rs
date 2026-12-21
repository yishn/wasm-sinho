use crate::scope::{
  GenericSignalLike, Signal, SignalLike, use_priority_effect_with_deps,
  use_signal,
};
use indexmap::IndexMap;
use std::{hash::Hash, rc::Rc};
use wasm_bindgen::UnwrapThrowExt;

struct Removed<K> {
  key: Rc<K>,
  prev_index: usize,
  removed_before: usize,
}

fn get_index_map<T, K>(
  arr: &[T],
  key_f: impl Fn(&T, usize) -> K,
  prev_index_map: &IndexMap<Rc<K>, usize>,
) -> (IndexMap<Rc<K>, usize>, Vec<Removed<K>>)
where
  K: Eq + Hash,
{
  let mut index_map = IndexMap::new();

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

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum ArrMutation<K> {
  Add(Rc<K>, usize),
  Remove(Rc<K>, usize),
  Move(Rc<K>, usize, usize),
}

pub(super) fn use_arr_mutation<T, K>(
  arr: GenericSignalLike<[T]>,
  key_f: impl Fn(&T, usize) -> K + 'static,
) -> Signal<(Vec<ArrMutation<K>>, IndexMap<Rc<K>, usize>)>
where
  T: 'static,
  K: Eq + Hash + 'static,
{
  let (result, result_setter) = use_signal((vec![], IndexMap::new()));

  use_priority_effect_with_deps(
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

#[cfg(test)]
mod tests {
  use super::*;
  use crate::scope::{IntoSignalLike, use_effect, use_subscope};
  use std::time::Instant;

  struct Book {
    name: String,
    #[allow(unused)]
    published: u16,
  }

  fn book(name: &str, published: u16) -> Book {
    Book {
      name: name.to_owned(),
      published,
    }
  }

  #[test]
  fn use_arr_mutation_tracks_additions_removals_and_moves() {
    let (array, array_setter) = use_signal(vec![
      book("Book 1", 1992),
      book("Book 2", 1992),
      book("Book 3", 2000),
      book("Book 4", 2024),
    ]);
    let (mutations_log, mutations_log_setter) = use_signal(vec![]);

    use_subscope(move || {
      let mutation_result = use_arr_mutation(
        array.map_ref(Vec::as_slice).into_generic_signal_like(),
        |entry, _| entry.name.clone(),
      );

      use_effect(move || {
        mutations_log_setter.update_mut(move |log| {
          log.extend(mutation_result.get().0.iter().cloned());
        });
      });

      assert_eq!(
        &*mutations_log.get(),
        &vec![
          ArrMutation::Add(Rc::new("Book 1".to_owned()), 0),
          ArrMutation::Add(Rc::new("Book 2".to_owned()), 1),
          ArrMutation::Add(Rc::new("Book 3".to_owned()), 2),
          ArrMutation::Add(Rc::new("Book 4".to_owned()), 3),
        ]
      );

      mutations_log_setter.set(vec![]);
      array_setter.set(vec![
        book("Book 3", 2000),
        book("Book 6", 2025),
        book("Book 1", 1992),
        book("Book 5", 2024),
      ]);

      assert_eq!(
        &*mutations_log.get(),
        &vec![
          ArrMutation::Remove(Rc::new("Book 2".to_owned()), 1),
          ArrMutation::Remove(Rc::new("Book 4".to_owned()), 2),
          ArrMutation::Move(Rc::new("Book 3".to_owned()), 1, 0),
          ArrMutation::Add(Rc::new("Book 6".to_owned()), 1),
          ArrMutation::Add(Rc::new("Book 5".to_owned()), 3),
        ]
      );

      mutations_log_setter.set(vec![]);
      array_setter.update_mut(|books| {
        books.sort_by(|left, right| left.name.cmp(&right.name))
      });

      assert_eq!(
        &*mutations_log.get(),
        &vec![
          ArrMutation::Move(Rc::new("Book 1".to_owned()), 2, 0),
          ArrMutation::Move(Rc::new("Book 5".to_owned()), 3, 2),
        ]
      );
    });
  }

  #[test]
  fn use_arr_mutation_repeated_list_updates_smoke_test() {
    let size = 200;
    let iterations = 400;
    let (array, array_setter) = use_signal((0..size).collect::<Vec<_>>());
    let (total_mutations, total_mutations_setter) = use_signal(0usize);

    use_subscope(move || {
      let mutation_result = use_arr_mutation(
        array.map_ref(Vec::as_slice).into_generic_signal_like(),
        |entry, _| *entry,
      );

      use_effect(move || {
        let mutation_count = mutation_result.get().0.len();
        total_mutations_setter.update(move |total| total + mutation_count);
      });

      let start = Instant::now();

      for iteration in 0..iterations {
        let shift = iteration % size;

        array_setter.update(move |items| {
          let mut items = items.clone();
          items.rotate_left(shift);
          items
        });
      }

      assert!(
        *total_mutations.get() > 0,
        "expected repeated list updates to produce mutations"
      );
      println!(
        "[benchmark] use_arr_mutation: {iterations} updates on {size} items in {:.2?}",
        start.elapsed()
      );
    });
  }
}
