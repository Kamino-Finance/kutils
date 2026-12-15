use anchor_lang::prelude::*;
use bytemuck::{Pod, Zeroable};

/// A `u128` stored as little-endian bytes, so that structs holding it need only 1-byte alignment.
///
/// SBF aligns `u128` to 8 bytes, but hosts (aarch64, and x86_64 since Rust 1.77) align it to 16,
/// which would insert padding into the zero-copy accounts and change their layout. The bytes are
/// identical to a little-endian `u128`, so existing accounts read unchanged, and its Borsh encoding
/// is the same 16 bytes as a `u128`'s. The same type in Klend, Scope, Farms, kvault and Metavault.
/// In the IDL it is an alias of `u128` (see its `IdlBuild`), which the IDL clients decode as one.
///
/// It deliberately has no arithmetic or comparison operators: every use converts explicitly with
/// the field accessors or `u128::from` / `PodU128::from`, so the compiler finds every place that
/// touches one. `Debug` prints the number, as a `u128` field did.
#[derive(
    Clone,
    Copy,
    Default,
    borsh::BorshSerialize,
    borsh::BorshDeserialize,
    Zeroable,
    Pod,
    PartialEq,
    Eq,
)]
#[borsh(crate = "anchor_lang::prelude::borsh")]
#[repr(C)]
pub struct PodU128(pub [u8; 16]);

// The IDL describes this type as a `u128`, which is only right while it is exactly 16 bytes; 1-byte
// alignment keeps the account layouts the same on SBF and on hosts.
const _: () = assert!(std::mem::size_of::<PodU128>() == 16 && std::mem::align_of::<PodU128>() == 1);

// Plain Borsh derives, so Anchor generates no IDL struct for this type: by hand, the IDL gets one
// type alias, `PodU128 = u128`, for every account, argument and event field that holds one.
#[cfg(feature = "idl-build")]
impl anchor_lang::idl::build::IdlBuild for PodU128 {
    fn create_type() -> Option<anchor_lang::idl::types::IdlTypeDef> {
        use anchor_lang::idl::types::{IdlType, IdlTypeDef, IdlTypeDefTy};
        Some(IdlTypeDef {
            name: Self::get_full_path(),
            docs: vec![],
            serialization: Default::default(),
            repr: None,
            generics: vec![],
            ty: IdlTypeDefTy::Type {
                alias: IdlType::U128,
            },
        })
    }
}

impl From<u128> for PodU128 {
    fn from(value: u128) -> Self {
        Self(value.to_le_bytes())
    }
}

impl From<PodU128> for u128 {
    fn from(value: PodU128) -> Self {
        u128::from_le_bytes(value.0)
    }
}

impl std::fmt::Debug for PodU128 {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Debug::fmt(&u128::from(*self), f)
    }
}

/// Generates a `u128` getter and setter for each `PodU128` field, named after the field.
#[macro_export]
macro_rules! pod_u128_accessors {
    ($ty:ty { $($field:ident / $setter:ident),* $(,)? }) => {
        impl $ty {
            $(
                #[inline]
                pub fn $field(&self) -> u128 {
                    u128::from(self.$field)
                }

                #[inline]
                pub fn $setter(&mut self, value: u128) {
                    self.$field = $crate::PodU128::from(value);
                }
            )*
        }
    };
}
