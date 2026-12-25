use sdr_ofdm::{CyclicPrefix, PrefixError};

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
    assert_eq!(CyclicPrefix::new(2, 3), Err(PrefixError::InvalidLengths));
    assert_eq!(CyclicPrefix::new(0, 0), Err(PrefixError::InvalidLengths));
    assert_eq!(
        CyclicPrefix::new(usize::MAX, 1),
        Err(PrefixError::InvalidLengths)
    );

    let framing = CyclicPrefix::new(2, 1).unwrap();
    let mut short = [99; 3];
    assert_eq!(
        framing.remove(&[2, 1, 2, 4, 3], &mut short),
        Err(PrefixError::IncompleteBlock)
    );
    assert_eq!(
        framing.remove(&[2, 1, 2, 4, 3, 4], &mut short),
        Err(PrefixError::ShortOutput)
    );
    assert_eq!(
        framing.insert(&[1, 2, 3, 4], &mut short),
        Err(PrefixError::ShortOutput)
    );
    assert_eq!(short, [99; 3]);
}
