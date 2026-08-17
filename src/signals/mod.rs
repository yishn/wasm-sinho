mod effect;
mod scope;
mod signal;

pub use effect::*;
pub use scope::*;
pub use signal::*;

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn nested_effects_and_cleanups() {
    let (logs, logs_setter) = use_signal(vec![]);

    let (_, handler) = use_subscope(|| {
      let (greeting, greeting_setter) = use_signal(String::from("Greetings!"));
      let (first_name, first_name_setter) = use_signal(String::from("Yichuan"));
      let (last_name, last_name_setter) = use_signal(String::from("Shen"));
      let full_name = use_memo(move || {
        format!("{} {}", &*first_name.get(), &*last_name.get())
      });

      use_effect(move || {
        let (_, handler_nested) = use_subscope(move || {
          use_effect(move || {
            logs_setter.update(move |mut logs| {
              logs.push(greeting.get().clone());
              logs
            });
          });
        });

        logs_setter.update(move |mut logs| {
          logs.push(format!("Hello World, {}", &*full_name.get()));
          logs
        });

        move || {
          logs_setter.update(move |mut logs| {
            logs.push(format!("Bye, {}!", &*full_name.get()));
            logs
          });

          drop(handler_nested);
        }
      });

      greeting_setter.set(String::from("Hiya!"));

      use_batch(|| {
        first_name_setter.set(String::from("Ryan"));
        last_name_setter.set(String::from("Neugber"));
      });
    });

    drop(handler);

    assert_eq!(
      &*logs.get(),
      &vec![
        "Greetings!",
        "Hello World, Yichuan Shen",
        "Hiya!",
        "Bye, Yichuan Shen!",
        "Hiya!",
        "Hello World, Ryan Neugber",
        "Bye, Ryan Neugber!",
      ]
    );
  }

  #[test]
  fn manually_track_effect_dependencies() {
    let (logs, logs_setter) = use_signal(vec![]);

    let (greeting, greeting_setter) = use_signal(String::from("Hello, World!"));

    let (_, handler) = use_subscope(|| {
      use_effect_with_deps(
        move || {
          logs_setter.update(move |mut logs| {
            logs.push(greeting.get().clone());
            logs
          });
        },
        (greeting,),
      );

      greeting_setter.set(String::from("Hiya!"));
      greeting_setter.set(String::from("Greetings!"));

      assert_eq!(&*logs.get(), &vec!["Hello, World!", "Hiya!", "Greetings!"]);
    });

    drop(handler);
    logs_setter.set(vec![]);

    let (first_name, first_name_setter) = use_signal(String::from("Yichuan"));
    let (last_name, last_name_setter) = use_signal(String::from("Shen"));
    let full_name =
      use_memo(move || format!("{} {}", &*first_name.get(), &*last_name.get()));

    let (_, handler) = use_subscope(move || {
      use_effect_with_deps(
        move || {
          logs_setter.update(move |mut logs| {
            logs.push(format!("{} {}", &*greeting.get(), &*full_name.get()));
            logs
          });
        },
        (full_name,),
      );

      assert_eq!(&*logs.get(), &vec!["Greetings! Yichuan Shen"]);

      greeting_setter.set(String::from("Good morning"));
      assert_eq!(&*logs.get(), &vec!["Greetings! Yichuan Shen"]);

      use_batch(|| {
        first_name_setter.set(String::from("Ryan"));
        last_name_setter.set(String::from("Neugber"));
      });

      assert_eq!(
        &*logs.get(),
        &vec!["Greetings! Yichuan Shen", "Good morning Ryan Neugber",]
      );
    });

    drop(handler);
  }

  #[test]
  fn manually_track_effect_dependencies_with_use_memo() {
    let (_, handler) = use_subscope(|| {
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

    drop(handler);
  }
}
