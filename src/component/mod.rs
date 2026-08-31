mod component;
mod event;
mod prop;
mod setup;

pub use component::*;
pub use event::*;
pub use prop::*;
pub use setup::*;
pub use sinho_proc_macros::Props;

#[wasm_bindgen::prelude::wasm_bindgen(start)]
fn start() {
  use crate::Props;
  use crate::scope::SignalLike;
  use crate::template::ElementBuilder;
  use crate::template::IntoTemplate;
  use js_sys::Number;
  use web_sys::HtmlElement;
  use web_sys::console;

  struct Person;

  #[derive(Props, Debug, Clone, Copy)]
  struct Counter {
    greeting: Prop<String>,
    count: Prop<(i32, i32)>,
    person: Prop<Person>,
    on_change: Event<CustomEvent<Number>>,
  }

  impl Default for Counter {
    fn default() -> Self {
      Self {
        greeting: Prop::new("Hello".into()).default_js_conversion().finish(),
        count: Prop::new((0, 0))
          .js_conversion::<Number>(
            |value| value.clone().as_f64().map(|x| (x as i32, 0)).ok_or(value),
            |value| (value.0 - value.1).into(),
          )
          .default_attribute("count")
          .finish(),
        person: Prop::new(Person).finish(),
        on_change: Event::new().finish(),
      }
    }
  }

  impl Component for Counter {
    fn tag_name() -> &'static str {
      "x-counter"
    }

    fn render(self, _: &HtmlElement) -> impl IntoTemplate {
      ElementBuilder::tag("div").children(("Counter: ", move || {
        self.count.get().0 - self.count.get().1
      }))
    }
  }

  Counter::define_component("");

  let counter = component::create_html_element(|| Counter::default());

  console::log_1(&counter);
}
