use super::Props;
use crate::{
  Source,
  scope::{
    Cleanup, Deps, ScopeHandle, SignalLike, provide_context, use_context,
    use_effect as _use_effect, use_effect_once as _use_effect_once,
    use_effect_with_deps as _use_effect_with_deps, use_subscope,
  },
  template::{RendererState, Template},
};
use js_sys::{Array, Function, JsString, Reflect};
use std::{
  any::{Any, type_name},
  cell::RefCell,
};
use wasm_bindgen::{
  JsCast, JsValue, UnwrapThrowExt,
  prelude::{Closure, wasm_bindgen},
};
use web_sys::HtmlElement;

#[wasm_bindgen(module = "/src/component/component.js")]
extern "C" {
  #[wasm_bindgen(
    reexport = "components",
    js_name = "exportedComponents",
    skip_typescript
  )]
  fn exported_components();

  #[wasm_bindgen(js_name = "camelCaseToKebabCase")]
  fn camel_case_to_kebab_case(str: &str) -> JsString;

  #[wasm_bindgen(js_name = "into")]
  fn into_component_props(value: JsValue) -> __SinhoComponentProps;

  #[wasm_bindgen(js_name = "withValue")]
  fn with_component_props(
    value: JsValue,
    f: &mut dyn FnMut(&__SinhoComponentProps) -> JsValue,
  ) -> JsValue;

  #[wasm_bindgen(js_name = "getComponentClass")]
  fn _get_component_class(
    id: &str,
    tag_name: &JsString,
    props: &Array,
    shadow_root: bool,
    on_setup: &Function,
    on_mount: &Function,
  ) -> JsValue;

  #[wasm_bindgen(js_name = "exportComponent")]
  fn _export_component(name: &str, id: &str);

  #[wasm_bindgen(js_name = "createComponent")]
  fn _create_component(id: &str, f: Option<&Function>) -> HtmlElement;

  #[wasm_bindgen(js_name = "defineComponents", reexport, skip_typescript)]
  fn define_comopnents();
}

/// A renderable component.
pub trait Component: Props {
  /// Renders this component's template content.
  fn render(self) -> impl Template;

  /// Determines whether this component should use a shadow root for its content.
  fn shadow_root() -> bool {
    true
  }

  /// Returns the custom element tag name for this component.
  fn tag_name() -> JsString {
    camel_case_to_kebab_case(Self::struct_name())
  }
}

#[derive(Default)]
struct MountEffects(Option<RefCell<Vec<Box<dyn FnOnce()>>>>);

#[wasm_bindgen(skip_typescript)]
#[allow(dead_code)]
struct __SinhoComponentHandle(ScopeHandle);

#[wasm_bindgen(skip_typescript)]
struct __SinhoComponentProps(Box<dyn Any>);

fn get_component_class<C>() -> JsValue
where
  C: Component,
{
  let (props, _) = use_subscope(|| {
    C::default()
      .describe()
      .into_iter()
      .map(|x| x.to_js())
      .collect::<Array>()
  });

  let on_setup = |html_element, f: Option<Function>| {
    let (c, handle) = use_subscope(|| {
      let c = f
        .map(|f| {
          *into_component_props(f.call0(&JsValue::UNDEFINED).unwrap_throw())
            .0
            .downcast::<C>()
            .unwrap_throw()
        })
        .unwrap_or_else(|| C::default());
      c.setup(&html_element);
      c
    });

    Reflect::set(
      &html_element,
      &"__sinho_component_handle".into(),
      &__SinhoComponentHandle(handle).into(),
    )
    .ok();

    __SinhoComponentProps(Box::new(c))
  };

  let on_mount = move |props: &__SinhoComponentProps,
                       html_element: &HtmlElement,
                       render_root: &HtmlElement| {
    let (_, handle) = use_subscope(|| {
      provide_context(
        Source::new(RendererState {
          component_element: Some(html_element.clone()),
          svg: false,
          if_conditions: vec![].into(),
        }),
        || {
          provide_context(
            Source::new(MountEffects(Some(vec![].into()))),
            || {
              let component = props.0.downcast_ref::<C>().unwrap_throw();
              let nodes = component.render().build();

              for node in &nodes {
                render_root.append_child(&node).unwrap_throw();
              }

              _use_effect_once(|| {
                let shadow_root = render_root.clone();

                move || shadow_root.set_inner_html("")
              });

              // Run mount effects

              let mount_effects = use_context::<MountEffects>();
              let mount_effects = std::mem::take(
                &mut *mount_effects
                  .get()
                  .0
                  .as_ref()
                  .unwrap_throw()
                  .borrow_mut(),
              );

              for f in mount_effects {
                f();
              }
            },
          )
        },
      )
    });

    JsValue::from(__SinhoComponentHandle(handle))
  };

  _get_component_class(
    type_name::<C>(),
    &C::tag_name().into(),
    &props,
    C::shadow_root(),
    Closure::<dyn Fn(HtmlElement, Option<Function>) -> JsValue>::own(
      move |el, f| on_setup(el, f).into(),
    )
    .into_js_value()
    .unchecked_ref(),
    Closure::<dyn FnMut(JsValue, HtmlElement, HtmlElement) -> JsValue>::own(
      move |props, el, shadow_root| {
        with_component_props(props, &mut move |props| {
          on_mount(props, &el, &shadow_root).into()
        })
      },
    )
    .into_js_value()
    .unchecked_ref(),
  )
}

/// Exports a component for use from JavaScript.
#[doc(hidden)]
pub fn export_component<C>(name: &str)
where
  C: Component,
{
  get_component_class::<C>();
  _export_component(name, type_name::<C>());
}

pub(crate) fn create_component<C>(f: impl Fn() -> C + 'static) -> HtmlElement
where
  C: Component,
{
  get_component_class::<C>();

  _create_component(
    type_name::<C>(),
    Some(
      Closure::<dyn FnMut() -> JsValue>::once(move || {
        __SinhoComponentProps(Box::new(f())).into()
      })
      .into_js_value()
      .unchecked_ref(),
    ),
  )
}

/// Registers an effect that runs after rendering.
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

/// Registers an effect that responds to dependency changes.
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

/// Registers an effect that runs once after rendering.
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
