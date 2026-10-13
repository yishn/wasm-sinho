mod derive_props;

use derive_props::derive_props as _derive_props;
use proc_macro::TokenStream;

/// Derives builders and metadata for component properties.
#[proc_macro_derive(Props)]
pub fn derive_props(tokens: TokenStream) -> TokenStream {
  _derive_props(tokens)
}
