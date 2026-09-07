use js_sys::{Boolean, JsString};
use sinho::{
  Component, CustomEvent, CustomEventOpts, Else, EventProp, For, If, Prop, Props,
  RustEvent, SignalLike, Source, Template, h, use_ref, use_signal,
};
use uuid::Uuid;
use wasm_bindgen::{JsCast, UnwrapThrowExt};
use web_sys::HtmlInputElement;

#[derive(Props, Debug, Clone, Copy)]
struct TodoListItem {
  id: Prop<Uuid>,
  completed: Prop<bool>,
  text: Prop<String>,
  on_completed_change: EventProp<CustomEvent<Boolean>>,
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
      text: Prop::new("".into())
        .default_js_conversion()
        .default_attribute()
        .finish(),
      on_completed_change: EventProp::new().finish(),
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
      If::new(self.completed).children(h!(del).children(self.text)),
      Else::new().children(self.text),
    ))
  }
}

#[derive(Props, Debug, Clone, Copy)]
struct TodoList {
  list: Prop<Vec<(Uuid, bool, String)>>,
  on_completed_change: EventProp<RustEvent<(Uuid, bool)>>,
}

impl Default for TodoList {
  fn default() -> Self {
    Self {
      list: Prop::new(vec![]).finish(),
      on_completed_change: EventProp::new().finish(),
    }
  }
}

impl Component for TodoList {
  fn render(self) -> impl Template {
    h!(ul).children(
      //
      For::each(self.list, |item, _| item.0).children(move |item, _| {
        h!(li).children(h!(
          TodoListItem::default()
            .id(move || item.get().0)
            .completed(move || item.get().1)
            .text(item.map(|item| &item.2))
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
    let (todos, todos_setter) =
      use_signal(vec![(Uuid::new_v4(), false, "Buy milk".into())]);
    let add_todo_input_ref = use_ref(Source::new(None));

    (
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
          })
      ),
      h!(p).children(
        h!(form).children((
          h!(input).dom_ref(add_todo_input_ref).set("type", "text"),
          " ",
          h!(button)
            .set("type", "submit")
            .on::<web_sys::Event>("click", move |evt| {
              evt.prevent_default();

              if let Some(input) = &*add_todo_input_ref.get() {
                let input = input.unchecked_ref::<HtmlInputElement>();
                let text = input.value();

                if text != "" {
                  input.set_value("");
                  input.focus().ok();
                  todos_setter.update_mut(|todos| {
                    todos.push((Uuid::new_v4(), false, text));
                  });
                }
              }
            })
            .children("+"),
          " ",
          h!(button)
            .set("type", "button")
            .on::<web_sys::Event>("click", move |evt| {
              evt.prevent_default();

              todos_setter.update_mut(|todos| {
                todos
                  .sort_by(|x, y| x.2.to_lowercase().cmp(&y.2.to_lowercase()));
              });
            })
            .children("Sort"),
          " ",
          h!(button)
            .set("type", "button")
            .on::<web_sys::Event>("click", move |evt| {
              evt.prevent_default();

              todos_setter.update_mut(|todos| {
                todos.retain(|item| !item.1);
              });
            })
            .children("Delete Completed"),
        )),
      ),
    )
  }
}
