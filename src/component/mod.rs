mod component;
mod event;
mod prop;
mod setup;

use crate::Source;
pub use component::*;
pub use event::*;
pub use prop::*;
pub use setup::*;
pub use sinho_proc_macros::Props;

#[wasm_bindgen::prelude::wasm_bindgen(start)]
fn start() {
  use crate::Props;
  use crate::h;
  use crate::template::IntoTemplate;
  use crate::{Source, use_signal};
  use web_sys::Event;
  use web_sys::HtmlElement;
  use web_sys::console;

  #[derive(Props, Debug, Clone, Copy)]
  struct Counter {
    greeting: Prop<String>,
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
  struct App;

  impl Component for App {
    fn tag_name() -> &'static str {
      "x-app"
    }

    fn render(self, _: &HtmlElement) -> impl IntoTemplate {
      let (count, count_setter) = use_signal(0);

      (
        h!(
          Counter::default()
            .greeting(Source("Good morning".into()))
            .count(count)
        ),
        h!(button)
          .set("type", Source("button".into()))
          .on::<Event>("click", move |_| count_setter.update(|n| n + 1))
          .children("Increment"),
        " ",
        h!(button)
          .set("type", Source("button".into()))
          .on::<Event>("click", move |_| count_setter.update(|n| n - 1))
          .children("Decrement"),
      )
    }
  }

  App::define_component("");
  Counter::define_component("");

  let app = component::create_html_element(|| App);

  console::log_1(&app);
}
