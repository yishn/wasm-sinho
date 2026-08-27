use super::Props;
use crate::renderer::IntoTemplate;
use web_sys::HtmlElement;

pub trait Component: Props {
  fn tag_name() -> &'static str;

  fn render(self, html_element: &HtmlElement) -> impl IntoTemplate;
}
