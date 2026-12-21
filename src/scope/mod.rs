//! Reactive state primitives and lifecycle-scoped computations.

mod effect;
mod scope;
mod signal;

pub use effect::*;
pub use scope::*;
pub use signal::*;

#[cfg(test)]
mod tests {
  use super::*;
  use std::{cell::{Cell, RefCell}, rc::Rc};

  #[test]
  fn nested_flush_preserves_effect_dependencies() {
    let values = Rc::new(RefCell::new(Vec::new()));
    let (_, handle) = use_subscope(|| {
      let width = use_ref(0);
      let height = use_ref(0);
      let values = values.clone();

      use_effect(move || {
        let size = (*width.get(), *height.get());
        width.get();
        height.get();
        values.borrow_mut().push(size);
        flush_batch();
      });

      use_batch(|| {
        width.set(1);
        height.set(2);
      });
      width.set(3);
      height.set(4);
    });

    assert_eq!(&*values.borrow(), &[(0, 0), (1, 2), (3, 2), (3, 4)]);
    drop(handle);
  }

  #[test]
  fn disposing_scopes_removes_signal_subscriptions() {
    let (source, set_source) = use_signal(0);
    let runs = Rc::new(Cell::new(0));
    let (_, survivor) = use_subscope(|| {
      let runs = runs.clone();
      use_effect(move || {
        source.get();
        runs.set(runs.get() + 1);
      });
    });
    let baseline = source.effects.read().len();

    for _ in 0..32 {
      let (nested, handle) = use_subscope(|| {
        use_effect(move || {
          source.get();
          source.get();
        });
        use_effect_with_deps(|| {}, (source,));
        let (_, nested) = use_subscope(|| {
          use_effect(move || {
            source.get();
          });
        });
        nested
      });
      drop(handle);
      drop(nested);
      assert_eq!(source.effects.read().len(), baseline);
    }

    set_source.set(1);
    assert_eq!(runs.get(), 2);
    drop(survivor);
    assert!(source.effects.read().is_empty());
  }

  #[test]
  fn parent_priority_effect_disposes_queued_child_before_it_runs() {
    let (source, set_source) = use_signal(true);
    let child_runs = Rc::new(Cell::new(0));
    let (_, parent) = use_subscope(|| {
      let (_, child) = use_subscope(|| {
        let child_runs = child_runs.clone();
        use_priority_effect(move || {
          source.get();
          child_runs.set(child_runs.get() + 1);
        });
      });
      let mut child = Some(child);
      use_priority_effect(move || {
        if !*source.get() {
          drop(child.take());
        }
      });
    });

    set_source.set(false);
    assert_eq!(child_runs.get(), 1);
    drop(parent);
  }

  #[test]
  fn disposing_effect_unsubscribes_before_cleanup_updates() {
    let (source, set_source) = use_signal(0);
    let runs = Rc::new(Cell::new(0));
    let (_, handle) = use_subscope(|| {
      let runs = runs.clone();
      use_effect(move || {
        source.get();
        runs.set(runs.get() + 1);
        move || set_source.set(1)
      });
    });

    drop(handle);
    assert_eq!(*source.get(), 1);
    assert_eq!(runs.get(), 1);
    assert!(source.effects.read().is_empty());
  }

  #[test]
  fn disposing_effect_tolerates_already_disposed_dependencies() {
    let (_, parent) = use_subscope(|| {
      let (source, child) = use_subscope(|| use_signal(0).0);
      use_effect(move || {
        source.get();
      });
      drop(child);
    });

    drop(parent);
  }

  #[test]
  fn child_cleanup_does_not_rerun_disposing_parent_effect() {
    let (source, set_source) = use_signal(0);
    let runs = Rc::new(Cell::new(0));
    let (child, parent) = use_subscope(|| {
      let runs = runs.clone();
      use_effect(move || {
        source.get();
        runs.set(runs.get() + 1);
      });
      use_subscope(|| {
        use_effect_once(|| move || set_source.set(1));
      })
      .1
    });

    drop(parent);
    drop(child);
    assert_eq!(*source.get(), 1);
    assert_eq!(runs.get(), 1);
  }

  #[test]
  fn nested_effects_and_cleanups() {
    let (logs, logs_setter) = use_signal(vec![]);

    let (_, handle) = use_subscope(|| {
      let (greeting, greeting_setter) = use_signal(String::from("Greetings!"));
      let (first_name, first_name_setter) = use_signal(String::from("Yichuan"));
      let (last_name, last_name_setter) = use_signal(String::from("Shen"));
      let full_name =
        use_memo(move || format!("{} {}", first_name.get(), last_name.get()));

      use_effect(move || {
        let (_, handle_nested) = use_subscope(move || {
          use_effect(move || {
            logs_setter.update_mut(move |logs| {
              logs.push(greeting.get().clone());
            });
          });
        });

        logs_setter.update_mut(move |logs| {
          logs.push(format!("Hello World, {}", full_name.get()));
        });

        move || {
          logs_setter.update_mut(move |logs| {
            logs.push(format!("Bye, {}!", full_name.get()));
          });

          drop(handle_nested);
        }
      });

      greeting_setter.set(String::from("Hiya!"));

      use_batch(|| {
        first_name_setter.set(String::from("Ryan"));
        last_name_setter.set(String::from("Black"));
      });
    });

    drop(handle);

    assert_eq!(
      &*logs.get(),
      &vec![
        "Greetings!",
        "Hello World, Yichuan Shen",
        "Hiya!",
        "Bye, Yichuan Shen!",
        "Hiya!",
        "Hello World, Ryan Black",
        "Bye, Ryan Black!",
      ]
    );
  }

