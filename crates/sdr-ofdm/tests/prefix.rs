use sdr_dsp::PhyError;
use sdr_ofdm::CyclicPrefix;

#[test]
fn frames_each_symbol_with_its_own_suffix() {
    let framing = CyclicPrefix::new(2, 1).unwrap();
    let mut framed = [0; 6];
    let mut recovered = [0; 4];
    assert_eq!(framing.insert(&[1, 2, 3, 4], &mut framed), Ok(6));
    assert_eq!(framed, [2, 1, 2, 4, 3, 4]);
    assert_eq!(framing.remove(&framed, &mut recovered), Ok(4));
    assert_eq!(recovered, [1, 2, 3, 4]);
}

#[test]
fn errors_leave_output_unchanged() {
    assert_eq!(
        CyclicPrefix::new(2, 3),
        Err(PhyError::InvalidParameter("cyclic prefix length"))
    );
    assert_eq!(
        CyclicPrefix::new(0, 0),
        Err(PhyError::InvalidParameter("cyclic prefix length"))
    );
    assert_eq!(
        CyclicPrefix::new(usize::MAX, 1),
        Err(PhyError::InvalidParameter("cyclic prefix length"))
    );

    let framing = CyclicPrefix::new(2, 1).unwrap();
    let mut short = [99; 3];
    assert_eq!(
        framing.remove(&[2, 1, 2, 4, 3], &mut short),
        Err(PhyError::InvalidParameter("incomplete block"))
    );
    assert_eq!(
        framing.remove(&[2, 1, 2, 4, 3, 4], &mut short),
        Err(PhyError::BufferTooSmall {
            required: 4,
            provided: 3
        })
    );
    assert_eq!(
        framing.insert(&[1, 2, 3, 4], &mut short),
        Err(PhyError::BufferTooSmall {
            required: 6,
            provided: 3
        })
    );
    assert_eq!(short, [99; 3]);
}

#[test]
fn accepts_a_prefix_as_long_as_the_symbol() {
    let framing = CyclicPrefix::new(4, 4).unwrap();
    let mut framed = [0; 8];
    let mut recovered = [0; 4];
    assert_eq!(framing.insert(&[1, 2, 3, 4], &mut framed), Ok(8));
    assert_eq!(framed, [1, 2, 3, 4, 1, 2, 3, 4]);
    assert_eq!(framing.remove(&framed, &mut recovered), Ok(4));
    assert_eq!(recovered, [1, 2, 3, 4]);
}

#[test]
fn accepts_an_empty_prefix() {
    let framing = CyclicPrefix::new(2, 0).unwrap();
    let mut framed = [0; 4];
    let mut recovered = [0; 4];
    assert_eq!(framing.insert(&[1, 2, 3, 4], &mut framed), Ok(4));
    assert_eq!(framed, [1, 2, 3, 4]);
    assert_eq!(framing.remove(&framed, &mut recovered), Ok(4));
    assert_eq!(recovered, [1, 2, 3, 4]);
}
