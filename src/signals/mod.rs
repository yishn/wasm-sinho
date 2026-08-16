mod effect;
mod scope;
mod signal;

pub use effect::*;
pub use scope::*;
pub use signal::*;

#[cfg(test)]
mod tests {
  use super::*;
  use std::{cell::RefCell, rc::Rc};

  #[test]
  fn nested_effects_and_cleanups() {
    let logs = Rc::new(RefCell::new(Vec::new()));

    let (_, destroy) = use_subscope(|| {
      let (greeting, set_greeting) = use_signal(String::from("Greetings!"));
      let (first_name, set_first_name) = use_signal(String::from("Yichuan"));
      let (last_name, set_last_name) = use_signal(String::from("Shen"));
      let full_name = use_memo(move || {
        format!("{} {}", &*first_name.get(), &*last_name.get())
      });

      use_effect({
        let logs = logs.clone();
        let greeting = greeting;
        let full_name = full_name;

        move || {
          let nested_cleanup = Rc::new(RefCell::new(None));
          let nested_cleanup_for_scope = nested_cleanup.clone();
          let logs = logs.clone();
          let greeting = greeting;

          let (_, destroy_nested) = use_subscope({
            let logs = logs.clone();

            move || {
              use_effect({
                move || {
                  logs.borrow_mut().push((&*greeting.get()).clone());
                }
              });
            }
          });

          *nested_cleanup_for_scope.borrow_mut() = Some(destroy_nested);

          logs
            .borrow_mut()
            .push(format!("Hello World, {}", &*full_name.get()));

          let logs_cleanup = logs.clone();
          let full_name_cleanup = full_name;
          let nested_cleanup = nested_cleanup;

          move || {
            logs_cleanup
              .borrow_mut()
              .push(format!("Bye, {}!", &*full_name_cleanup.get()));
            if let Some(destroy_nested) = nested_cleanup.borrow_mut().take() {
              destroy_nested();
            }
          }
        }
      });

      set_greeting.set(String::from("Hiya!"));

      use_batch(|| {
        set_first_name.set(String::from("Daniel"));
        set_last_name.set(String::from("Neugber"));
      });
    });

    destroy();

    assert_eq!(
      *logs.borrow(),
      vec![
        "Greetings!",
        "Hello World, Yichuan Shen",
        "Hiya!",
        "Bye, Yichuan Shen!",
        "Hiya!",
        "Hello World, Daniel Neugber",
        "Bye, Daniel Neugber!",
      ]
    );
  }

  #[test]
  fn manually_track_effect_dependencies() {
    let logs = Rc::new(RefCell::new(Vec::new()));
    let (greeting, set_greeting) = use_signal(String::from("Hello, World!"));

    let (_, destroy) = use_subscope(|| {
      use_effect_with_deps(
        {
          let logs = logs.clone();
          let greeting = greeting;

          move || {
            logs.borrow_mut().push(greeting.get().to_string());
          }
        },
        (greeting,),
      );

      set_greeting.set(String::from("Hiya!"));
      set_greeting.set(String::from("Greetings!"));

      assert_eq!(*logs.borrow(), vec!["Hello, World!", "Hiya!", "Greetings!"]);
    });

    destroy();
    logs.borrow_mut().clear();

    let (first_name, set_first_name) = use_signal(String::from("Yichuan"));
    let (last_name, set_last_name) = use_signal(String::from("Shen"));
    let full_name =
      use_memo(move || format!("{} {}", &*first_name.get(), &*last_name.get()));

    let (_, destroy_2) = use_subscope(|| {
      use_effect_with_deps(
        {
          let logs = logs.clone();
          let greeting = greeting;
          let full_name = full_name;

          move || {
            logs.borrow_mut().push(format!(
              "{} {}",
              &*greeting.get(),
              &*full_name.get()
            ));
          }
        },
        (full_name,),
      );

      assert_eq!(*logs.borrow(), vec!["Greetings! Yichuan Shen"]);

      set_greeting.set(String::from("Good morning"));
      assert_eq!(*logs.borrow(), vec!["Greetings! Yichuan Shen"]);

      use_batch(|| {
        set_first_name.set(String::from("Daniel"));
        set_last_name.set(String::from("Neugber"));
      });

      assert_eq!(
        *logs.borrow(),
        vec!["Greetings! Yichuan Shen", "Good morning Daniel Neugber"]
      );
    });

    destroy_2();
  }

  #[test]
  fn manually_track_effect_dependencies_with_use_memo() {
    let (_, destroy) = use_subscope(|| {
      let (a, set_a) = use_signal(1_i32);
      let (b, set_b) = use_signal(1_i32);
      let b_memo = use_memo(move || *b.get());
      let trigger_count = Rc::new(RefCell::new(0_i32));

      use_effect_with_deps(
        {
          let trigger_count = trigger_count.clone();

          move || {
            *trigger_count.borrow_mut() += 1;
          }
        },
        (b_memo, a),
      );

      use_batch(|| {
        set_a.update(|n| *n += 1);
        set_b.update(|n| *n += 1);
      });

      assert_eq!(*trigger_count.borrow(), 2);
    });

    destroy();
  }
}
