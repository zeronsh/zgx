//! Staggers ([`zgx_anime::stagger`]) whose index and modifier are a
//! script's or an app's.
pub(crate) use zgx_anime::stagger::From;

pub(crate) type Stagger = zgx_anime::stagger::Stagger<super::param::Func>;
