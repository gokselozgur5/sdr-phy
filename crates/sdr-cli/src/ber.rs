//! Seeded uncoded BER sweeps for offline command-line reports.

/// Uncoded constellations supported by the BER runner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Modulation {
    /// One bit per symbol.
    Bpsk,
    /// Two bits per symbol.
    Qpsk,
    /// Four bits per Gray-coded symbol.
    Qam16,
}

impl Modulation {
    /// Canonical lowercase name written in BER reports.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Bpsk => "bpsk",
            Self::Qpsk => "qpsk",
            Self::Qam16 => "qam16",
        }
    }

    /// Returns the number of bits represented by each symbol.
    pub fn bits_per_symbol(self) -> usize {
        match self {
            Self::Bpsk => 1,
            Self::Qpsk => 2,
            Self::Qam16 => 4,
        }
    }
}
