mod shared_contracts_reexport {
    pub use shared_contracts::*;
}

fn main() {
    println!("shared_contracts - Librería de contratos compartidos de TraderApp v1.0.0");
    println!("SCALE = {}", shared_contracts::SCALE);
}
