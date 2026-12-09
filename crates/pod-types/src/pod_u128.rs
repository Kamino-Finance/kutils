use anchor_lang::prelude::*;
use bytemuck::{Pod, Zeroable};












#[derive(
    Clone, Copy, Default, AnchorSerialize, AnchorDeserialize, Zeroable, Pod, PartialEq, Eq,
)]
#[repr(C)]
pub struct PodU128(pub [u8; 16]);



const _: () = assert!(std::mem::size_of::<PodU128>() == 16 && std::mem::align_of::<PodU128>() == 1);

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
