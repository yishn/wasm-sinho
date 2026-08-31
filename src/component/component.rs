use super::Props;
use crate::{
  Source,
  scope::{
    Cleanup, Deps, ScopeHandle, SignalLike, provide_context, use_context,
    use_effect as _use_effect, use_effect_once as _use_effect_once,
    use_effect_with_deps as _use_effect_with_deps, use_subscope,
  },
  template::{IntoTemplate, RendererState},
};
use js_sys::{Array, Function};
use std::{any::type_name, cell::RefCell, rc::Rc};
use wasm_bindgen::{
  JsCast, JsValue, UnwrapThrowExt,
  prelude::{Closure, wasm_bindgen},
};
use web_sys::{HtmlElement, ShadowRoot};

#[wasm_bindgen(module = "/src/component/component.js")]
extern "C" {
  #[wasm_bindgen(js_name = "defineComponent", catch)]
  fn _define_component(
    name: &str,
    tag_name: &str,
    props: &Array,
  ) -> Result<JsValue, JsValue>;

  #[wasm_bindgen(js_name = "createComponent")]
  fn _create_component(
    name: &str,
    on_setup: &mut dyn FnMut(HtmlElement) -> JsValue,
    on_mount: &Function<fn(HtmlElement, ShadowRoot) -> JsValue>,
  ) -> HtmlElement;
}

pub trait Component: Props {
  fn tag_name() -> &'static str;

  fn render(self, html_element: &HtmlElement) -> impl IntoTemplate;

  fn define_component(prefix: &str) {
    let (props, _) = use_subscope(|| {
      Self::default()
        .describe()
        .into_iter()
        .map(|x| x.to_js())
        .collect::<Array>()
    });

    _define_component(
      type_name::<Self>(),
      &(prefix.to_string() + Self::tag_name()),
      &props,
    )
    .unwrap_throw();
  }
}

#[derive(Default)]
struct MountEffects(Option<RefCell<Vec<Box<dyn FnOnce()>>>>);

#[wasm_bindgen]
struct ComponentHandle(ScopeHandle);

pub(crate) fn create_html_element<C>(f: impl FnOnce() -> C) -> HtmlElement
where
  C: Component,
{
  let component = Rc::new(RefCell::new(None));
  let mut on_setup = Some(|html_element| {
    let (_, handle) = use_subscope(|| {
      let c = f();
      c.setup(&html_element);
      *component.borrow_mut() = Some(c);
    });

    JsValue::from(ComponentHandle(handle))
  });

  let component = component.clone();
  let on_mount = move |html_element: HtmlElement, shadow_root: ShadowRoot| {
    let (_, handle) = use_subscope(|| {
      provide_context(
        Source(RendererState {
          html_element: Some(html_element.clone()),
          svg: false,
          if_conditions: vec![].into(),
        }),
        || {
          provide_context(Source(MountEffects(Some(vec![].into()))), || {
            let component = component.borrow().unwrap_throw();
            let template = component.render(&html_element).into_template();
            let nodes = template.build();

            for node in &nodes {
              shadow_root.append_child(node).unwrap_throw();
            }

            // Run mount effects

            let mount_effects = use_context::<MountEffects>();
            let mount_effects = std::mem::take(
              &mut *mount_effects.get().0.as_ref().unwrap_throw().borrow_mut(),
            );

            for f in mount_effects {
              f();
            }
          })
        },
      )
    });

    JsValue::from(ComponentHandle(handle))
  };

  _create_component(
    type_name::<C>(),
    &mut |el| (on_setup.take().unwrap_throw())(el),
    Closure::<dyn FnMut(HtmlElement, ShadowRoot) -> JsValue>::own(on_mount)
      .into_js_value()
      .dyn_ref()
      .unwrap_throw(),
  )
}

pub fn use_effect<C>(f: impl FnMut() -> C + 'static)
where
  C: Cleanup + 'static,
{
  let mount_effects = use_context::<MountEffects>();

  if let Some(mount_effects) = mount_effects.get().0.as_ref() {
    mount_effects.borrow_mut().push(Box::new(|| {
      _use_effect(f);
    }));
  } else {
    _use_effect(f);
  }
}

pub fn use_effect_with_deps<C>(
  f: impl FnMut() -> C + 'static,
  deps: impl Deps + 'static,
) where
  C: Cleanup + 'static,
{
  let mount_effects = use_context::<MountEffects>();

  if let Some(mount_effects) = mount_effects.get().0.as_ref() {
    mount_effects.borrow_mut().push(Box::new(|| {
      _use_effect_with_deps(f, deps);
    }));
  } else {
    _use_effect_with_deps(f, deps);
  }
}

pub fn use_effect_once<C>(f: impl FnOnce() -> C + 'static)
where
  C: Cleanup + 'static,
{
  let mount_effects = use_context::<MountEffects>();

  if let Some(mount_effects) = mount_effects.get().0.as_ref() {
    mount_effects.borrow_mut().push(Box::new(|| {
      _use_effect_once(f);
    }));
  } else {
    _use_effect_once(f);
  }
}
