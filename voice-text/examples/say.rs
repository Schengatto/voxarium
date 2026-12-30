fn main() {
    for l in std::io::stdin().lines() {
        println!("{}", voice_text::sounds(&l.unwrap(), "it"));
    }
}
