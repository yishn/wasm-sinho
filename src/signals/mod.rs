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
    let (logs, logs_setter) = use_signal(vec![]);

    let (_, destroy) = use_subscope(|| {
      let (greeting, greeting_setter) = use_signal(String::from("Greetings!"));
      let (first_name, first_name_setter) = use_signal(String::from("Yichuan"));
      let (last_name, last_name_setter) = use_signal(String::from("Shen"));
      let full_name = use_memo(move || {
        format!("{} {}", &*first_name.get(), &*last_name.get())
      });

      use_effect(move || {
        let (_, destroy_nested) = use_subscope(move || {
          use_effect(move || {
            logs_setter.update(move |mut logs| {
              logs.push(greeting.get().clone());
              println!("> {}", logs.last().unwrap());
              logs
            });
          });
        });

        logs_setter.update(move |mut logs| {
          logs.push(format!("Hello World, {}", &*full_name.get()));
          println!("> {}", logs.last().unwrap());
          logs
        });

        move || {
          logs_setter.update(move |mut logs| {
            logs.push(format!("Bye, {}!", &*full_name.get()));
            println!("> {}", logs.last().unwrap());
            logs
          });

          destroy_nested();
        }
      });

      greeting_setter.set(String::from("Hiya!"));

      use_batch(|| {
        println!("Setting first name...");
        first_name_setter.set(String::from("Daniel"));

        println!("Setting last name...");
        last_name_setter.set(String::from("Neugber"));
      });
    });

    destroy();

    assert_eq!(
      &*logs.get(),
      &vec![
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
}
