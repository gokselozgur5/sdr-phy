use sdr_fec::decode_terminated;

fn encode_terminated(payload: &[u8]) -> Vec<u8> {
    let mut delay = [0u8; 7];
    let mut coded = Vec::new();
    for bit in payload.iter().copied().chain([0; 6]) {
        delay = [
            bit, delay[0], delay[1], delay[2], delay[3], delay[4], delay[5],
        ];
        let xor = |taps: &[usize]| taps.iter().fold(0, |bit, &i| bit ^ delay[i]);
        coded.extend([xor(&[0, 1, 2, 3, 6]), xor(&[0, 2, 3, 5, 6])]);
    }
    coded
}

fn recover(payload: &[u8]) -> (usize, Vec<u8>) {
    let coded = encode_terminated(payload);
    let soft: Vec<_> = coded
        .iter()
        .map(|&bit| if bit == 0 { i8::MIN } else { i8::MAX })
        .collect();
    let mut output = vec![2; payload.len() + 6];
    let n = decode_terminated(&soft, payload.len() + 6, &mut output).unwrap();
    (n, output)
}

fn bits(word: usize, len: usize) -> Vec<u8> {
    (0..len).map(|i| ((word >> i) & 1) as u8).collect()
}

#[test]
fn short_payloads_and_all_final_states_omit_the_tail() {
    for len in 0..=6 {
        for word in 0..1 << len {
            let payload = bits(word, len);
            let (n, output) = recover(&payload);
            assert_eq!(n, payload.len());
            assert_eq!(&output[..payload.len()], payload.as_slice());
            assert!(output[payload.len()..].iter().all(|&bit| bit == 2));
        }
    }
}
