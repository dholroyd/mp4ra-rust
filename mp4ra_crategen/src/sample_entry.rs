use crate::database::Database;
use crate::doc_attrs;
use quote::format_ident;

use serde::Deserialize;
use std::collections::HashMap;

#[derive(Debug, Deserialize)]
struct SampleEntry {
    #[serde(with = "crate::record::code_format")]
    code: String,
    description: String,
    handler: String,
    specification: String,
    #[serde(rename = "ObjectType")]
    _object_type: Option<String>,
}

pub struct SampleEntryGen {
    plusend: regex::Regex,
    plusin: regex::Regex,
    initdigit: regex::Regex,
}

impl SampleEntryGen {
    pub fn new() -> SampleEntryGen {
        SampleEntryGen {
            plusend: regex::Regex::new("\\+$").unwrap(),
            plusin: regex::Regex::new("\\+").unwrap(),
            initdigit: regex::Regex::new("^\\d").unwrap(),
        }
    }

    fn create_const_name(&self, text: &str) -> String {
        crate::collapse_underscores(self.create_base_name(text).trim()).to_uppercase()
    }

    fn create_base_name(&self, text: &str) -> String {
        let text = text.replace('-', "_");

        // handle codes ending in '+'
        let text = self.plusend.replace(&text, "_plus");

        // handle codes containing internal '+'
        let text = self.plusin.replace(&text, "_plus_");

        // handle initial digit,
        self.initdigit
            .replace(&text, |caps: &regex::Captures| match &caps[0] {
                "1" => "One_",
                "2" => "Two_",
                "3" => "Three_",
                "4" => "Four_",
                "5" => "Five_",
                "6" => "Six_",
                "7" => "Seven_",
                "8" => "Eight_",
                "9" => "Nine_",
                "0" => "Ten_",
                _ => panic!("unexpected {:?}", &caps[0]),
            })
            .to_string()
    }

    pub(crate) fn gen_sample_entries(
        &self,
        database: &Database,
        items: &mut Vec<syn::Item>,
        handler_variants_by_description: &HashMap<String, String>,
    ) {
        let records = database
            .load::<SampleEntry>("sample-entries.csv")
            .expect("Failure generating sample entries");
        self.gen_sample_entries_handler_impls(&records, items, handler_variants_by_description);
        self.gen_sample_entries_consts(&records, items);
    }

    fn gen_sample_entries_handler_impls(
        &self,
        records: &[SampleEntry],
        items: &mut Vec<syn::Item>,
        handler_variants_by_description: &HashMap<String, String>,
    ) {
        let mut match_arms: Vec<syn::Arm> = Vec::new();
        for se in records {
            let code = &se.code;
            let const_ident = format_ident!("{}", self.create_const_name(code));
            if let Some(handler_var) = handler_variants_by_description.get(&se.handler) {
                let handler_expr: syn::Expr =
                    syn::parse_str(&format!("Some({})", handler_var)).unwrap();
                match_arms.push(syn::parse_quote! {
                    SampleEntryCode::#const_ident => #handler_expr,
                });
            } else {
                eprintln!("No handler for {:?}", &se.handler);
                match_arms.push(syn::parse_quote! {
                    SampleEntryCode::#const_ident => None,
                });
            }
        }
        match_arms.push(syn::parse_quote! {
            _ => None,
        });

        let doc_text = doc_attrs("Return the identifier of a handler for this type of sample entry, if a single handler type is defined.  For those _sample entry_ types where MP4RA notes there are 'various' handlers, this method will return `None`");

        items.push(syn::parse_quote! {
            impl SampleEntryCode {
                #(#doc_text)*
                pub fn handler(&self) -> Option<HandlerCode> {
                    match *self {
                        #(#match_arms)*
                    }
                }
            }
        });
    }

    fn gen_sample_entries_consts(&self, records: &[SampleEntry], items: &mut Vec<syn::Item>) {
        let mut consts: Vec<syn::ImplItem> = Vec::new();
        for se in records {
            let code = &se.code;
            let const_ident = format_ident!("{}", self.create_const_name(code));
            let doc = format!(
                "{}\n\nFourCC: `{}`\n\nSpecification: _{}_",
                se.description, code, se.specification
            );
            let attrs = doc_attrs(&doc);
            let init_expr: syn::Expr =
                syn::parse_str(&format!("SampleEntryCode::new(*b{:?})", code)).unwrap();
            consts.push(syn::parse_quote! {
                #(#attrs)*
                pub const #const_ident: SampleEntryCode = #init_expr;
            });
        }
        items.push(syn::parse_quote! {
            impl SampleEntryCode {
                #(#consts)*
            }
        });
    }
}
