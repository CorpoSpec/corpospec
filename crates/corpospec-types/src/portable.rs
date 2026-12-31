//! Keep the spelling used by a reader's source, including when a legacy
//! document is edited and saved again. A plain Serde alias would always
//! rewrite the key and could lose data on an older reader.

macro_rules! portable_text {
    (
        $wire:literal, $current:ident, $legacy:ident;
        $(#[doc = $description:expr])*
        pub struct $ty:ident {
            $(
                $(#[doc = $doc:expr])*
                #[serde($($options:tt)*)]
                $(#[cfg_attr($($extra:tt)*)])*
                pub $field:ident: $kind:ty,
            )*
        }
    ) => {
        $(#[doc = $description])*
        #[derive(Debug, Clone, PartialEq)]
        #[cfg_attr(feature = "schema", derive(schemars::JsonSchema), schemars(transform = Self::portable_text))]
        #[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
        pub struct $ty {
            $(
                $(#[doc = $doc])*
                #[cfg_attr(any(feature = "ts", feature = "schema"), serde($($options)*))]
                $(#[cfg_attr($($extra)*)])*
                pub $field: $kind,
            )*
        }

        impl $ty {
            /// Read the current or historical spelling. Refuse ambiguous data.
            pub fn $current(&self) -> Result<Option<&str>, &'static str> {
                match (self.$current.as_deref(), self.$legacy.as_deref()) {
                    (Some(_), Some(_)) => Err(concat!("Use only one spelling for ", stringify!($current), ".")),
                    (current, legacy) => Ok(current.or(legacy)),
                }
            }

            #[cfg(feature = "schema")]
            fn portable_text(schema: &mut schemars::Schema) {
                let current = stringify!($current);
                let legacy = stringify!($legacy);
                let fields = schema.get_mut("properties").expect("named properties");
                fields[legacy]["deprecated"] = true.into();
                // Null on either optional property signifies no value.
                schema.insert("not".into(), serde_json::json!({
                    "required": [current, legacy],
                    "properties": {(current): {"type":"string"}, (legacy): {"type":"string"}}
                }));
            }
        }

        // A private Serde proxy keeps the unchecked codec inaccessible.
        // Generate it from the same fields so a new property cannot drift.
        const _: () = {
            #[derive(serde::Serialize, serde::Deserialize)]
            #[serde(remote = $wire)]
            struct Wire {
                $(
                    #[serde($($options)*)]
                    $field: $kind,
                )*
            }

            impl<'de> serde::Deserialize<'de> for $ty {
                fn deserialize<D: serde::Deserializer<'de>>(input: D) -> Result<Self, D::Error> {
                    let value = Wire::deserialize(input)?;
                    value.$current().map_err(serde::de::Error::custom)?;
                    Ok(value)
                }
            }

            impl serde::Serialize for $ty {
                fn serialize<S: serde::Serializer>(&self, output: S) -> Result<S::Ok, S::Error> {
                    self.$current().map_err(serde::ser::Error::custom)?;
                    Wire::serialize(self, output)
                }
            }
        };
    };
}

pub(crate) use portable_text;
