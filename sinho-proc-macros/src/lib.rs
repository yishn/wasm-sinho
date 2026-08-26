use proc_macro::TokenStream;
use quote::quote;
use syn::{Data, DeriveInput, Fields, parse_macro_input};

#[proc_macro_derive(Props)]
pub fn derive_props(tokens: TokenStream) -> TokenStream {
  let input = parse_macro_input!(tokens as DeriveInput);
  let name = &input.ident;
  let (impl_generics, type_generics, where_clause) =
    input.generics.split_for_impl();

  let fields = match &input.data {
    Data::Struct(data) => match &data.fields {
      Fields::Named(fields) => fields,
      Fields::Unnamed(_) => {
        return syn::Error::new_spanned(
          name,
          "Props can only be derived for structs with named fields",
        )
        .into_compile_error()
        .into();
      }
      Fields::Unit => {
        return syn::Error::new_spanned(
          name,
          "Props can only be derived for structs with named fields",
        )
        .into_compile_error()
        .into();
      }
    },
    Data::Enum(_) | Data::Union(_) => {
      return syn::Error::new_spanned(
        name,
        "Props can only be derived for structs with named fields",
      )
      .into_compile_error()
      .into();
    }
  };

  let setups = fields.named.iter().map(|field| {
    let field_name = field.ident.as_ref().expect("named field");
    let rust_name = field_name.to_string();

    quote! {
      {
        let setup = Box::new(self.#field_name);
        ::sinho::Setup::set_default_name(
          setup.as_ref(),
          &::sinho::__private::JsString::from(#rust_name),
        );
        setup
      }
    }
  });

  quote! {
    impl #impl_generics ::sinho::Props for #name #type_generics #where_clause {
      fn describe(&self) -> Vec<Box<dyn ::sinho::Setup>> {
        vec![#(#setups),*]
      }
    }
  }
  .into()
}
