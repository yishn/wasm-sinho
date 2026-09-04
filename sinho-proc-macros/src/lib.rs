use proc_macro::TokenStream;
use quote::quote;
use syn::{Data, DeriveInput, Fields, ItemStruct, parse_macro_input};

#[proc_macro_attribute]
pub fn component_export(
  _args: TokenStream,
  tokens: TokenStream,
) -> TokenStream {
  let input = parse_macro_input!(tokens as ItemStruct);
  let name = &input.ident;
  let export_name = name.to_string();
  let start_name =
    syn::Ident::new(&format!("__sinho_component_export_{name}"), name.span());

  quote! {
    #input

    #[wasm_bindgen::prelude::wasm_bindgen(start)]
    #[allow(non_snake_case)]
    fn #start_name() {
      ::sinho::component::export_component::<#name>(#export_name);
    }
  }
  .into()
}

#[proc_macro_derive(Props)]
pub fn derive_props(tokens: TokenStream) -> TokenStream {
  let input = parse_macro_input!(tokens as DeriveInput);
  let name = &input.ident;
  let (impl_generics, type_generics, where_clause) =
    input.generics.split_for_impl();

  let fields = match &input.data {
    Data::Struct(data) => match &data.fields {
      Fields::Named(fields) => Some(fields),
      Fields::Unit => None,
      Fields::Unnamed(_) => {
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

  let setters = fields
    .map(|fields| {
      fields.named.iter().map(|field| {
        let field_name = field.ident.as_ref().unwrap();
        let field_type = &field.ty;
        let docs = field
          .attrs
          .iter()
          .filter(|attribute| attribute.path().is_ident("doc"));

        let is_event = field_name.to_string().starts_with("on_");

        if !is_event {
          quote! {
            #(#docs)*
            pub fn #field_name(
              self,
              value: impl ::sinho::scope::SignalLike<
                Target = <#field_type as ::sinho::scope::SignalLike>::Target
              > + 'static
            ) -> Self {
              self.#field_name.set(value);
              self
            }
          }
        } else {
          quote! {
            #(#docs)*
            pub fn #field_name(
              self,
              f: impl Fn(&<#field_type as ::sinho::component::EventGeneric>::Generic) + 'static
            ) -> Self {
              self.#field_name.set(f);
              self
            }
          }
        }
      })
    })
    .into_iter()
    .flatten();

  let setups = fields
    .map(|fields| {
      fields.named.iter().map(|field| {
        let field_name = field.ident.as_ref().unwrap();
        let rust_name = field_name.to_string();

        quote! {
          {
            let setup = Box::new(self.#field_name);
            ::sinho::component::Setup::set_default_name(
              setup.as_ref(),
              &From::from(#rust_name),
            );
            setup
          }
        }
      })
    })
    .into_iter()
    .flatten();

  quote! {
    impl #impl_generics #name #type_generics #where_clause {
      #(#setters)*
    }

    impl #impl_generics ::sinho::component::Props for #name #type_generics #where_clause {
      fn describe(&self) -> Vec<Box<dyn ::sinho::component::Setup>> {
        vec![#(#setups),*]
      }
    }
  }
  .into()
}
