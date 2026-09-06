use js_sys::{Boolean, JsString};
use sinho::{
  Component, CustomEvent, CustomEventOpts, Else, Event, For, If, Prop, Props,
  RustEvent, SignalLike, Template, h, use_signal,
};
use uuid::Uuid;
use wasm_bindgen::{JsCast, UnwrapThrowExt};
use web_sys::{HtmlInputElement, console};

#[derive(Props, Debug, Clone, Copy)]
struct TodoListItem {
  id: Prop<Uuid>,
  completed: Prop<bool>,
  name: Prop<String>,
  on_completed_change: Event<CustomEvent<Boolean>>,
}

impl Default for TodoListItem {
  fn default() -> Self {
    Self {
      id: Prop::new(Uuid::new_v4())
        .js_conversion::<JsString>(
          |x| Uuid::parse_str(&x.as_string().unwrap()).map_err(|_| x),
          |x| x.to_string().into(),
        )
        .default_attribute()
        .finish(),
      completed: Prop::new(false)
        .default_js_conversion()
        .default_attribute()
        .finish(),
      name: Prop::new("".into())
        .default_js_conversion()
        .default_attribute()
        .finish(),
      on_completed_change: Event::new().finish(),
    }
  }
}

impl Component for TodoListItem {
  fn render(self) -> impl Template {
    h!(label).children((
      h!(input)
        .set("type", "checkbox")
        .set("checked", self.completed)
        .on::<web_sys::Event>("change", move |evt| {
          self.on_completed_change.dispatch(CustomEventOpts::new(
            evt
              .current_target()
              .unwrap_throw()
              .unchecked_ref::<HtmlInputElement>()
              .checked()
              .into(),
          ));
        }),
      " ",
      If::new(self.completed).children(h!(del).children(self.name)),
      Else::new().children(self.name),
    ))
  }
}

#[derive(Props, Debug, Clone, Copy)]
struct TodoList {
  list: Prop<Vec<(Uuid, bool, String)>>,
  on_completed_change: Event<RustEvent<(Uuid, bool)>>,
}

impl Default for TodoList {
  fn default() -> Self {
    Self {
      list: Prop::new(vec![]).finish(),
      on_completed_change: Event::new().finish(),
    }
  }
}

impl Component for TodoList {
  fn render(self) -> impl Template {
    h!(ul).children(
      //
      For::each(self.list, |x, _| x.0).children(move |item, _| {
        h!(li).children(h!(
          TodoListItem::default()
            .id(move || item.get().0)
            .completed(move || item.get().1)
            .name(item.map(|item| &item.2))
            .on_completed_change(move |evt| {
              let id = item.get().0;
              let completed = evt.detail().as_bool().unwrap_throw();

              self
                .on_completed_change
                .dispatch(CustomEventOpts::new((id, completed)));
            })
        ))
      }),
    )
  }
}

#[derive(Props, Default, Clone, Copy)]
struct App;

impl Component for App {
  fn render(self) -> impl Template {
    let (todos, todos_setter) = use_signal(vec![
      //
      (Uuid::new_v4(), false, "Buy milk".into()),
    ]);

    h!(
      TodoList::default()
        .list(todos)
        .on_completed_change(move |evt| {
          let detail = evt.detail();

          todos_setter.update_mut(move |todos| {
            if let Some(todo) =
              todos.iter_mut().find(|(id, _, _)| id == &detail.0)
            {
              todo.1 = detail.1;
            }
          });

          console::log_1(&format!("{:?}", &*todos.get()).into());
        })
    )
  }
}
