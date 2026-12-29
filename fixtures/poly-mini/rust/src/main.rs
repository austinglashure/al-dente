mod tax;

pub struct Till;

impl Till {
    pub fn ring(&self) -> u32 {
        tax::rate()
    }
}

fn main() {
    Till.ring();
}
