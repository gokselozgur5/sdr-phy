use sdr_dsp::Iq32;
use sdr_mod::Chirp;

#[test]
fn recovers_zero_midpoint_and_final_bins() {
    for spreading_factor in 7..=12 {
        let chirp = Chirp::new(spreading_factor, 125_000.0).unwrap();
        let chips = chirp.chips_per_symbol();
        let symbols = [0, (chips / 2) as u16, (chips - 1) as u16];
        let mut samples = vec![Iq32::default(); 3 * chips];
        chirp.modulate(&symbols, &mut samples).unwrap();
        let mut scratch = vec![Iq32::default(); 2 * chips];
        let mut recovered = [u16::MAX; 3];
        let written = chirp.demodulate(&samples, &mut scratch, &mut recovered);
        assert_eq!(written, Ok(3));
        assert_eq!(recovered, symbols);
    }
}