  #[test]
  fn manually_track_effect_dependencies() {
    let (logs, logs_setter) = use_signal(vec![]);
    let (greeting, greeting_setter) = use_signal(String::from("Hello, World!"));

    let (_, handle) = use_subscope(|| {
      use_effect_with_deps(
        move || {
          logs_setter.update_mut(move |logs| {
            logs.push(greeting.get().clone());
          });
        },
        (greeting,),
      );

      greeting_setter.set(String::from("Hiya!"));
      greeting_setter.set(String::from("Greetings!"));

      assert_eq!(&*logs.get(), &vec!["Hello, World!", "Hiya!", "Greetings!"]);
    });

    drop(handle);
    logs_setter.set(vec![]);

    let (first_name, first_name_setter) = use_signal(String::from("Yichuan"));
    let (last_name, last_name_setter) = use_signal(String::from("Shen"));
    let full_name = move || format!("{} {}", first_name.get(), last_name.get());

    let (_, handle) = use_subscope(move || {
      use_effect_with_deps(
        move || {
          logs_setter.update_mut(move |logs| {
            logs.push(format!("{} {}", greeting.get(), full_name.get()));
          });
        },
        (full_name,),
      );

      assert_eq!(&*logs.get(), &vec!["Greetings! Yichuan Shen"]);

      greeting_setter.set(String::from("Good morning"));
      assert_eq!(&*logs.get(), &vec!["Greetings! Yichuan Shen"]);

      use_batch(|| {
        first_name_setter.set(String::from("Ryan"));
        last_name_setter.set(String::from("Black"));
      });

      assert_eq!(
        &*logs.get(),
        &vec!["Greetings! Yichuan Shen", "Good morning Ryan Black",]
      );
    });

    drop(handle);
  }

  #[test]
  fn manually_track_effect_dependencies_with_use_memo() {
    let (_, handle) = use_subscope(|| {
      let (a, set_a) = use_signal(1);
      let (b, set_b) = use_signal(1);
      let b_memo = use_memo(move || *b.get());
      let (trigger_count, trigger_count_setter) = use_signal(0);

      use_effect_with_deps(
        move || {
          trigger_count_setter.update(|count| count + 1);
        },
        (b_memo, a),
      );

      use_batch(|| {
        set_a.update(|n| n + 1);
        set_b.update(|n| n + 1);
      });

      assert_eq!(*trigger_count.get(), 2);
    });

    drop(handle);
  }

  #[test]
  fn ref_signal_set_updates_dependants() {
    let (logs, logs_setter) = use_signal(vec![]);

    let (_, handle) = use_subscope(|| {
      let value = use_ref(0);

      use_effect(move || {
        logs_setter.update_mut(move |logs| logs.push(*value.get()));
      });

      value.set(1);
      value.set(2);
    });

    assert_eq!(&*logs.get(), &vec![0, 1, 2]);
    drop(handle);
  }

  #[test]
  fn ref_signal_set_signal_updates_dependants() {
    let (logs, logs_setter) = use_signal(vec![]);
    let (source, source_setter) = use_signal(1);

    let (_, handle) = use_subscope(|| {
      let value = use_ref(0);

      use_effect(move || {
        logs_setter.update_mut(move |logs| logs.push(*value.get()));
      });

      value.set(source);
      source_setter.set(2);
    });

    assert_eq!(&*logs.get(), &vec![0, 1, 2]);
    drop(handle);
  }

  #[test]
  fn context_basic_read() {
    let (_, handle) = use_subscope(|| {
      let ctx = provide_context(42u32, || use_context::<u32>());
      assert_eq!(*ctx.get(), 42);
    });
    drop(handle);
  }

  #[test]
  fn context_default_fallback() {
    let (_, handle) = use_subscope(|| {
      let ctx = use_context::<u32>();
      assert_eq!(*ctx.get(), 0);
    });
    drop(handle);
  }

  #[test]
  fn context_nested_shadowing() {
    let (_, handle) = use_subscope(|| {
      provide_context(1u32, || {
        let outer_ctx = use_context::<u32>();
        assert_eq!(*outer_ctx.get(), 1);

        provide_context(2u32, || {
          let inner_ctx = use_context::<u32>();
          assert_eq!(*inner_ctx.get(), 2);
        });

        assert_eq!(*outer_ctx.get(), 1);
      });
    });
    drop(handle);
  }

  #[test]
  fn context_reactive_update() {
    let (logs, logs_setter) = use_signal(vec![]);

    let (_, handle) = use_subscope(|| {
      let (value, set_value) = use_signal(0u32);

      provide_context(value, move || {
        let ctx = use_context::<u32>();

        use_effect(move || {
          logs_setter.update_mut(move |logs| logs.push(*ctx.get()));
        });

        set_value.set(1);
        set_value.set(2);
      });
    });

    assert_eq!(&*logs.get(), &vec![0, 1, 2]);
    drop(handle);
  }
}
