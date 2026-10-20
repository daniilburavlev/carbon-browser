use heck::ToSnakeCase;
use proc_macro::TokenStream;
use proc_macro2::{Ident, Span};
use quote::{format_ident, quote};
use syn::{Data, DeriveInput, Fields, parse_macro_input};

#[proc_macro_derive(Constructors)]
pub fn derive_constructors(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    let name = &input.ident;
    let (impl_g, ty_g, where_c) = input.generics.split_for_impl();

    let Data::Enum(data) = &input.data else {
        return syn::Error::new_spanned(name, "Constructors can only be derived for enums")
            .to_compile_error()
            .into();
    };

    let methods = data.variants.iter().map(|v| {
        let vname = &v.ident;
        let fn_name = make_ident(&vname.to_string().to_snake_case());

        match &v.fields {
            Fields::Unnamed(f) => {
                let args: Vec<_> = (0..f.unnamed.len())
                    .map(|i| format_ident!("arg{}", i))
                    .collect();
                let tys = f.unnamed.iter().map(|f| &f.ty);
                quote! {
                    pub fn #fn_name(#(#args: impl ::core::convert::Into<#tys>),*) -> Self {
                        Self::#vname(#(#args.into()),*)
                    }
                }
            }
            Fields::Named(f) => {
                let names: Vec<_> = f.named.iter().map(|f| f.ident.as_ref().unwrap()).collect();
                let tys = f.named.iter().map(|f| &f.ty);
                quote! {
                    pub fn #fn_name(#(#names: impl ::core::convert::Into<#tys>),*) -> Self {
                        Self::#vname { #(#names: #names.into()),* }
                    }
                }
            }
            Fields::Unit => quote! {
                pub fn #fn_name() -> Self { Self::#vname }
            },
        }
    });
    quote! {
        impl #impl_g #name #ty_g #where_c {
            #(#methods)*
        }
    }
    .into()
}

fn make_ident(s: &str) -> Ident {
    match syn::parse_str::<Ident>(s) {
        Ok(id) => id,
        Err(_) => Ident::new_raw(s, Span::call_site()),
    }
}
