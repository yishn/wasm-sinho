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

use crate::If;
use crate::SignalLike;
use crate::h;
use crate::template::Template;
use crate::use_ref;
use crate::use_signal;
use js_sys::Number;
use wasm_bindgen::JsCast;
use wasm_bindgen::UnwrapThrowExt;
use wasm_bindgen::prelude::Upcast;
use web_sys::HtmlElement;
use web_sys::HtmlInputElement;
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
  fn render(self, _: &HtmlElement) -> impl Template {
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
  fn render(self, _: &HtmlElement) -> impl Template {
    let (count, count_setter) = use_signal(0);
    let counter = use_ref::<Option<web_sys::Node>>(|| None);
    let (show_counter, show_counter_setter) = use_signal(true);

    use_effect(move || {
      self
        .on_count_change
        .dispatch(CustomEventOpts::new((*count.get()).into()));
    });

    (
      h!(p).children(
        h!(label).children((
          h!(input)
            .set("type", || "checkbox".into())
            .set("checked", move || (*show_counter.get()).into())
            .on::<web_sys::Event>("change", move |evt| {
              show_counter_setter.set(
                evt
                  .current_target()
                  .unwrap_throw()
                  .unchecked_ref::<HtmlInputElement>()
                  .checked(),
              );
            }),
          " Show counter",
        )),
      ),
      If::new(show_counter).children((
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
      )),
    )
  }
}
