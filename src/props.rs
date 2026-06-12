#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Property {
  pub property_name: String,
  pub attribute_name: String,
  pub observe_attribute: String
}

pub trait Props {
  fn describe() -> Vec<Property>;
}
