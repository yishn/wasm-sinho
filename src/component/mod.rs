mod component;
mod event;
mod prop;
mod setup;

use crate::classnames;
pub use component::*;
pub use event::*;
pub use prop::*;
pub use setup::*;
pub use sinho_proc_macros::Props;

#[wasm_bindgen::prelude::wasm_bindgen(start)]
fn start() {
  use crate::Props;
  use crate::SignalLike;
  use crate::h;
  use crate::template::IntoTemplate;
  use crate::use_ref;
  use crate::use_signal;
  use js_sys::Array;
  use js_sys::Number;
  use web_sys::HtmlElement;
  use web_sys::console;

  #[derive(Props, Debug, Clone, Copy)]
  struct Counter {
    /// A greeting for the user
    greeting: Prop<String>,
    /// The count value
    count: Prop<i32>,
  }

  impl Default for Counter {
    fn default() -> Self {
      Self {
        greeting: Prop::new("Hello".into()).default_js_conversion().finish(),
        count: Prop::new(0)
          .default_js_conversion()
          .default_attribute()
          .finish(),
      }
    }
  }

  impl Component for Counter {
    fn tag_name() -> &'static str {
      "x-counter"
    }

    fn render(self, _: &HtmlElement) -> impl IntoTemplate {
      (
        h!(h1).children(self.greeting),
        h!(p).children(("Counter: ", self.count)),
      )
    }
  }

  #[derive(Props, Debug, Default, Clone, Copy)]
  struct App {
    on_count_change: Event<CustomEvent<Number>>,
  }

  impl Component for App {
    fn tag_name() -> &'static str {
      "x-app"
    }

    fn render(self, _: &HtmlElement) -> impl IntoTemplate {
      let (count, count_setter) = use_signal(0);
      let counter = use_ref::<Option<web_sys::Node>>(|| None);

      use_effect(move || {
        self
          .on_count_change
          .dispatch(CustomEventOpts::new((*count.get()).into()));
      });

      (
        h!(Counter::default().greeting("Good morning").count(count))
          .class(classnames!("counter"))
          .dom_ref(counter),
        h!(button)
          .set("type", || "button".into())
          .on::<web_sys::Event>("click", move |_| {
            count_setter.update(|n| n + 1)
          })
          .children("Increment"),
        " ",
        h!(button)
          .set("type", || "button".into())
          .on::<web_sys::Event>("click", move |_| {
            count_setter.update(|n| n - 1)
          })
          .children("Decrement"),
      )
    }
  }

  App::define_component("");
  Counter::define_component("");

  let app = h!(App::default().on_count_change(|evt| console::log_1(evt)))
    .into_template()
    .build()
    .collect::<Array>();

  console::log_1(&app);
}
