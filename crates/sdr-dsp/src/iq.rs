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

impl Iq32 {
    /// Returns the complex conjugate of this sample.
    pub fn conj(self) -> Self {
        Self {
            re: self.re,
            im: -self.im,
        }
    }

    /// Returns the squared magnitude of this sample.
    pub fn norm_sqr(self) -> f32 {
        self.re * self.re + self.im * self.im
    }
}
