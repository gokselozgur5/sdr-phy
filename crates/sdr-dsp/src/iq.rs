use core::ops::{Add, Mul};

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Iq32 {
    pub re: f32,
    pub im: f32,
}

impl Add for Iq32 {
    type Output = Self;

    fn add(self, rhs: Self) -> Self {
        Self {
            re: self.re + rhs.re,
            im: self.im + rhs.im,
        }
    }
}

impl Mul for Iq32 {
    type Output = Self;

    fn mul(self, rhs: Self) -> Self {
        Self {
            re: self.re * rhs.re - self.im * rhs.im,
            im: self.re * rhs.im + self.im * rhs.re,
        }
    }
}
