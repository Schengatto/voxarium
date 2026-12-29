//! The audio decoder of VoxCPM2 is a PyTorch `.pth` file, read by the vendored `burn-store` through the `zip` crate.
//! This keeps the two working together when either is updated.
use burn_store::pytorch::PytorchReader;

#[test]
fn reads_the_right_numbers_from_a_pth_file() {
    let r = PytorchReader::new("tests/data/tiny.pth").unwrap();
    let read = |k: &str| r.get(k).unwrap().to_data().unwrap().to_vec::<f32>().unwrap();
    assert_eq!(read("first"), [1.0, 2.0, 3.0, 4.0, 5.0, 6.0]);
    assert_eq!(read("second"), [0.5, -0.5, 7.0, 8.0]);
}
