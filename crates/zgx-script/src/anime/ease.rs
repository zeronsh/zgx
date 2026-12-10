//! Easings ([`zgx_anime::ease`]) holding a script's or an app's function.
pub(crate) use zgx_anime::ease::{Base, Mode, Spring};

/// An ease whose function is a script's or an app's.
pub(crate) type Ease = zgx_anime::ease::Ease<super::param::Func>;

impl zgx_anime::ease::Func for super::param::Func {
    fn plain(&self, t: f64) -> f64 {
        self.num(t, None)
    }
}

/// An ease's value with a script's VM to call its function.
pub(crate) trait At {
    fn at(&self, t: f64, vm: Option<&crate::Vm>) -> f64;
}
impl At for Ease {
    #[inline]
    fn at(&self, t: f64, vm: Option<&crate::Vm>) -> f64 {
        self.eval(t, &|f, t| f.num(t, vm))
    }
}
